//! A [`Host`] that keeps what it is given, for tests and for trying the sources without the server.
use crate::accounts::NoToken;
use crate::connection::{Connection, Secret};
use crate::host::{Host, PictureFile, Token, Unread};
use crate::reading::{Described, Notice, Reading, State};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::watch;

#[derive(Default)]
struct Kept {
    values: BTreeMap<String, Value>,
    /// How many readings each source has published, and in how many calls.
    readings: BTreeMap<String, (usize, usize)>,
    /// What each source says of its names.
    described: BTreeMap<String, Vec<Described>>,
    states: Vec<(String, State)>,
    log: Vec<String>,
    fresh: usize,
    /// The last picture of each name, with its media type, and how many were handed over.
    pictures: BTreeMap<String, (String, Vec<u8>)>,
    picture_count: usize,
    notices: Vec<Notice>,
    notices_gone: Vec<String>,
    connections: Vec<(String, Connection)>,
    /// How each connection was said to be doing, by its id.
    said: Vec<(String, State)>,
    /// What each source keeps on the disk, and how long that takes to write.
    disk: BTreeMap<String, Value>,
    writing: Duration,
    /// Another program holds what is on the disk.
    unread: bool,
    /// What every connection is signed in with.
    token: Option<Secret>,
}

#[derive(Default)]
pub struct Recorder {
    kept: Mutex<Kept>,
    settings: Mutex<BTreeMap<String, Value>>,
    /// Goes up when a connection or a setting is set, as the server's does when one changes.
    changes: watch::Sender<u64>,
    /// Nothing is wanted when it is set.
    unwanted: AtomicBool,
    /// When there are any, only these names are wanted.
    only: Mutex<Vec<String>>,
    /// Told when something else is wanted.
    looks: watch::Sender<()>,
}

