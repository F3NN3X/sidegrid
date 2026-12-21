//! What is known now: the values the sources publish, held once, with what each one is. The sources are given [`Values`] as their
//! host, and the live connections take what is new from it.
mod about;
mod held;
pub mod message;
pub mod pattern;
mod pictures;
mod rows;
pub mod run;
#[cfg(test)]
mod tests;

use crate::clock;
use crate::history::History;
use crate::live::Connections;
use crate::log;
use crate::store::Store;
use about::About;
use held::{Held, Told};
use message::Listener;
use pattern::Pattern;
use pictures::{Picture, Pictures};
use serde_json::{Value, json};
use sidegrid_formats::embedded_sources;
use sidegrid_sources::{Described, Host, Reading, Source, State};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::watch;

/// What the server itself says, as a source of its own.
const APP: &str = "app";
const FILLS: &[&str] = &["services"];
/// A line that a source writes in the log is never longer.
const LONGEST_LINE: usize = 300;
/// What a source stops with when what it reads isn't on this PC, or doesn't run.
const NOT_THERE: [&str; 2] = ["not-found", "not-running"];

const FULL: &str = "There are more values than Sidegrid can hold, so the newest are left out.";

pub struct Values {
    held: Mutex<Held>,
    about: Arc<About>,
    /// Every source that runs, with the source.json files it fills.
    readers: Vec<(&'static str, &'static [&'static str])>,
    described: Mutex<HashMap<String, Arc<Vec<Described>>>>,
    pictures: Pictures,
    settings: Mutex<Arc<Value>>,
    /// The file they were read from: when it was written, and how large it is.
    settings_file: Mutex<Option<(SystemTime, u64)>>,
    store: Arc<Store>,
    history: Arc<History>,
    pub connections: Connections,
    /// Told when a value or a state is another one, and apart from that when a meter is.
    pub slow: watch::Sender<()>,
    pub fast: watch::Sender<()>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Values {
    pub fn new(store: Arc<Store>, history: Arc<History>, sources: &[Arc<dyn Source>]) -> Arc<Self> {
        let about = Arc::new(About::default());
        let mut readers: Vec<_> = sources.iter().map(|s| (s.id(), s.declares())).collect();
        readers.push((APP, FILLS));
        let ids: Vec<_> = readers.iter().map(|(id, _)| *id).collect();
        let values = Arc::new(Self {
            held: Mutex::new(Held::new(Arc::clone(&about), &ids, Instant::now())),
            about,
            readers,
            described: Mutex::default(),
            pictures: Pictures::default(),
            settings: Mutex::default(),
            settings_file: Mutex::default(),
            store,
            history,
            connections: Connections::default(),
            slow: watch::Sender::new(()),
            fast: watch::Sender::new(()),
        });
        values.read_settings();
        values.state(APP, State::Ok { note: None });
        values
    }

    /// Changes what is held, and passes on what came of it.
    fn change(&self, change: impl FnOnce(&mut Held, Instant) -> Told) {
        let mut held = lock(&self.held);
        let was_full = held.is_full;
        let told = change(&mut held, Instant::now());
        let is_full = held.is_full;
        // Still in the lock, so the history gets everything in the order of time.
        if !told.keep.is_empty() {
            self.history.record(clock::millis(), &told.keep);
        }
        drop(held);
        if is_full && !was_full {
            log::say(FULL);
            self.store.note("values", Some(FULL));
        }
        if told.slow {
            self.slow.send_replace(());
        }
        if told.fast {
            self.fast.send_replace(());
        }
    }

    /// Empties what is too old. To be called often: that is how fast an old value goes.
    pub fn age(&self) {
        self.change(Held::age);
    }

    /// Has the names go that are empty and that no page asks for. To be called now and then.
    pub fn let_go(&self) {
        let pages = self.connections.asked();
        let mut held = lock(&self.held);
        held.let_go(Instant::now(), |name| pages.iter().any(|p| p.fits(name)));
        if !held.is_full {
            self.store.note("values", None);
        }
    }

    /// Reads the settings again when their file is another one. It can wait for the disk.
    pub fn read_settings(&self) {
        let file = std::fs::metadata(self.store.root().join("state/settings.json"));
        let file = file.and_then(|f| Ok((f.modified()?, f.len()))).ok();
        let mut read = lock(&self.settings_file);
        if file.is_some() && *read == file {
            return;
        }
        let (settings, in_use) = self.store.settings(Duration::ZERO);
        *read = file.filter(|_| !in_use);
        let settings = serde_json::to_value(settings).unwrap_or_default();
        *lock(&self.settings) = Arc::new(settings);
    }

    /// Looks at everything there is now, with the time it is.
    pub fn look<T>(&self, look: impl FnOnce(&Held, u64, Instant) -> T) -> T {
        let held = lock(&self.held);
        look(&held, clock::millis(), Instant::now())
    }

    /// All of now for these names, as `WireLiveValues`.
    pub fn now(&self, names: Vec<Pattern>) -> Vec<u8> {
        let mut news = self.look(|held, at, now| {
            let mut listener = Listener::default();
            listener.ask(held, Arc::new(names.into()));
            listener.all(held, at, now)
        });
        serde_json::to_vec(&news.values()).unwrap_or_default()
    }

    /// What every value is, as `WireValueList`.
    pub fn list(&self) -> Value {
        about::list(&self.readers, &lock(&self.described))
    }

    pub fn has_history(&self, name: &str) -> bool {
        self.about.has_history(name)
    }

    /// How long a reading of this name lasts.
    pub fn keep(&self, name: &str) -> Option<Duration> {
        self.about.traits(name).keep
    }

    pub fn find_picture(&self, version: &str) -> Option<Arc<Picture>> {
        self.pictures.find(version)
    }

    /// The sources as values of their own, so a widget can show which ones answer.
    fn services(&self, held: &Held) -> Vec<Reading> {
        let sources = held.states(0).filter(|(id, _)| *id != APP);
        let rows = sources.map(|(id, state)| service(id, self.title(id), state));
        let rows: Vec<Value> = rows.collect();
        let answer = rows.iter().filter(|r| r["state"] == "ok").count();
        vec![
            Reading::new("services", rows),
            Reading::new("services.ok", answer),
        ]
    }

    /// What people know a source by: a reader of several source.json files goes by the last.
    fn title<'a>(&'a self, reader: &'a str) -> &'a str {
        let fills = self.readers.iter().find(|(id, _)| *id == reader);
        let file = fills.and_then(|(_, fills)| fills.last()).unwrap_or(&reader);
        let mut all = embedded_sources().iter();
        let found = all.find(|(id, _)| id == file);
        found
            .and_then(|(_, source)| source["title"].as_str())
            .unwrap_or(reader)
    }
}

fn service(id: &str, name: &str, state: &State) -> Value {
    let (word, note) = match state {
        State::Waiting => ("info", None),
        State::Ok { note } => ("ok", note.as_deref()),
        State::Stopped { code, say } if NOT_THERE.contains(&code.as_str()) => {
            ("off", Some(say.as_str()))
        }
        State::Stopped { say, .. } => ("danger", Some(say.as_str())),
    };
    json!({ "id": id, "name": name, "state": word, "note": note })
}

impl Host for Values {
    fn publish(&self, source: &str, readings: Vec<Reading>) {
        self.change(|held, now| held.publish(source, readings, now));
    }

    fn fresh(&self, source: &str) {
        self.change(|held, now| held.fresh(source, now));
    }

    fn describe(&self, source: &str, values: Vec<Described>) {
        lock(&self.described).insert(source.to_string(), Arc::new(values));
    }

    fn state(&self, source: &str, state: State) {
        // In one go, so what the services say is never older than what was said before it.
        self.change(|held, now| {
            if !held.state(source, state, now) {
                return Told::default();
            }
            let services = self.services(held);
            let told = held.publish(APP, services, now);
            Told { slow: true, ..told }
        });
    }

    fn setting(&self, path: &str) -> Option<Value> {
        let settings = Arc::clone(&lock(&self.settings));
        let mut parts = path.split('.');
        let found = parts.try_fold(&*settings, |at, part| at.get(part));
        found.filter(|v| !v.is_null()).cloned()
    }

    fn log(&self, source: &str, line: &str) {
        let line = line.chars().take(LONGEST_LINE);
        let line = line.map(|c| if c.is_control() { ' ' } else { c });
        log::say(&format!("{source}: {}", line.collect::<String>()));
    }

    fn wanted(&self, _source: &str, pattern: &str) -> bool {
        Pattern::read(pattern).is_some_and(|pattern| self.connections.want(&pattern))
    }

    fn picture(
        &self,
        _source: &str,
        name: &str,
        bytes: Vec<u8>,
        media_type: &str,
    ) -> Option<String> {
        let version = self.pictures.keep(name, bytes, media_type);
        Some(format!("/api/picture/{version}"))
    }
}
