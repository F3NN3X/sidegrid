//! What is known of the names that the rules, the alerts and the islands read. It is looked at after every change, so it copies only
//! what is another one.
use super::held::Held;
use super::pattern::Pattern;
use super::{Stands, Values};
use serde_json::Value;
use sidegrid_formats::names::safe;
use sidegrid_logic::Called;
use std::collections::HashMap;

/// A name that is a field of one row of a list: the list, the key of the row, and the field.
pub fn row_of(name: &str) -> Option<(&str, &str, &str)> {
    let (front, field) = name.rsplit_once('.')?;
    let (list, key) = front.rsplit_once('.')?;
    Some((list, key, field))
}

#[derive(Default)]
pub struct Known {
    of: Stands,
    /// What was asked for.
    asked: Vec<String>,
    /// Those, and the tops.
    names: Vec<String>,
    /// What says how high some of them go.
    tops: HashMap<String, String>,
    /// The version in which each was last copied, 0 when it wasn't there.
    seen: HashMap<String, u64>,
    values: HashMap<String, Value>,
    units: HashMap<String, String>,
    called: HashMap<String, Called>,
}

impl Known {
    pub fn of(of: Stands) -> Self {
        Self {
            of,
            ..Self::default()
        }
    }

    pub fn get(&self, name: &str) -> Option<&Value> {
        self.values.get(name)
    }

    pub fn unit(&self, name: &str) -> Option<&str> {
        self.units.get(name).map(String::as_str)
    }

    pub fn top(&self, name: &str) -> Option<&str> {
        self.tops.get(name).map(String::as_str)
    }

    pub fn called(&self, name: &str) -> Called {
        self.called.get(name).cloned().unwrap_or_default()
    }

    /// Asks again what people call them: the user can have given one another name, and a row can be called something else.
    pub fn call(&mut self, values: &Values) {
        self.called = values.called(&self.names);
    }

    /// Reads these from now on, and has the sources read them all the time. Whether they are others than before.
    pub fn read(&mut self, names: Vec<String>, values: &Values) -> bool {
        self.read_with(names, &[], values)
    }

    /// The same, with what these of them go to: `left`. That can be known only later, as of a package that comes.
    pub fn read_with(&mut self, names: Vec<String>, left: &[String], values: &Values) -> bool {
        let top = |name: &String| Some((name.clone(), values.top(name)?));
        let tops: HashMap<_, _> = left.iter().filter_map(top).collect();
        if names == self.asked && tops == self.tops {
            return false;
        }
        self.names.clone_from(&names);
        for top in tops.values() {
            if !self.names.contains(top) {
                self.names.push(top.clone());
            }
        }
        (self.asked, self.tops) = (names, tops);
        let names = &self.names;
        let lists = names
            .iter()
            .filter_map(|n| row_of(n))
            .map(|(list, ..)| list);
        let all = names.iter().map(String::as_str).chain(lists);
        let all = all.map(|n| Pattern::Name(n.to_string())).collect();
        values.stand(self.of, all);
        self.values.retain(|name, _| names.contains(name));
        self.seen.retain(|name, _| names.contains(name));
        self.look(values);
        self.call(values);
        true
    }

    /// What these are at this moment. The sources read nothing more for it than they do already.
    pub fn once(names: Vec<String>, values: &Values) -> Self {
        let mut known = Self {
            names,
            ..Self::default()
        };
        known.look(values);
        known.call(values);
        known
    }

    /// Looks again. Whether anything is another one.
    pub fn look(&mut self, values: &Values) -> bool {
        let (names, seen, own) = (&self.names, &mut self.seen, &mut self.values);
        let new = values.look(|held, _, _| {
            let new = names.iter().filter_map(|name| {
                let (version, value) = find(held, name, seen.get(name).copied())?;
                Some((name.clone(), version, value))
            });
            new.collect::<Vec<_>>()
        });
        let mut differs = false;
        for (name, version, value) in new {
            // A name that a source made up says its unit only when it is there.
            if let Some(unit) = values.unit(&name) {
                self.units.insert(name.clone(), unit);
            }
            differs |= own.get(&name) != Some(&value);
            seen.insert(name.clone(), version);
            own.insert(name, value);
        }
        differs
    }
}

/// What the row that a name is about is called now.
pub fn row_name(held: &Held, name: &str) -> Option<String> {
    let (front, _) = name.rsplit_once('.')?;
    let (_, value) = find(held, &format!("{front}.name"), None)?;
    let name = value.as_str().filter(|name| !name.is_empty());
    name.map(str::to_string)
}

/// The value of a name when it is another one than in the version that was seen. One that isn't there is null.
fn find(held: &Held, name: &str, seen: Option<u64>) -> Option<(u64, Value)> {
    let whole = held.find(name);
    let row = whole
        .is_none()
        .then(|| row_of(name))
        .flatten()
        .and_then(|(list, key, field)| Some((held.find(list)?, key, field)));
    let Some(slot) = whole.or(row.map(|(slot, ..)| slot)) else {
        return (seen != Some(0)).then_some((0, Value::Null));
    };
    if seen == Some(slot.changed()) {
        return None;
    }
    let value = slot.value();
    let value = match row {
        None => value,
        Some((slot, key, field)) => {
            let id = slot.key().unwrap_or("id");
            let rows = value.as_array().into_iter().flatten();
            let is_it = |row: &&Value| match &row[id] {
                Value::String(text) => text == key || safe(text) == key,
                Value::Null | Value::Array(_) | Value::Object(_) => false,
                other => safe(&other.to_string()) == key,
            };
            let mut rows = rows.filter(is_it);
            rows.next().map_or(Value::Null, |row| row[field].clone())
        }
    };
    Some((slot.changed(), value))
}