impl Recorder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Says whether any page listens to anything: everything is wanted until this says it is not.
    pub fn set_wanted(&self, wanted: bool) {
        self.unwanted.store(!wanted, Ordering::SeqCst);
        self.looks.send_replace(());
    }

    /// Has pages listen to these names and no others.
    pub fn want_only(&self, names: &[&str]) {
        *self.only.lock().unwrap_or_else(PoisonError::into_inner) =
            names.iter().map(|name| name.to_string()).collect();
        self.set_wanted(!names.is_empty());
    }

    /// The last picture of a name: its media type and bytes.
    pub fn picture_of(&self, name: &str) -> Option<(String, Vec<u8>)> {
        self.kept().pictures.get(name).cloned()
    }

    /// The names of which there is a picture.
    pub fn pictures(&self) -> Vec<String> {
        self.kept().pictures.keys().cloned().collect()
    }

    pub fn with_setting(mut self, path: &str, value: Value) -> Self {
        self.settings
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(path.to_string(), value);
        self
    }

    /// A setting that changes while the sources run.
    pub fn set_setting(&self, path: &str, value: Value) {
        self.settings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(path.to_string(), value);
        self.changes.send_modify(|n| *n += 1);
    }

    /// The connections that the source `for_source` has: all of its, replaced by these.
    pub fn set_connections(&self, for_source: &str, connections: Vec<Connection>) {
        let mut kept = self.kept();
        kept.connections.retain(|(of, _)| of != for_source);
        kept.connections
            .extend(connections.into_iter().map(|c| (for_source.to_string(), c)));
        drop(kept);
        self.changes.send_modify(|n| *n += 1);
    }

    /// Has every connection be signed in, with this token.
    pub fn set_token(&self, token: &str) {
        self.kept().token = Some(Secret::new(token));
        self.changes.send_modify(|n| *n += 1);
    }

    /// Has the disk take this long for each write.
    pub fn set_writing(&self, time: Duration) {
        self.kept().writing = time;
    }

    /// Whether what a source kept can't be read now.
    pub fn set_unread(&self, unread: bool) {
        self.kept().unread = unread;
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
        let kept = self.kept();
        let all = kept.described.values().flatten();
        all.map(|v| (v.name.clone(), v.clone())).collect()
    }

    /// Every state that was told, with the source that told it.
    pub fn states(&self) -> Vec<(String, State)> {
        self.kept().states.clone()
    }

    /// Every state that was told of a connection, with its id.
    pub fn connection_states(&self) -> Vec<(String, State)> {
        self.kept().said.clone()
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

    fn describe(&self, source: &str, values: Vec<Described>) {
        self.kept().described.insert(source.to_string(), values);
    }

    fn state(&self, source: &str, state: State) {
        self.kept().states.push((source.to_string(), state));
    }

    fn setting(&self, path: &str) -> Option<Value> {
        self.settings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(path)
            .cloned()
    }

    fn log(&self, source: &str, line: &str) {
        self.kept().log.push(format!("{source}: {line}"));
    }

    fn wanted(&self, _source: &str, pattern: &str) -> bool {
        let only = self.only.lock().unwrap_or_else(PoisonError::into_inner);
        !self.unwanted.load(Ordering::SeqCst)
            && (only.is_empty() || only.iter().any(|name| fits(name, pattern)))
    }

    fn looks(&self) -> watch::Receiver<()> {
        self.looks.subscribe()
    }

    fn named(&self, _source: &str, under: &str) -> Vec<String> {
        let only = self.only.lock().unwrap_or_else(PoisonError::into_inner);
        let is_below = |name: &&String| {
            let rest = name.strip_prefix(under);
            rest.is_some_and(|rest| rest.starts_with('.'))
        };
        only.iter().filter(is_below).cloned().collect()
    }

    /// Only what a test names: that all is wanted names nothing.
    fn seen(&self, _source: &str, name: &str) -> bool {
        let only = self.only.lock().unwrap_or_else(PoisonError::into_inner);
        !self.unwanted.load(Ordering::SeqCst) && only.iter().any(|own| own == name)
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

    fn leave_pictures(&self, _source: &str, under: &str, kept: &HashSet<String>) {
        let is_below = |name: &str| {
            let rest = name.strip_prefix(under);
            rest.is_some_and(|rest| rest.starts_with('.'))
        };
        let mut all = self.kept();
        all.pictures
            .retain(|name, _| !is_below(name) || kept.contains(name));
    }

    fn picture_file(&self, _source: &str, name: &str, _file: PictureFile) -> Option<String> {
        Some(format!("/pictures/{name}"))
    }

    fn notice(&self, _source: &str, notice: Notice) {
        self.kept().notices.push(notice);
    }

    fn notice_gone(&self, _source: &str, id: &str) {
        self.kept().notices_gone.push(id.to_string());
    }

    fn connections(&self, source: &str) -> Vec<Connection> {
        self.kept()
            .connections
            .iter()
            .filter(|(of, _)| of == source)
            .map(|(_, c)| c.clone())
            .collect()
    }

    fn connection(&self, _source: &str, id: &str, state: State) {
        self.kept().said.push((id.to_string(), state));
    }

    fn token<'a>(&'a self, _: &'a str, _: &'a str, _: Option<&'a Secret>) -> Token<'a> {
        let token = self.kept().token.clone();
        Box::pin(async { token.ok_or(NoToken::SignedOut) })
    }

    fn kept(&self, source: &str) -> Result<Option<Value>, Unread> {
        let kept = self.kept();
        match kept.unread {
            true => Err(Unread),
            false => Ok(kept.disk.get(source).cloned()),
        }
    }

    fn keep(&self, source: &str, what: &Value) -> bool {
        let writing = self.kept().writing;
        std::thread::sleep(writing);
        self.kept().disk.insert(source.to_string(), what.clone());
        true
    }

    fn changed(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }
}

/// Whether a page that listens to `name` wants something of `pattern`. Either can end with a star.
fn fits(name: &str, pattern: &str) -> bool {
    let is_below = |all: &str, one: &str| {
        let front = all.strip_suffix('*').filter(|front| !front.is_empty());
        front.is_some_and(|front| one.starts_with(front))
    };
    name == pattern || is_below(name, pattern) || is_below(pattern, name)
}
