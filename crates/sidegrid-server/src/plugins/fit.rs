//! What a script returned, held against plugin.json. What isn't declared, is of another type or is too much is dropped: a widget is told
//! only what the plugin said it would bring.
use crate::values::about::fits;
use serde_json::{Map, Value};
use sidegrid_scripts::{clean, held};
use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};

/// So many names one connection can have.
const MOST_NAMES: usize = 2000;
/// What the values of one connection take together, in bytes of memory. As text that is a few megabytes.
const MOST_BYTES: usize = 16 * 1024 * 1024;
pub(super) const LONGEST_NAME: usize = 200;
const LONGEST_TEXT: usize = 4000;
const MOST_ROWS: usize = 1000;
const MOST_NUMBERS: usize = 5000;

/// What a connection has brought: each name, how much its value takes, and until when that is held.
#[derive(Default)]
pub struct Room(HashMap<String, (usize, Option<Instant>)>);

impl Room {
    fn has(&self, name: &str) -> bool {
        self.0.contains_key(name) || self.0.len() < MOST_NAMES
    }

    /// These are held until then.
    pub fn still(&mut self, names: &BTreeSet<String>, until: Instant) {
        for name in names {
            if let Some((_, own)) = self.0.get_mut(name) {
                *own = Some(until);
            }
        }
    }

    /// How much is held now. What isn't any more is let go of first.
    fn taken(&mut self, now: Instant) -> usize {
        self.0
            .retain(|_, (_, until)| until.is_none_or(|until| until > now));
        self.0.values().map(|(bytes, _)| bytes).sum()
    }
}

/// One look at what came back. What was dropped is in `dropped`: the declared name, and why. Nothing of the value is.
pub struct Fit<'a> {
    pub dropped: BTreeSet<String>,
    /// Some of it was dropped because all of it together takes too much.
    pub is_full: bool,
    pub room: &'a mut Room,
    /// When it came, and how long it is held.
    pub came: (Instant, Duration),
    /// Gives the address a page can have a picture or a video from, or none when it isn't one that is listed.
    pub picture: &'a mut dyn FnMut(&str, &str) -> Option<String>,
}

