//! Every value there is, once: what it is now, when it was read, and in which version of the whole it last changed.
use super::about::{About, Declared, Traits, named};
use super::pasts::Pasts;
use super::rows::Rows;
use serde_json::Value;
use sidegrid_sources::{Reading, State, other_pcs};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// More names than any PC has. A source that makes up more is not followed.
const MOST: usize = 20_000;
/// So many of them the plugins can have, so there is always room for what Sidegrid reads itself. And so many one plugin, with all that is
/// connected to it, so there is some for the others.
const MOST_OF_PLUGINS: usize = 10_000;
const MOST_OF_ONE: usize = 4_000;
/// So many the other PCs can have together, beside all of these: nothing of what they say takes a place from this one.
const MOST_OF_PCS: usize = 8_000;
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

impl Copied {
    /// With only the rows that have one of these keys.
    pub fn only(self, field: Option<&str>, keys: &BTreeSet<String>) -> Self {
        let has = |key: &Value| key.as_str().is_some_and(|key| keys.contains(key));
        match self {
            Self::Whole(Value::Array(mut rows)) => {
                rows.retain(|row| has(&row[field.unwrap_or("id")]));
                Self::Whole(rows.into())
            }
            Self::Rows(mut told) => {
                if let Some(set) = told.get_mut("set").and_then(Value::as_object_mut) {
                    set.retain(|key, _| keys.contains(key));
                }
                for part in ["gone", "order"] {
                    if let Some(all) = told.get_mut(part).and_then(Value::as_array_mut) {
                        all.retain(has);
                    }
                }
                Self::Rows(told)
            }
            other => other,
        }
    }
}

enum Now {
    One(Value),
    List(Rows),
}

pub struct Slot {
    pub name: Arc<str>,
    source: usize,
    traits: Traits,
    /// A remote may read what is in it, by what its source brought when it began: what was private stays so until it is emptied.
    pub for_remotes: bool,
    now: Now,
    read: Instant,
    /// The version in which its value changed.
    changed: u64,
    /// It was read longer ago than what is told with it, since this version.
    late: Option<u64>,
    /// Since when nobody knows whether it is still so, though its source goes on.
    lost: Option<Instant>,
}

struct Source {
    id: Arc<str>,
    /// It was taken away. Its place stays, for when it comes back.
    gone: bool,
    state: State,
    changed: u64,
    /// Since when it doesn't read.
    down: Option<Instant>,
    /// What it published last.
    last: Vec<usize>,
    /// Of a plugin: what its package brought when it began to be read. The package can bring something else while it still is.
    brought: Option<Arc<Declared>>,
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
    /// The version in which a source was taken away last.
    left: u64,
    /// There was no room for a name.
    pub is_full: bool,
    /// The rows that have a history.
    pub pasts: Pasts,
}

