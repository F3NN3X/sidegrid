//! Every value there is, once: what it is now, when it was read, and in which version of the whole it last changed.
use super::about::{About, Traits};
use super::rows::Rows;
use serde_json::Value;
use sidegrid_sources::{Reading, State};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// More names than any PC has. A source that makes up more is not followed.
const MOST: usize = 20_000;
/// A value that is read all the time is told to be older than the message after this part of the time it lasts. Some are only read
/// every five seconds of twelve.
const LATE: f32 = 2.0 / 3.0;
/// A source can be without an answer for this long before its values are told to be old.
const PAUSE: Duration = Duration::from_secs(2);
/// A name that is empty, that nobody asks for and that wasn't published for this long gives its place back.
const UNUSED: Duration = Duration::from_secs(3600);

/// A value as it is to be told.
pub enum Copied {
    Whole(Value),
    /// What changed in a list, as `WireRows`.
    Rows(Value),
}

enum Now {
    One(Value),
    List(Rows),
}

pub struct Slot {
    pub name: Arc<str>,
    source: usize,
    traits: Traits,
    now: Now,
    read: Instant,
    /// The version in which its value changed.
    changed: u64,
    /// It was read longer ago than what is told with it, since this version.
    late: Option<u64>,
}

struct Source {
    id: &'static str,
    state: State,
    changed: u64,
    /// Since when it doesn't read.
    down: Option<Instant>,
    /// What it published last.
    last: Vec<usize>,
}

/// What came of something that was told: which of the two lanes has something new, and what the history is to keep.
#[derive(Default)]
pub struct Told {
    pub slow: bool,
    pub fast: bool,
    pub keep: Vec<(Arc<str>, Option<f64>)>,
}

pub struct Held {
    about: Arc<About>,
    slots: Vec<Slot>,
    names: HashMap<Arc<str>, usize>,
    sources: Vec<Source>,
    /// Goes up with every change.
    version: u64,
    /// Goes up when names gave their places back, and the others moved up.
    order: u64,
    /// There was no room for a name.
    pub is_full: bool,
}

/// A value as a point of its history.
fn number(value: &Value) -> Option<f64> {
    value.as_f64().or_else(|| value.as_bool().map(f64::from))
}

impl Slot {
    fn is_empty(&self) -> bool {
        matches!(&self.now, Now::One(Value::Null))
    }

    fn is(&self, value: &Value) -> bool {
        match (&self.now, value) {
            (Now::One(own), value) => own == value,
            (Now::List(rows), Value::Array(new)) => rows.is(new),
            _ => false,
        }
    }

    fn put(&mut self, value: Value, version: u64) {
        self.changed = version;
        self.now = match (
            value,
            std::mem::replace(&mut self.now, Now::One(Value::Null)),
        ) {
            (Value::Array(new), Now::List(mut rows)) => {
                rows.replace(new, version);
                Now::List(rows)
            }
            (Value::Array(new), _) if self.traits.key.is_some() => {
                let key = self.traits.key.as_deref().unwrap_or_default();
                Now::List(Rows::new(key, new, version))
            }
            (value, _) => Now::One(value),
        };
    }

    /// It was read again just now. Whether it was told to be old, so that has to be taken back.
    fn read_again(&mut self, now: Instant, version: u64) -> bool {
        self.read = now;
        if self.late.take().is_none() {
            return false;
        }
        self.changed = version;
        if let Now::List(rows) = &mut self.now {
            rows.again(version);
        }
        true
    }

    pub fn is_fast(&self) -> bool {
        self.traits.fast
    }

    /// The last version in which there was something to say about it.
    pub fn touched(&self) -> u64 {
        self.changed.max(self.late.unwrap_or(0))
    }

    pub fn changed(&self) -> u64 {
        self.changed
    }

    /// For a list: the field that names a row.
    pub fn key(&self) -> Option<&str> {
        self.traits.key.as_deref()
    }

    /// The whole value.
    pub fn value(&self) -> Value {
        match &self.now {
            Now::One(value) => value.clone(),
            Now::List(rows) => rows.all(),
        }
    }

    /// How long ago it was read, when that is to be said.
    pub fn late(&self, now: Instant) -> Option<Duration> {
        self.late.map(|_| now.saturating_duration_since(self.read))
    }

    /// What there is to tell who has this version: only what changed, when that is enough.
    pub fn copy(&self, seen: u64) -> Copied {
        match &self.now {
            Now::One(value) => Copied::Whole(value.clone()),
            Now::List(rows) if rows.goes_on_from(seen) => Copied::Rows(rows.since(seen)),
            Now::List(rows) => Copied::Whole(rows.all()),
        }
    }
}

impl Held {
    pub fn new(about: Arc<About>, sources: &[&'static str], now: Instant) -> Self {
        let source = |id: &&'static str| Source {
            id,
            state: State::Waiting,
            changed: 1,
            down: Some(now),
            last: Vec::new(),
        };
        Self {
            about,
            slots: Vec::new(),
            names: HashMap::new(),
            sources: sources.iter().map(source).collect(),
            version: 1,
            order: 0,
            is_full: false,
        }
    }