impl Fit<'_> {
    /// What stays of all that a function returned, by the names of the plugin's values.
    pub fn all(&mut self, got: Value, values: &Value) -> Vec<(String, Value)> {
        let Value::Object(got) = got else {
            self.drop("everything", "a function returns an object");
            return Vec::new();
        };
        let none = Map::new();
        let values = values.as_object().unwrap_or(&none);
        let mut kept = Vec::new();
        let (now, keep) = self.came;
        let mut taken = self.room.taken(now);
        for (name, value) in got {
            let found = values.get_key_value(&name).or_else(|| {
                let mut all = values.iter();
                all.find(|(pattern, _)| fits(pattern, &name))
            });
            let Some((pattern, def)) = found else {
                self.drop("a value", "plugin.json doesn't declare it");
                continue;
            };
            if name.len() > LONGEST_NAME || !is_name(&name) {
                self.drop(pattern, "its name can't be one");
                continue;
            }
            // Before anything is noted of it: a script can make up a new name each time.
            if !self.room.has(&name) {
                self.drop("the newest values", "there are too many");
                continue;
            }
            let Some(value) = self.value(&name, pattern, value, def) else {
                continue;
            };
            let others = taken - self.room.0.get(&name).map_or(0, |(bytes, _)| *bytes);
            let own = held(&value).saturating_add(name.len());
            if own > MOST_BYTES.saturating_sub(others) {
                self.is_full = true;
                self.drop(
                    pattern,
                    "with it the values of the connection take too much",
                );
                continue;
            }
            taken = others + own;
            self.room
                .0
                .insert(name.clone(), (own, now.checked_add(keep)));
            kept.push((name, value));
        }
        kept
    }

    fn drop(&mut self, what: &str, why: &str) {
        self.dropped.insert(format!("{what} is dropped: {why}"));
    }

    /// `name` is the value it is of, and `at` what is said of it when it doesn't fit.
    fn value(&mut self, name: &str, at: &str, value: Value, def: &Value) -> Option<Value> {
        let kind = def["type"].as_str().unwrap_or("number");
        let right = match (kind, value) {
            (_, Value::Null) => Some(Value::Null),
            ("number" | "meter" | "time", value) => Some(value).filter(Value::is_number),
            ("bool", value) => Some(value).filter(Value::is_boolean),
            ("id", value @ Value::Number(_)) => Some(value),
            ("series", Value::Array(all)) => {
                let is_right = all.len() <= MOST_NUMBERS && all.iter().all(Value::is_number);
                is_right.then_some(Value::Array(all))
            }
            ("list", Value::Array(rows)) => return Some(self.list(name, at, rows, def)),
            ("list" | "series", _) => None,
            ("picture" | "video", Value::String(text)) => {
                let address = (self.picture)(name, &text);
                if address.is_none() {
                    self.drop(at, "it is not one of the pictures that plugin.json lists");
                    return None;
                }
                address.map(Value::from)
            }
            (_, Value::String(text)) => {
                let is_right = text.len() <= LONGEST_TEXT;
                is_right.then(|| clean(&text).into())
            }
            _ => None,
        };
        if right.is_none() {
            self.drop(
                at,
                &format!("it is declared as {kind}, and is something else or too long"),
            );
        }
        right
    }

    /// The rows that have a key of their own, each with the fields that fit.
    fn list(&mut self, name: &str, at: &str, mut rows: Vec<Value>, def: &Value) -> Value {
        if rows.len() > MOST_ROWS {
            self.drop(at, "it has too many rows, so the last ones");
            rows.truncate(MOST_ROWS);
        }
        let key = def["key"].as_str().unwrap_or_default();
        let mut keys = BTreeSet::new();
        let mut kept = Vec::with_capacity(rows.len());
        for row in rows {
            let Value::Object(row) = row else {
                self.drop(at, "a row is an object");
                continue;
            };
            let row = self.row(name, at, row, &def["fields"]);
            let own = match row.get(key) {
                Some(Value::String(text)) if !text.is_empty() => text.clone(),
                Some(Value::Number(number)) => number.to_string(),
                _ => String::new(),
            };
            if own.is_empty() || !keys.insert(own) {
                self.drop(at, "a row has no key, or that of another one");
                continue;
            }
            kept.push(Value::Object(row));
        }
        kept.into()
    }

    fn row(
        &mut self,
        name: &str,
        at: &str,
        row: Map<String, Value>,
        fields: &Value,
    ) -> Map<String, Value> {
        let mut kept = Map::new();
        for (field, value) in row {
            let Some(def) = fields.get(&field) else {
                self.drop(at, "a row has a field that plugin.json doesn't declare");
                continue;
            };
            let at = format!("{field} of {at}");
            let value = self.value(name, &at, value, def);
            kept.insert(field, value.unwrap_or_default());
        }
        kept
    }
}

