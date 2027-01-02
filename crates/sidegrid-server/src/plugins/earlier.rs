//! Older readings that a script hands over once for a connection (`earlier` in plugin.json), so that its graphs don't begin empty. Which
//! asks have done it is written beside the notes of the connection, and goes with it.
use super::fit::{LONGEST_NAME, is_name};
use super::one::One;
use crate::clock;
use crate::history::{Earlier, NOT_SET, OLDEST};
use crate::packages::notes_in;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::time::Duration;

/// So many readings a value can have. The history says how many a connection can have together.
const OF_ONE: usize = 3000;
/// One that failed is tried again after this, and after twice as long each time. Nobody waits for it.
const AGAIN: Duration = Duration::from_secs(600);
/// After so many tries, which take most of a day, it isn't tried again until the next start.
pub const TRIES: u32 = 8;

/// How long after this many tries the next one is.
pub fn again(tries: u32) -> Duration {
    AGAIN * 2u32.pow(tries.clamp(1, TRIES) - 1)
}

/// Where it is written what a connection has handed over, from `state` down.
pub fn done_of(package: &str, connection: &str) -> String {
    format!("{}/earlier-{connection}.json", notes_in(package))
}

/// What is fit to be kept, and why the rest isn't.
#[derive(Default)]
pub struct Found {
    pub all: Vec<Earlier>,
    /// There was something, fit or not.
    pub is_any: bool,
    pub dropped: BTreeSet<String>,
}

/// What the function returned: for each name a list of a time and a number. They are put in the order of time. Of two with the same time
/// the first counts, and what lies in the future or too far back is left out.
pub fn read(got: Value, source: &str, has_history: impl Fn(&str) -> bool, now: u64) -> Found {
    let mut found = Found::default();
    let mut drop = |what: &str| {
        found.dropped.insert(format!("older readings: {what}"));
    };
    let Value::Object(got) = got else {
        drop("a function returns an object");
        return found;
    };
    let mut is_any = false;
    for (name, readings) in got {
        let whole = format!("{source}.{name}");
        is_any |= readings.as_array().is_none_or(|all| !all.is_empty());
        if name.len() > LONGEST_NAME || !is_name(&name) || !has_history(&whole) {
            drop("a name is left out that keeps no history");
            continue;
        }
        let Value::Array(readings) = readings else {
            drop("a name is left out that has no list");
            continue;
        };
        let many = readings.len();
        let pairs = readings.iter().filter_map(pair);
        let mut pairs: Vec<_> = pairs
            .filter(|(at, _)| *at <= now && now - at <= OLDEST)
            .collect();
        if pairs.len() < many {
            drop(
                "some are left out that are no [time, number], in the future, or older than 30 days. A time is in milliseconds since 1970",
            );
        }
        pairs.sort_by_key(|(at, _)| *at);
        pairs.dedup_by_key(|(at, _)| *at);
        if pairs.len() > OF_ONE {
            drop("the oldest are left out, there are too many of one value");
            pairs.drain(..pairs.len() - OF_ONE);
        }
        if !pairs.is_empty() {
            found.all.push(Earlier {
                name: whole.into(),
                readings: pairs,
            });
        }
    }
    found.is_any = is_any;
    found
}

/// A time and a number, or that from then on there is none.
fn pair(one: &Value) -> Option<(u64, Option<f32>)> {
    let [at, number] = one.as_array()?.as_slice() else {
        return None;
    };
    let at = at.as_f64().filter(|at| *at >= 0.0)? as u64;
    let number = match number {
        Value::Null => None,
        Value::Bool(is_on) => Some(f32::from(*is_on)),
        number => Some(number.as_f64()? as f32).filter(|n| n.is_finite()),
    };
    Some((at, number))
}

impl One {
    /// The asks that have handed over theirs. None when that can't be read: then nobody knows, and nothing is asked for again.
    pub fn handed_over(&self) -> Option<BTreeSet<String>> {
        let file = self.store.own_file(&done_of(&self.package, self.id()));
        match file.ok()? {
            Some(text) => serde_json::from_slice(&text).ok(),
            None => Some(BTreeSet::new()),
        }
    }

    /// Keeps what an ask brought, and that it did. Gives whether it is done, and what there is to say in the log. It isn't done when
    /// something came and nothing of it could be used: the plugin can be mended, and a value can get its first reading later.
    pub fn hand_over(
        &self,
        ask: &str,
        got: Value,
        holds: Duration,
    ) -> Result<(bool, BTreeSet<String>), String> {
        let now = clock::millis();
        if now < NOT_SET {
            return Err("the clock of this PC isn't set".into());
        }
        let has_history = |name: &str| self.values.has_history(name);
        let mut found = read(got, &self.source, has_history, now);
        let mut known = 0;
        if !found.all.is_empty() {
            let may = || !self.is_over();
            let all = (&*self.source, &*found.all);
            let handed = self.values.hand_over(all, holds, &may)?;
            known = handed.known;
            let left = handed.left.iter();
            found
                .dropped
                .extend(left.map(|why| format!("older readings: {why}")));
        }
        let is_done = known > 0 || !found.is_any;
        if is_done {
            self.has_handed_over(ask);
        }
        Ok((is_done, found.dropped))
    }
}

/// The asks as they are written.
pub fn written(asks: &BTreeSet<String>) -> Vec<u8> {
    json!(asks).to_string().into_bytes()
}