    /// Whoever knows slots by their number has to find them again when this is another one.
    pub fn order(&self) -> u64 {
        self.order
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// Every name there is, the newest last.
    pub fn slots(&self) -> &[Slot] {
        &self.slots
    }

    pub fn find(&self, name: &str) -> Option<&Slot> {
        self.names.get(name).map(|at| &self.slots[*at])
    }

    /// Whether a source is read now.
    pub fn is_ok(&self, source: &str) -> bool {
        let found = self.sources.iter().find(|s| s.id == source);
        found.is_some_and(|s| matches!(s.state, State::Ok { .. }))
    }

    fn source(&self, id: &str) -> Option<usize> {
        self.sources.iter().position(|s| s.id == id)
    }

    fn slot(&mut self, name: &str, source: usize, now: Instant) -> Option<usize> {
        if let Some(at) = self.names.get(name) {
            return Some(*at);
        }
        if self.slots.len() >= MOST {
            self.is_full = true;
            return None;
        }
        let name: Arc<str> = name.into();
        self.slots.push(Slot {
            traits: self.about.traits(&name),
            name: Arc::clone(&name),
            source,
            now: Now::One(Value::Null),
            read: now,
            changed: self.version + 1,
            late: None,
        });
        self.names.insert(name, self.slots.len() - 1);
        Some(self.slots.len() - 1)
    }

    pub fn publish(&mut self, source: &str, readings: Vec<Reading>, now: Instant) -> Told {
        let mut told = Told::default();
        let Some(source) = self.source(source) else {
            return told;
        };
        let version = self.version + 1;
        let mut last = Vec::with_capacity(readings.len());
        for reading in readings {
            let names = self.slots.len();
            let Some(at) = self.slot(&reading.name, source, now) else {
                continue;
            };
            last.push(at);
            let first = at == names;
            let slot = &mut self.slots[at];
            let mut new = slot.read_again(now, version) || first;
            if slot.traits.history {
                told.keep
                    .push((Arc::clone(&slot.name), number(&reading.value)));
            }
            if !slot.is(&reading.value) {
                slot.put(reading.value, version);
                new = true;
            }
            told.fast |= new && slot.traits.fast;
            // Who listens only to the slow lane doesn't know yet that it is a fast one.
            told.slow |= new && (first || !slot.traits.fast);
        }
        self.sources[source].last = last;
        self.changed(&told);
        told
    }

    /// What a source published last is still so.
    pub fn fresh(&mut self, source: &str, now: Instant) -> Told {
        let mut told = Told::default();
        let Some(source) = self.source(source) else {
            return told;
        };
        let version = self.version + 1;
        for at in &self.sources[source].last {
            let slot = &mut self.slots[*at];
            told.slow |= slot.read_again(now, version);
            if slot.traits.history
                && let Now::One(value) = &slot.now
            {
                told.keep.push((Arc::clone(&slot.name), number(value)));
            }
        }
        self.changed(&told);
        told
    }

    fn changed(&mut self, told: &Told) {
        if told.slow || told.fast {
            self.version += 1;
        }
    }

    /// Whether that is another state than it had.
    pub fn state(&mut self, source: &str, state: State, now: Instant) -> bool {
        let Some(at) = self.source(source) else {
            return false;
        };
        let source = &mut self.sources[at];
        match state {
            State::Ok { .. } => source.down = None,
            _ => source.down = source.down.or(Some(now)),
        }
        if source.state == state {
            return false;
        }
        self.version += 1;
        source.state = state;
        source.changed = self.version;
        true
    }

    /// Looks at the ages: what is past its time is empty, and what wasn't read for a while is told to be old.
    pub fn age(&mut self, now: Instant) -> Told {
        let mut told = Told::default();
        let version = self.version + 1;
        for slot in self.slots.iter_mut().filter(|s| !s.is_empty()) {
            let age = now.saturating_duration_since(slot.read);
            if slot.traits.keep.is_some_and(|keep| age >= keep) {
                slot.put(Value::Null, version);
                slot.late = None;
                if slot.traits.history {
                    told.keep.push((Arc::clone(&slot.name), None));
                }
            } else {
                let down = self.sources[slot.source].down;
                let down = down.is_some_and(|since| now.saturating_duration_since(since) >= PAUSE);
                if slot.late.is_some()
                    || !(down
                        || slot
                            .traits
                            .keep
                            .is_some_and(|keep| age >= keep.mul_f32(LATE)))
                {
                    continue;
                }
                slot.late = Some(version);
            }
            told.fast |= slot.traits.fast;
            told.slow |= !slot.traits.fast;
        }
        self.changed(&told);
        told
    }

    /// Has the names give their places back that nobody needs. `is_asked` says whether a page listens to one.
    pub fn let_go(&mut self, now: Instant, is_asked: impl Fn(&str) -> bool) {
        let old = |s: &Slot| now.saturating_duration_since(s.read) >= UNUSED;
        let is_unused = |s: &Slot| s.is_empty() && old(s) && !is_asked(&s.name);
        let stay: Vec<bool> = self.slots.iter().map(|s| !is_unused(s)).collect();
        if stay.iter().all(|stays| *stays) {
            return;
        }
        let mut left = 0;
        let place = |stays: &bool| {
            left += usize::from(*stays);
            stays.then(|| left - 1)
        };
        let places: Vec<Option<usize>> = stay.iter().map(place).collect();
        let mut stays = stay.into_iter();
        self.slots.retain(|_| stays.next().unwrap_or(true));
        let names = self.slots.iter().enumerate();
        self.names = names.map(|(at, s)| (Arc::clone(&s.name), at)).collect();
        for source in &mut self.sources {
            let last = source.last.iter();
            source.last = last.filter_map(|at| places[*at]).collect();
        }
        self.order += 1;
        self.is_full = false;
    }

    /// The states of the sources that changed since a version, by id.
    pub fn states(&self, seen: u64) -> impl Iterator<Item = (&'static str, &State)> {
        let new = self.sources.iter().filter(move |s| s.changed > seen);
        new.map(|s| (s.id, &s.state))
    }
}
