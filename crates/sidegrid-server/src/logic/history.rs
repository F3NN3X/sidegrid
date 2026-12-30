//! What the alerts said, the last 200 and a few that were only tried out, also those of before the server started. It is written soon after a change, and only to its own file:
//! an alert can say what is nobody else's business, so none of it is in the log or in a backup.
use super::carried::{Carried, Was};
use super::time::Time;
use super::told;
use crate::store::Store;
use serde_json::{Value, json};
use sidegrid_logic::alerts::{Row, trim};
use sidegrid_logic::text::has_values;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

const FILE: &str = "alert-history.json";
/// It is written this long after a change, with all that changed since.
const SOON: Duration = Duration::from_secs(1);
/// From one time to the next, when alerts come and go all the time.
const BETWEEN: Duration = Duration::from_secs(5);
/// When it could not be written, it is tried again after this long.
const AGAIN: Duration = Duration::from_secs(10);

/// So many of them a card can show.
const SHOWN: usize = 50;

struct Kept {
    /// Its id, as long as this server is the one that knows it.
    id: Option<String>,
    /// Its alert was there when the logic broke, and can still be.
    goes_on: bool,
    row: Value,
}

pub struct History {
    /// The newest first.
    kept: Vec<Kept>,
    /// The same, as the studio is given them.
    rows: Arc<Vec<Value>>,
    /// When what changed is to be written.
    write_at: Option<Instant>,
    wrote: Option<Instant>,
    /// What there was can't be read yet, so nothing is written over it.
    unread: bool,
}

/// What there was before this start. None while it can't be read. What can't be used is put aside, and only then there is nothing.
pub fn read(store: &Store) -> Option<Vec<Value>> {
    let Some(found) = store.own_file(FILE).ok()? else {
        return Some(Vec::new());
    };
    let found: Value = serde_json::from_slice(&found).unwrap_or_default();
    let rows = found["rows"].as_array().filter(|_| found["format"] == 1);
    let Some(rows) = rows else {
        let file = store.root().join("state").join(FILE);
        let aside = store.put_aside(&file, "It can't be read.", 3);
        return aside.ok().map(|()| Vec::new());
    };
    let rows = rows.iter().filter(|row| row.is_object()).cloned();
    let ended = rows.map(|mut row| {
        if row["ended"].is_null() {
            // Nobody saw how it went on.
            row["ended"] = found["written"].clone();
            row["why"] = "stopped".into();
        }
        row
    });
    Some(ended.collect())
}

impl History {
    pub fn new(found: Option<Vec<Value>>) -> Self {
        let mut history = Self {
            kept: Vec::new(),
            rows: Arc::default(),
            write_at: None,
            wrote: None,
            unread: true,
        };
        history.take(found);
        history
    }

    /// Whether what there was still has to be read.
    pub fn is_unread(&self) -> bool {
        self.unread
    }

    pub fn take(&mut self, found: Option<Vec<Value>>) {
        let Some(found) = found.filter(|_| self.unread) else {
            return;
        };
        self.unread = false;
        let old = found.into_iter().map(|row| Kept {
            id: None,
            goes_on: false,
            row,
        });
        self.kept.extend(old);
        self.told();
    }

    fn told(&mut self) {
        trim(&mut self.kept, |kept| kept.row["test"] == true);
        self.rows = Arc::new(self.kept.iter().map(|kept| kept.row.clone()).collect());
    }

    /// Takes over what is new in the machine's own.
    pub fn follow(&mut self, rows: &[Row], time: Time) {
        let mut differs = false;
        // The oldest first, so the newest ends up in front.
        for new in rows.iter().rev() {
            let known = self
                .kept
                .iter()
                .position(|k| k.id.as_ref() == Some(&new.id));
            let known = known.or_else(|| {
                // One that was there before the logic broke goes on in its own line.
                let before = |k: &Kept| k.goes_on && k.row["alert"] == new.alert.as_str();
                self.kept.iter().position(|k| !new.test && before(k))
            });
            let Some(known) = known.map(|at| &mut self.kept[at]) else {
                let kept = Kept {
                    id: Some(new.id.clone()),
                    goes_on: false,
                    row: row(new, time),
                };
                self.kept.insert(0, kept);
                differs = true;
                continue;
            };
            known.id = Some(new.id.clone());
            known.goes_on = false;
            let known = &mut known.row;
            for (key, at) in [("ended", new.ended), ("seen", new.seen)] {
                if let Some(at) = at.filter(|_| known[key].is_null()) {
                    known[key] = time.wall(at).into();
                    differs = true;
                }
            }
            let why = new.why.map(|why| json!(why));
            for (key, value) in [("why", why), ("quiet", Some(new.quiet.into()))] {
                if let Some(value) = value.filter(|value| known[key] != *value) {
                    known[key] = value;
                    differs = true;
                }
            }
        }
        if differs {
            self.changed(time.at);
        }
    }

