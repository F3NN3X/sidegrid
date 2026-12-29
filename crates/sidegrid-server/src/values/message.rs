//! What one page has heard, and the message that brings it up to now. There is no queue: whoever reads slowly has missed more, and
//! gets that in one message.
use super::held::{Copied, Held};
use super::pattern::Asked;
use crate::displays::may::May;
use serde_json::{Map, Value, json};
use sidegrid_sources::State;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

struct Heard {
    name: Arc<str>,
    slot: usize,
    /// The version of the whole when it was last told, or 0.
    seen: u64,
    /// It goes out more often, because it is asked for by its name.
    fast: bool,
}

/// The names a page asked for, and how far it is with each.
#[derive(Default)]
pub struct Listener {
    asked: Arc<Asked>,
    /// Of a display: it is told nothing but this, whatever it asked for.
    may: Option<Arc<May>>,
    names: Vec<Heard>,
    /// As many of the slots were looked at, in this order of them.
    looked: usize,
    order: u64,
    states: u64,
}

struct New {
    name: Arc<str>,
    /// None when only that it is old is new.
    value: Option<Copied>,
    /// When it was read, if that is to be said.
    late: Option<u64>,
}

/// What there is to say, copied from what is held, so that it is written without holding up the sources.
pub struct News {
    pub at: u64,
    full: bool,
    values: Vec<New>,
    states: Vec<(Arc<str>, State)>,
    all_states: bool,
}

fn told(state: State) -> Value {
    match state {
        State::Waiting => json!({ "state": "waiting" }),
        State::Ok { note: None } => json!({ "state": "ok" }),
        State::Ok { note: Some(note) } => json!({ "state": "ok", "note": note }),
        State::Stopped { code, say } => json!({ "state": "stopped", "code": code, "say": say }),
    }
}

impl News {
    /// Says a value too that is held somewhere else.
    pub fn say(&mut self, name: &str, value: Value) {
        self.values.push(New {
            name: name.into(),
            value: Some(Copied::Whole(value)),
            late: None,
        });
    }

    fn message(&self, full: bool) -> Map<String, Value> {
        let mut message = Map::from_iter([("at".to_string(), self.at.into())]);
        if full {
            message.insert("full".into(), true.into());
        }
        message
    }

    /// The values, as `WireLiveValues`. None when there is nothing to say of them.
    pub fn values(&mut self) -> Option<Value> {
        let (mut set, mut rows, mut late) = (Map::new(), Map::new(), Map::new());
        for new in self.values.drain(..) {
            let name = new.name.to_string();
            if let Some(read) = new.late {
                late.insert(name.clone(), read.into());
            }
            match new.value {
                Some(Copied::Whole(value)) => _ = set.insert(name, value),
                Some(Copied::Rows(changed)) => _ = rows.insert(name, changed),
                None => {}
            }
        }
        let mut message = self.message(self.full);
        let nothing = message.len();
        for (part, of) in [("set", set), ("rows", rows), ("late", late)] {
            if !of.is_empty() || (self.full && part == "set") {
                message.insert(part.into(), of.into());
            }
        }
        (message.len() > nothing).then(|| message.into())
    }

    /// The states of the sources, as `WireLiveSources`.
    pub fn states(&mut self) -> Option<Value> {
        let states = self.states.drain(..);
        let sources: Map<_, _> = states.map(|(id, s)| (id.to_string(), told(s))).collect();
        let mut message = self.message(self.all_states);
        let has_some = !sources.is_empty() || self.all_states;
        message.insert("sources".into(), sources.into());
        has_some.then(|| message.into())
    }
}

impl Listener {
    /// Listens to other names. What it has of those it keeps is still so; the others come whole.
    pub fn ask(&mut self, held: &Held, asked: Arc<Asked>) {
        self.asked = asked;
        self.look_again(held);
    }

    /// From now on it is told only what is in this.
    pub fn only(&mut self, held: &Held, may: Arc<May>) {
        // What it wasn't told of a list before has no news later.
        for heard in &mut self.names {
            let before = self.may.as_ref().and_then(|may| may.rows(&heard.name));
            if before != may.rows(&heard.name) {
                heard.seen = 0;
            }
        }
        self.may = Some(may);
        self.look_again(held);
    }

    pub fn wants(&self, name: &str) -> bool {
        self.asked.fits(name) && self.may.as_ref().is_none_or(|may| may.value(name))
    }

    fn look_again(&mut self, held: &Held) {
        let had = std::mem::take(&mut self.names).into_iter();
        let had: HashMap<_, _> = had.map(|h| (h.name, h.seen)).collect();
        (self.looked, self.order) = (0, held.order());
        self.look(held);
        for heard in &mut self.names {
            heard.seen = had.get(&heard.name).copied().unwrap_or(0);
        }
    }

    /// Finds its names among those that are new.
    fn look(&mut self, held: &Held) {
        if self.order != held.order() {
            return self.look_again(held);
        }
        for (slot, new) in held.slots().iter().enumerate().skip(self.looked) {
            if self.wants(&new.name) {
                self.names.push(Heard {
                    name: Arc::clone(&new.name),
                    slot,
                    seen: 0,
                    fast: new.is_fast() && self.asked.names_it(&new.name),
                });
            }
        }
        self.looked = held.slots().len();
    }

    /// What there is to say. `fast`: only of what goes out more often, and nothing of the sources.
    pub fn next(&mut self, held: &Held, fast: bool, at: u64, now: Instant) -> News {
        self.look(held);
        let mut news = News {
            at,
            full: false,
            values: Vec::new(),
            states: Vec::new(),
            all_states: self.states == 0,
        };
        for heard in &mut self.names {
            let slot = &held.slots()[heard.slot];
            if (fast && !heard.fast) || (heard.seen > 0 && slot.touched() <= heard.seen) {
                continue;
            }
            let is_new = heard.seen == 0 || slot.changed() > heard.seen;
            let age = slot.late(now);
            news.values.push(New {
                name: Arc::clone(&heard.name),
                value: is_new.then(|| {
                    match self.may.as_ref().and_then(|may| may.rows(&heard.name)) {
                        Some(rows) => slot.copy(heard.seen).only(slot.key(), rows),
                        None => slot.copy(heard.seen),
                    }
                }),
                late: age.map(|age| at.saturating_sub(age.as_millis() as u64)),
            });
            heard.seen = held.version();
        }
        if !fast {
            // Who has one that is gone hears again of all there are.
            news.all_states |= held.left() > self.states;
            let seen = if news.all_states { 0 } else { self.states };
            let new = held.states(seen);
            let new = new.filter(|(id, _)| self.may.as_ref().is_none_or(|may| may.source(id)));
            news.states = new
                .map(|(id, state)| (Arc::clone(id), state.clone()))
                .collect();
            self.states = held.version();
        }
        news
    }

    /// All there is now, for a page that has nothing.
    pub fn all(&mut self, held: &Held, at: u64, now: Instant) -> News {
        for heard in &mut self.names {
            heard.seen = 0;
        }
        let news = self.next(held, false, at, now);
        News { full: true, ..news }
    }

    /// Whether anything it listens to goes out more often.
    pub fn is_fast(&self) -> bool {
        self.names.iter().any(|heard| heard.fast)
    }
}