/// Whether a page can ask for it by this name.
pub(super) fn is_name(name: &str) -> bool {
    let is_fine = |c: char| !c.is_whitespace() && !matches!(c, '*' | '{' | '}' | '@');
    name.chars().all(is_fine) && clean(name) == name && name.split('.').all(|part| !part.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fit(room: &mut Room, now: Instant) -> Fit<'_> {
        Fit {
            dropped: BTreeSet::new(),
            is_full: false,
            room,
            came: (now, Duration::from_secs(60)),
            picture: Box::leak(Box::new(|_: &str, _: &str| None)),
        }
    }

    #[test]
    fn a_connection_holds_no_more_than_there_is_room_for() {
        let values = json!({ "s.*": { "type": "series" }, "p.*": { "type": "picture" } });
        let (mut room, now) = (Room::default(), Instant::now());
        let series = |name: &str| (format!("s.{name}"), json!(vec![1; MOST_NUMBERS]));
        let many: Map<_, _> = (0..100).map(|n| series(&n.to_string())).collect();
        let mut first = fit(&mut room, now);
        let kept = first.all(many.into(), &values).len();
        assert!(first.is_full && kept > 10 && kept < 100, "{kept}");
        // What is there already can be another one, and a new one waits until something is held no more.
        let again = Value::Object([series("0")].into_iter().collect());
        let new = Value::Object([series("new")].into_iter().collect());
        assert_eq!(fit(&mut room, now).all(again, &values).len(), 1);
        assert!(fit(&mut room, now).all(new.clone(), &values).is_empty());
        let later = now + Duration::from_secs(61);
        assert_eq!(fit(&mut room, later).all(new, &values).len(), 1);

        // Of a name that has no room nobody is asked for a picture.
        let (mut room, mut asked) = (Room::default(), 0);
        let mut picture = |_: &str, _: &str| {
            asked += 1;
            Some(String::new())
        };
        let names = |from: usize| {
            let all = (from..from + MOST_NAMES).map(|n| (format!("p.{n}"), "x".into()));
            Value::Object(all.collect())
        };
        for (from, kept) in [(0, MOST_NAMES), (MOST_NAMES, 0)] {
            let mut fit = Fit {
                picture: &mut picture,
                ..fit(&mut room, now)
            };
            assert_eq!(fit.all(names(from), &values).len(), kept);
        }
        assert_eq!(asked, MOST_NAMES);
        // Once those are held no more there is room for as many others.
        let mut fit = fit(&mut room, later);
        assert!(fit.all(names(MOST_NAMES), &values).is_empty() && fit.dropped.len() == 1);
        let said = fit.dropped.first().expect("said");
        assert!(!said.contains("too many"), "{said}");
    }

    #[test]
    fn only_what_is_declared_stays() {
        let values = json!({
            "cpu": {}, "name": { "type": "text" }, "temp.*": {}, "at": { "type": "time" },
            "state": { "type": "word", "states": { "up": "ok" } }, "photo": { "type": "picture" },
            "disks": { "type": "list", "key": "id", "fields": { "id": { "type": "id" }, "load": {}, "label": { "type": "text" } } }
        });
        let got = json!({
            "cpu": "12", "name": "a\u{202e}b", "temp.cpu": 40, "temp.a.b": 1, "temp.a b": 1, "other": 1, "at": null,
            // A word it has no colour for is still what the server says.
            "state": "migrating", "photo": "http://127.0.0.1/x.png",
            "disks": [{ "id": 1, "load": 5 }, { "id": "1" }, { "load": 1 }, 7, { "id": "b", "load": "x", "more": 1 }]
        });
        let mut room = Room::default();
        let mut fit = super::tests::fit(&mut room, Instant::now());
        let kept: Map<_, _> = fit.all(got, &values).into_iter().collect();
        assert_eq!(
            Value::Object(kept),
            json!({ "name": "ab", "temp.cpu": 40, "at": null, "state": "migrating",
                "disks": [{ "id": 1, "load": 5 }, { "id": "b", "load": null }] })
        );
        assert_eq!(fit.dropped.len(), 8, "{:?}", fit.dropped);
        let said = fit.dropped.iter().cloned().collect::<String>();
        assert!(
            !said.contains("127.0.0.1") && !said.contains("12"),
            "{said}"
        );
        for (n, is_kept) in [(MOST_ROWS, true), (MOST_ROWS + 1, false)] {
            let rows: Vec<_> = (0..n).map(|id| json!({ "id": id })).collect();
            let mut room = Room::default();
            let mut fit = super::tests::fit(&mut room, Instant::now());
            let kept = fit.all(json!({ "disks": rows }), &values);
            assert_eq!(kept[0].1.as_array().map(Vec::len), Some(MOST_ROWS));
            assert_eq!(fit.dropped.is_empty(), is_kept);
        }
    }
}