    fn changed(&mut self, at: Instant) {
        let after = self.wrote.map(|wrote| wrote + BETWEEN);
        self.write_at
            .get_or_insert((at + SOON).max(after.unwrap_or(at)));
        self.told();
    }

    /// The logic begins again: nothing has the ids of before. Gives the alerts that can still be there, with whether somebody has seen
    /// them. Of each only the last time counts.
    pub fn again(&mut self, time: Time) -> Carried {
        let (mut carried, mut met) = (Carried::default(), BTreeSet::new());
        for kept in &mut self.kept {
            if kept.id.take().is_none() && !kept.goes_on {
                continue;
            }
            let row = &mut kept.row;
            let alert = row["alert"].as_str().unwrap_or_default().to_string();
            let is_last = row["test"] != true && met.insert(alert.clone());
            let was = match (row["ended"].is_null(), row["why"].is_null()) {
                (true, _) => Some(Was::Open),
                (false, true) if !row["seen"].is_null() => Some(Was::Seen),
                _ => None,
            };
            kept.goes_on = is_last && was.is_some();
            if let Some(was) = was.filter(|_| is_last) {
                carried.was.insert(alert, was);
            } else if was == Some(Was::Open) {
                row["ended"] = time.wall(time.now).into();
                row["why"] = "stopped".into();
            }
        }
        if !met.is_empty() {
            self.changed(time.at);
        }
        carried
    }

    /// These alerts of before are over, and nobody saw when.
    pub fn over(&mut self, alerts: &[String], time: Time) {
        let is_it = |k: &&mut Kept| {
            let alert = k.row["alert"].as_str().unwrap_or_default();
            k.goes_on && alerts.iter().any(|id| id == alert)
        };
        let mut differs = false;
        for kept in self.kept.iter_mut().filter(is_it) {
            kept.goes_on = false;
            if kept.row["ended"].is_null() {
                kept.row["ended"] = time.wall(time.now).into();
                kept.row["why"] = "over".into();
                differs = true;
            }
        }
        if differs {
            self.changed(time.at);
        }
    }

    /// When there is something to write.
    pub fn write_at(&self) -> Option<Instant> {
        self.write_at.filter(|_| !self.unread)
    }

    pub fn rows(&self) -> Arc<Vec<Value>> {
        Arc::clone(&self.rows)
    }

    /// The newest of them, without tests, as rows of the value `alerts.history`, with only what a card shows. As in `alerts`, of a text that
    /// names values there is only what was wrong.
    pub fn shown(&self) -> Vec<Value> {
        let row = |row: &Value| {
            let (alert, started) = (row["alert"].as_str().unwrap_or_default(), &row["started"]);
            let mut shown = json!({
                "id": format!("{alert} {started}"), "name": row["title"], "state": row["severity"], "since": started,
            });
            if !row["ended"].is_null() {
                shown["ended"] = row["ended"].clone();
            }
            let text = &row["text"];
            let template = text["template"].as_str();
            let is_plain = template.is_some_and(|text| !has_values(text));
            if row["names"].is_string() {
                shown["text"] = row["names"].clone();
            } else if is_plain && text["template"] != row["title"] {
                shown["text"] = text["template"].clone();
            }
            shown
        };
        let real = self.rows.iter().filter(|row| row["test"] != true);
        real.take(SHOWN).map(row).collect()
    }

    /// What is to be written, when it is time to. `last`: there is no later.
    pub fn due(&mut self, now: Instant, last: bool) -> Option<Vec<u8>> {
        self.write_at().filter(|at| last || now >= *at)?;
        self.write_at = None;
        self.wrote = Some(now);
        let file = json!({ "format": 1, "written": crate::clock::millis(), "rows": *self.rows });
        Some(file.to_string().into_bytes())
    }

    /// It could not be written after all.
    pub fn failed(&mut self, now: Instant) {
        self.write_at = Some(now + AGAIN);
    }
}

pub fn write(store: &Store, file: &[u8]) -> bool {
    store.write_own_file(FILE, file).is_ok()
}

/// A line of the history, as `WireAlertsNow` has it.
fn row(row: &Row, time: Time) -> Value {
    let mut told = json!({
        "alert": row.alert, "title": row.title, "severity": row.severity, "text": told::text(&row.text),
        "started": time.wall(row.started), "quiet": row.quiet, "test": row.test,
    });
    for (key, at) in [("ended", row.ended), ("seen", row.seen)] {
        if let Some(at) = at {
            told[key] = time.wall(at).into();
        }
    }
    if let Some(names) = &row.names {
        told["names"] = names.clone().into();
    }
    if let Some(why) = row.why {
        told["why"] = json!(why);
    }
    told
}
