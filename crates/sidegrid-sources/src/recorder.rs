//! A [`Host`] that keeps what it is given, for tests and for trying the sources without the server.
use crate::host::Host;
use crate::reading::{Described, Notice, Reading, State};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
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
    /// The last picture of each name, with its media type, and how many were handed over.
    pictures: BTreeMap<String, (String, Vec<u8>)>,
    picture_count: usize,
    notices: Vec<Notice>,
    notices_gone: Vec<String>,
}

#[derive(Default)]
pub struct Recorder {
    kept: Mutex<Kept>,
    settings: BTreeMap<String, Value>,
    /// Nothing is wanted when it is set.
    unwanted: AtomicBool,
}

impl Recorder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Says whether any page listens to anything: everything is wanted until this says it is not.
    pub fn set_wanted(&self, wanted: bool) {
        self.unwanted.store(!wanted, Ordering::SeqCst);
    }

    /// The last picture of a name: its media type and bytes.
    pub fn picture_of(&self, name: &str) -> Option<(String, Vec<u8>)> {
        self.kept().pictures.get(name).cloned()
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

    /// The notices handed over, and the ids of those that went.
    pub fn notices(&self) -> (Vec<Notice>, Vec<String>) {
        let kept = self.kept();
        (kept.notices.clone(), kept.notices_gone.clone())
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

    fn wanted(&self, _source: &str, _pattern: &str) -> bool {
        !self.unwanted.load(Ordering::SeqCst)
    }

    fn picture(
        &self,
        _source: &str,
        name: &str,
        bytes: Vec<u8>,
        media_type: &str,
    ) -> Option<String> {
        let mut kept = self.kept();
        kept.picture_count += 1;
        kept.pictures
            .insert(name.to_string(), (media_type.to_string(), bytes));
        Some(format!("/pictures/{name}?n={}", kept.picture_count))
    }

    fn notice(&self, _source: &str, notice: Notice) {
        self.kept().notices.push(notice);
    }

    fn notice_gone(&self, _source: &str, id: &str) {
        self.kept().notices_gone.push(id.to_string());
    }
}
