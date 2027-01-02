//! One connection of a plugin while it is read. Once it is over, nothing of it comes through any more: not a value, not a note, not a
//! word of how it is doing. So an old script can't speak for the new one, however long it still runs.
use super::door::Door;
use super::earlier::{done_of, written};
use super::pictures::Links;
use super::waits::Waits;
pub(super) use crate::lock;
use crate::log;
use crate::packages::notes_in;
use crate::store::Store;
use crate::values::Values;
use crate::values::plugins::{Watched, source_id};
use serde_json::Value;
use sidegrid_formats::installed::Brought;
use sidegrid_sources::{Connection, Reading, State};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{Notify, watch};

/// Notes are written at most this often: a script can change them at every call.
const WRITTEN: Duration = Duration::from_secs(60);

/// So long after a command somebody waits to see what it did.
const ACTED: Duration = Duration::from_secs(3);

/// What says that a connection is still the same one. When any of it is another, a new script takes the place of the old one.
#[derive(Clone, PartialEq)]
pub struct Same {
    /// What the package's folder was.
    pub folder: String,
    /// The package and its kind of connection.
    pub belongs: String,
    pub connection: Connection,
}

struct Alive {
    is_on: bool,
    /// The notes that aren't written yet.
    notes: Option<Value>,
    written: Option<Instant>,
    /// What was said last, with the certificate that was shown.
    said: Option<(State, Option<String>)>,
}

/// No `Debug`: there are keys in it.
pub struct One {
    pub same: Same,
    pub package: String,
    /// The id of its source among the values.
    pub source: String,
    pub brought: Arc<Brought>,
    /// What plugin.json says of this kind of connection.
    pub kind: Value,
    pub door: Door,
    pub links: Links,
    /// Who sends the key, and until when nobody does.
    pub waits: Waits,
    alive: Mutex<Alive>,
    pub over: watch::Sender<bool>,
    /// The asks to do again at once.
    again: Mutex<BTreeSet<String>>,
    pub hurry: Notify,
    /// When something was last asked to be done.
    acted: Mutex<Option<Instant>>,
    pub(super) values: Arc<Values>,
    pub(super) store: Arc<Store>,
}

/// Where a connection's notes are, from `state` down.
pub fn notes_of(package: &str, connection: &str) -> String {
    format!("{}/notes-{connection}.json", notes_in(package))
}

