//! A [`Host`] that keeps what it is given, for tests and for trying the sources without the server.
use crate::host::Host;
use crate::reading::{Described, Reading, State};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(Default)]
struct Kept {
    values: BTreeMap<String, Value>,
    /// How many readings each source has published, and in how many calls.
    readings: BTreeMap<String, (usize, usize)>,
    described: BTreeMap<String, Described>,
    states: Vec<(String, State)>,
    log: Vec<String>,
    fresh: usize,
}

#[derive(Default)]
pub struct Recorder {
    kept: Mutex<Kept>,
    settings: BTreeMap<String, Value>,
}

impl Recorder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_setting(mut self, path: &str, value: Value) -> Self {
        self.settings.insert(path.to_string(), value);
        self
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The last reading of every name.
    pub fn values(&self) -> BTreeMap<String, Value> {
        self.kept().values.clone()
    }

    /// Per source: readings published, and calls that published them.
    pub fn counts(&self) -> BTreeMap<String, (usize, usize)> {
        self.kept().readings.clone()
    }

    pub fn described(&self) -> BTreeMap<String, Described> {
        self.kept().described.clone()
    }

    /// Every state that was told, with the source that told it.
    pub fn states(&self) -> Vec<(String, State)> {
        self.kept().states.clone()
    }

    /// How often a source said that what it had published was still so.
    pub fn fresh(&self) -> usize {
        self.kept().fresh
    }

    pub fn log(&self) -> Vec<String> {
        self.kept().log.clone()
    }
}

impl Host for Recorder {
    fn publish(&self, source: &str, readings: Vec<Reading>) {
        let mut kept = self.kept();
        let count = kept.readings.entry(source.to_string()).or_default();
        count.0 += readings.len();
        count.1 += 1;
        for reading in readings {
            kept.values.insert(reading.name, reading.value);
        }
    }

    fn fresh(&self, _source: &str) {
        self.kept().fresh += 1;
    }

    fn describe(&self, _source: &str, values: Vec<Described>) {
        self.kept().described = values.into_iter().map(|v| (v.name.clone(), v)).collect();
    }

    fn state(&self, source: &str, state: State) {
        self.kept().states.push((source.to_string(), state));
    }

    fn setting(&self, path: &str) -> Option<Value> {
        self.settings.get(path).cloned()
    }

    fn log(&self, source: &str, line: &str) {
        self.kept().log.push(format!("{source}: {line}"));
    }
}