/// A value as a point of its history.
pub fn number(value: &Value) -> Option<f64> {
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
        self.lost = None;
        if self.late.take().is_none() {
            return false;
        }
        self.changed = version;
        if let Now::List(rows) = &mut self.now {
            rows.again(version);
        }
        true
    }

    /// Has the history keep what its rows are now.
    fn keep_rows(
        &self,
        about: &About,
        pasts: &mut Pasts,
        now: Instant,
        keep: &mut Vec<(Arc<str>, Option<f64>)>,
    ) {
        let fields = self.traits.kept.as_slice();
        match &self.now {
            Now::List(rows) => pasts.read(about, (&self.name, fields), rows, now, keep),
            Now::One(_) if !fields.is_empty() => pasts.gone(&self.name, keep),
            Now::One(_) => {}
        }
    }

    /// How long a reading of it lasts.
    pub fn keep(&self) -> Option<Duration> {
        self.traits.keep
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

impl Source {
    fn new(id: &str, version: u64, now: Instant) -> Self {
        Self {
            id: id.into(),
            gone: false,
            state: State::Waiting,
            changed: version,
            down: Some(now),
            last: Vec::new(),
            brought: None,
        }
    }
}

impl Held {
    pub fn new(about: Arc<About>, sources: &[&str], now: Instant) -> Self {
        let source = |id: &&str| Source::new(id, 1, now);
        Self {
            about,
            slots: Vec::new(),
            names: HashMap::new(),
            sources: sources.iter().map(source).collect(),
            version: 1,
            order: 0,
            left: 0,
            is_full: false,
            pasts: Pasts::default(),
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
        let found = self.source(source).map(|at| &self.sources[at]);
        found.is_some_and(|s| matches!(s.state, State::Ok { .. }))
    }

    fn source(&self, id: &str) -> Option<usize> {
        self.sources.iter().position(|s| *s.id == *id && !s.gone)
    }

    /// Whether there is such a source now.
    pub fn has_source(&self, id: &str) -> bool {
        self.source(id).is_some()
    }

    /// The last version in which a source was taken away.
    pub fn left(&self) -> u64 {
        self.left
    }

    /// Takes in a source that is there from now on, with nothing read. What its values are can be different from the last time.
    pub fn come(&mut self, id: &str, now: Instant) {
        self.version += 1;
        let brought = self.about.brought(&format!("{id}."));
        let new = Source {
            brought: brought.clone(),
            ..Source::new(id, self.version, now)
        };
        let at = self.sources.iter().position(|s| *s.id == *id);
        match at {
            Some(at) => {
                self.sources[at] = new;
                for slot in self.slots.iter_mut().filter(|s| s.source == at) {
                    slot.traits = self.about.traits(&slot.name);
                    // A name from the time it was private can say something itself, so it waits until it is read anew.
                    slot.for_remotes &= self.about.was_for_remotes(&slot.name, brought.as_deref());
                }
            }
            None => self.sources.push(new),
        }
    }

    /// Takes a source away. Its values are empty at once.
    pub fn go(&mut self, id: &str) -> Told {
        let mut told = Told::default();
        let Some(at) = self.source(id) else {
            return told;
        };
        let version = self.version + 1;
        let own = self.slots.iter_mut().filter(|s| s.source == at);
        for slot in own.filter(|s| !s.is_empty()) {
            slot.put(Value::Null, version);
            slot.late = None;
            if slot.traits.history {
                told.keep.push((Arc::clone(&slot.name), None));
            }
            self.pasts.gone(&slot.name, &mut told.keep);
            told.fast |= slot.traits.fast;
        }
        let source = &mut self.sources[at];
        (source.gone, source.last) = (true, Vec::new());
        (self.version, self.left) = (version, version);
        told.slow = true;
        told
    }

    /// How many more names this source can have.
    fn room(&self, source: usize) -> usize {
        let of_pcs = |name: &str| {
            let rest = name.strip_prefix(other_pcs::ID);
            rest.is_some_and(|rest| rest.starts_with('.'))
        };
        let pcs = self.slots.iter().filter(|slot| of_pcs(&slot.name)).count();
        if *self.sources[source].id == *other_pcs::ID {
            return MOST_OF_PCS.saturating_sub(pcs);
        }
        let left = MOST.saturating_sub(self.slots.len() - pcs);
        let id = format!("{}.", self.sources[source].id);
        let Some(own) = named(&id) else {
            return left;
        };
        let (mut of_plugins, mut of_one) = (0, 0);
        for other in self.slots.iter().filter_map(|slot| named(&slot.name)) {
            of_plugins += 1;
            of_one += usize::from(other.package == own.package);
        }
        left.min(MOST_OF_PLUGINS.saturating_sub(of_plugins))
            .min(MOST_OF_ONE.saturating_sub(of_one))
    }

    /// `room`: how many more names the source can have, once that is known. It is counted only for a new one.
    fn slot(
        &mut self,
        name: &str,
        source: usize,
        now: Instant,
        room: &mut Option<usize>,
    ) -> Option<usize> {
        if let Some(at) = self.names.get(name) {
            return Some(*at);
        }
        let left = room.get_or_insert_with(|| self.room(source));
        if *left == 0 {
            self.is_full = true;
            return None;
        }
        *left -= 1;
        let name: Arc<str> = name.into();
        let brought = self.sources[source].brought.as_deref();
        self.slots.push(Slot {
            for_remotes: self.about.was_for_remotes(&name, brought),
            traits: self.about.traits(&name),
            name: Arc::clone(&name),
            source,
            now: Now::One(Value::Null),
            read: now,
            changed: self.version + 1,
            late: None,
            lost: None,
        });
        self.names.insert(name, self.slots.len() - 1);
        Some(self.slots.len() - 1)
    }

    pub fn publish(&mut self, source: &str, readings: Vec<Reading>, now: Instant) -> Told {
        self.publish_for(source, readings, None, now)
    }

    /// The same of readings that last this long, when it isn't the source that says how long.
    pub fn publish_for(
        &mut self,
        source: &str,
        readings: Vec<Reading>,
        keep: Option<Duration>,
        now: Instant,
    ) -> Told {
        let mut told = Told::default();
        let Some(source) = self.source(source) else {
            return told;
        };
        let version = self.version + 1;
        let mut last = Vec::with_capacity(readings.len());
        let mut room = None;
        for reading in readings {
            let names = self.slots.len();
            let Some(at) = self.slot(&reading.name, source, now, &mut room) else {
                continue;
            };
            last.push(at);
            let first = at == names;
            let slot = &mut self.slots[at];
            slot.source = source;
            slot.traits.keep = keep.or(slot.traits.keep);
            let mut new = slot.read_again(now, version) || first;
            if !slot.for_remotes {
                let brought = self.sources[source].brought.as_deref();
                slot.for_remotes = self.about.was_for_remotes(&slot.name, brought);
                new |= slot.for_remotes;
            }
            if slot.traits.history {
                told.keep
                    .push((Arc::clone(&slot.name), number(&reading.value)));
            }
            if !slot.is(&reading.value) {
                slot.put(reading.value, version);
                new = true;
            }
            slot.keep_rows(&self.about, &mut self.pasts, now, &mut told.keep);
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
        let last = self.source(source).map(|at| &self.sources[at].last);
        let last = last.cloned().unwrap_or_default();
        self.are_still(&last, now)
    }

    /// The same of some values of a source, by their names there.
    pub fn still(&mut self, source: &str, names: &BTreeSet<String>, now: Instant) -> Told {
        let own = self.of(source, names);
        self.are_still(&own, now)
    }

    fn of(&self, source: &str, names: &BTreeSet<String>) -> Vec<usize> {
        let own = |name: &String| self.names.get(format!("{source}.{name}").as_str());
        names.iter().filter_map(own).copied().collect()
    }

    /// Nobody knows from now on whether these are still so. They last this long yet.
    pub fn lose(&mut self, source: &str, names: &BTreeSet<String>, keep: Duration, now: Instant) {
        for at in self.of(source, names) {
            let slot = &mut self.slots[at];
            slot.traits.keep = Some(keep);
            (slot.read, slot.lost) = (now, Some(now));
        }
    }

    fn are_still(&mut self, own: &[usize], now: Instant) -> Told {
        let mut told = Told::default();
        let version = self.version + 1;
        for at in own {
            let slot = &mut self.slots[*at];
            told.slow |= slot.read_again(now, version);
            if slot.traits.history
                && let Now::One(value) = &slot.now
            {
                told.keep.push((Arc::clone(&slot.name), number(value)));
            }
            slot.keep_rows(&self.about, &mut self.pasts, now, &mut told.keep);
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
                self.pasts.gone(&slot.name, &mut told.keep);
            } else {
                let down = self.sources[slot.source].down.or(slot.lost);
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

    /// Has the names give their places back that nobody needs. `is_asked` says whether a page listens to one. Those of a source that was
    /// taken away do so at once.
    pub fn let_go(&mut self, now: Instant, is_asked: impl Fn(&str) -> bool) {
        let is_gone = |s: &Slot| self.sources[s.source].gone;
        let old = |s: &Slot| is_gone(s) || now.saturating_duration_since(s.read) >= UNUSED;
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
    pub fn states(&self, seen: u64) -> impl Iterator<Item = (&Arc<str>, &State)> {
        let all = self.sources.iter().filter(|s| !s.gone);
        let new = all.filter(move |s| s.changed > seen);
        new.map(|s| (&s.id, &s.state))
    }
}