impl One {
    pub fn new(
        same: Same,
        brought: Arc<Brought>,
        kind: Value,
        door: Door,
        (values, store): (Arc<Values>, Arc<Store>),
    ) -> Self {
        let package = same.belongs.split('/').next().unwrap_or_default();
        let its = |all: &'static str| {
            let all = brought.plugin[all].as_object().into_iter().flatten();
            all.filter(|(_, own)| own["connection"].is_null() || own["connection"] == kind["id"])
        };
        // One that asks for nothing sends nothing.
        let asks_for =
            |own: &Value, key: &str| own[key].as_object().is_some_and(|all| !all.is_empty());
        let asks = its("asks").filter(|(_, own)| asks_for(own, "get") || asks_for(own, "then"));
        let waits = Waits::new(
            asks.filter(|_| door.sends_key()),
            its("live").filter(|(name, _)| door.sends_key_live(name)),
        );
        Self {
            package: package.to_string(),
            source: source_id(package, &same.connection.id),
            same,
            brought,
            kind,
            door,
            links: Links::default(),
            waits,
            alive: Mutex::new(Alive {
                is_on: true,
                notes: None,
                written: None,
                said: None,
            }),
            over: watch::Sender::new(false),
            again: Mutex::default(),
            hurry: Notify::new(),
            acted: Mutex::default(),
            values,
            store,
        }
    }

    pub fn id(&self) -> &str {
        &self.same.connection.id
    }

    pub fn is_over(&self) -> bool {
        *self.over.borrow()
    }

    /// Waits until it is.
    pub async fn ends(&self) {
        let mut over = self.over.subscribe();
        let _ = over.wait_for(|is_over| *is_over).await;
    }

    pub fn log(&self, line: &str) {
        let title = &self.same.connection.title;
        let line = sidegrid_scripts::clean(line);
        let line: String = line.chars().take(300).collect();
        log::say(&format!("{} ({title}): {line}", self.package));
    }

    pub fn publish(&self, readings: Vec<Reading>, keep: Duration) {
        let alive = lock(&self.alive);
        if alive.is_on {
            self.values.publish_for(&self.source, readings, keep);
        }
    }

    /// These of its values are still so.
    pub fn still(&self, names: &BTreeSet<String>) {
        let alive = lock(&self.alive);
        if alive.is_on {
            self.values.still(&self.source, names);
        }
    }

    /// Nobody knows any more whether these are still so: they are shown as old, and are gone when nothing new comes for so long.
    pub fn lose(&self, names: &BTreeSet<String>, keep: Duration) {
        let alive = lock(&self.alive);
        if alive.is_on {
            self.values.lose(&self.source, names, keep);
        }
    }

    /// Whether a page, a remote, a rule or an island reads any of its values now.
    pub fn is_looked_at(&self) -> bool {
        self.values.is_looked_at(&self.source)
    }

    /// How it is doing, when that is another way than before. `shows`: a certificate that nobody accepted.
    pub fn say(&self, state: State, shows: Option<&str>) {
        let mut alive = lock(&self.alive);
        let said = (state.clone(), shows.map(str::to_string));
        if alive.is_on && alive.said.as_ref() != Some(&said) {
            let id = self.id();
            self.values.saved.shows(id, said.1.clone());
            alive.said = Some(said);
            self.values
                .say_of_plugin(&self.same.belongs, id, &self.source, state);
        }
    }

    /// What the script noted the last time, when it can be read.
    pub fn notes(&self) -> Option<Value> {
        let found = self.store.own_file(&notes_of(&self.package, self.id()));
        serde_json::from_slice(&found.ok()??).ok()
    }

    /// Keeps the notes, on the disk now or in a while.
    pub fn note(&self, notes: &Value) {
        let mut alive = lock(&self.alive);
        if !alive.is_on {
            return;
        }
        alive.notes = Some(notes.clone());
        if alive.written.is_none_or(|at| at.elapsed() >= WRITTEN) {
            alive.written = Some(Instant::now());
            self.write(alive.notes.take());
        }
    }

    fn write(&self, notes: Option<Value>) {
        let Some(notes) = notes else { return };
        let file = notes_of(&self.package, self.id());
        let written = self
            .store
            .write_own_file(&file, notes.to_string().as_bytes());
        if written.is_err() {
            self.log("its notes can't be written");
        }
    }

    /// This ask has brought its older readings, and isn't done again.
    pub fn has_handed_over(&self, ask: &str) {
        let alive = lock(&self.alive);
        let Some(mut all) = self.handed_over().filter(|_| alive.is_on) else {
            return;
        };
        all.insert(ask.to_string());
        let file = done_of(&self.package, self.id());
        if self.store.write_own_file(&file, &written(&all)).is_err() {
            self.log("it can't be written that its older readings are here");
        }
    }

    /// Ends it. When this comes back it says nothing any more, and `keeps` its notes or not. Its thread ends a moment later.
    pub fn end(&self, keeps: bool) {
        let mut alive = lock(&self.alive);
        alive.is_on = false;
        let notes = alive.notes.take().filter(|_| keeps);
        self.write(notes);
        self.over.send_replace(true);
    }

    /// What stands for the `*` of these names of its values in what pages show now.
    pub fn watched(&self, names: &[String]) -> Watched {
        self.values.watched(&self.source, names)
    }

    /// Told when a page shows something else.
    pub fn pages(&self) -> watch::Receiver<()> {
        self.values.connections.asks.subscribe()
    }

    /// Has an ask be done again right away.
    pub fn do_again(&self, ask: &str) {
        lock(&self.again).insert(ask.to_string());
        self.hurry.notify_one();
    }

    /// Something is asked to be done: what comes now is read sooner.
    pub fn acts(&self) {
        *lock(&self.acted) = Some(Instant::now());
        self.hurry.notify_one();
    }

    pub fn has_just_acted(&self) -> bool {
        lock(&self.acted).is_some_and(|at| at.elapsed() < ACTED)
    }

    pub fn take_again(&self) -> BTreeSet<String> {
        std::mem::take(&mut lock(&self.again))
    }
}
