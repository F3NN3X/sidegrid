//! The first seconds: a value that hasn't come yet is no reason for a rule or an alert. Nothing is decided until each one that something
//! decides by is there, or its source has had the time to say it.
use crate::values::Values;
use crate::values::known::Known;
use serde_json::Value;
use sidegrid_sources::State;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// It is not waited for longer than this.
const MOST: Duration = Duration::from_secs(5);
/// A source can say that it reads before it has read anything. A value that isn't there this long after that has none now.
const QUIET: Duration = Duration::from_secs(2);

pub struct Start {
    until: Instant,
    /// Since when each source reads.
    reads: HashMap<Arc<str>, Instant>,
    /// Those that said that they are off or can't.
    cannot: HashSet<Arc<str>>,
}

impl Start {
    pub fn new(at: Instant) -> Self {
        Self {
            until: at + MOST,
            reads: HashMap::new(),
            cannot: HashSet::new(),
        }
    }

    /// Whether one of these can still come: until when that is waited for. None: it is time to decide.
    pub fn waits(
        &mut self,
        names: &BTreeSet<String>,
        known: &Known,
        values: &Values,
        at: Instant,
    ) -> Option<Instant> {
        for (id, state) in values.states() {
            match state {
                State::Waiting => {}
                State::Ok { .. } => _ = self.reads.entry(id).or_insert(at),
                State::Stopped { .. } => _ = self.cannot.insert(id),
            }
        }
        let silent = names
            .iter()
            .filter(|name| known.get(name).is_none_or(Value::is_null));
        let sources = silent.filter_map(|name| values.reader_of(name));
        let sources = sources.filter(|id| !self.cannot.contains(id.as_str()));
        let until = sources.map(|id| {
            let reads = self.reads.get(id.as_str()).map(|since| *since + QUIET);
            reads.map_or(self.until, |until| until.min(self.until))
        });
        until.filter(|until| *until > at).min()
    }
}
