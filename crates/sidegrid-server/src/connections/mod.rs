//! What Sidegrid is connected to: `state/connections.json`, with the secrets apart from it and sealed. The sources get theirs from here,
//! opened, and hear at once when one is another.
//!
//! A change writes the secrets first and the connection after it. A stop in between leaves a key that is held to another address than
//! the connection has, or none: it doesn't open, and is asked for again. So neither file can send a key where it wasn't meant to go.
mod account;
mod change;
mod decks;
pub mod device;
mod flow;
pub mod kinds;
mod one;
mod rust_panel;
mod sealed;
mod sign_in;
#[cfg(test)]
mod tests;
mod tokens;
mod typed;

pub use change::Taken;
pub use decks::Change;
pub use sign_in::{BACK, DONE};
pub use tokens::{LAST_TOKEN, Leaving};
pub use typed::{Typed, origin};

use crate::log;
use crate::store::{Doc, Kind, Refused, SECRETS, Store, disk};
use flow::Flow;
use kinds::{Kinds, Plugins};
use one::One;
use sealed::Sealed;
use serde_json::{Value, json};
use sidegrid_sources::rust_panel::ID as PANEL;
use sidegrid_sources::{Connection, Secret, State};
use std::collections::HashMap;
use std::path::Path;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;
use tokens::Signed;
use tokio::sync::watch;

const FILE: &str = "state/connections.json";
const FILES: [&str; 2] = [FILE, SECRETS];
/// Said wherever they are asked for or changed. What is wrong with the file is not: that is a parser's.
const UNREADABLE: &str =
    "Can't read connections. Check the file or restore a backup. File unchanged.";
/// What a source stops with when it broke. What it said of its connections before that counts no more.
const BROKE: [&str; 2] = ["crashed", "ended"];

/// Why nothing was saved or tried.
#[derive(Debug)]
pub enum Not {
    Missing,
    /// There is one of it already, and never more.
    One,
    /// There are as many as there can be.
    Most,
    /// What was typed can't be used: why, and none of what it was.
    Typed(String),
    /// A service that was to be signed in to doesn't answer as it should: why.
    Service(String),
    Files(Refused),
}

impl From<Refused> for Not {
    fn from(why: Refused) -> Self {
        Self::Files(why)
    }
}

/// When each file was written, and how large it is.
type Stamp = [Option<(SystemTime, u64)>; 2];

pub struct Saved {
    store: Arc<Store>,
    /// Held by whoever reads or changes the files, with which ones were read last. None: they have to be read again.
    files: Mutex<Option<Stamp>>,
    /// Never held while something waits: the sources ask for it.
    known: Mutex<Arc<Vec<One>>>,
    /// What the sources said of their connections, by the source and the id.
    said: Mutex<HashMap<(String, String), State>>,
    /// How often each one was saved since the start, by its id.
    saves: Mutex<HashMap<String, u64>>,
    /// What the plugins that are installed can be connected to.
    kinds: Mutex<Kinds>,
    /// The certificate that a server shows and that nobody accepted, by the connection's id.
    shows: Mutex<HashMap<String, String>>,
    /// The tokens of those that were signed in to.
    signed: Signed,
    /// The sign-in that somebody is at.
    flow: Mutex<Flow>,
    /// Why the connections' file, which is there, can't be used. What was read before goes on.
    unreadable: Mutex<Option<String>>,
    /// The Rust Panels that were let in for a choice that isn't saved yet. Held by whoever changes what is kept of any.
    panels: Mutex<rust_panel::Fresh>,
    /// Goes up when a connection is another one, and when the settings are.
    pub changes: watch::Sender<u64>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Why the connections' file can't be used, for a person.
fn plainly(why: Refused) -> Refused {
    match why {
        Refused::OfLater(why, _) => Refused::Unusable(why),
        Refused::Broken(..) | Refused::Unusable(_) => Refused::Unusable(UNREADABLE.into()),
        other => other,
    }
}

fn doc() -> Doc {
    Doc::new(Kind::Connections, None).expect("there is one")
}

/// Whether anything is connected to this package, by the file as it is now. For who holds the files already.
pub fn is_connected(root: &Path, package: &str) -> Result<bool, Refused> {
    let found = disk::read(root, &root.join(FILE)).map_err(|e| disk::refused(&e))?;
    let Some(found) = found else {
        return Ok(false);
    };
    let found = found.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&found);
    let doc: Value =
        serde_json::from_slice(found).map_err(|_| Refused::Unusable(UNREADABLE.into()))?;
    let all = doc["connections"].as_array().into_iter().flatten();
    let mut all = all.filter_map(|c| c["for"].as_str()?.split_once('/'));
    Ok(all.any(|(own, _)| own == package))
}

impl Saved {
    /// Reads the files. It can wait for the disk.
    pub fn new(store: Arc<Store>) -> Self {
        let saved = Self {
            store,
            files: Mutex::default(),
            known: Mutex::default(),
            said: Mutex::default(),
            saves: Mutex::default(),
            kinds: Mutex::default(),
            shows: Mutex::default(),
            signed: Signed::default(),
            flow: Mutex::default(),
            unreadable: Mutex::default(),
            panels: Mutex::default(),
            changes: watch::Sender::default(),
        };
        saved.look();
        saved
    }

    /// What can be connected now.
    pub fn kinds(&self) -> Kinds {
        lock(&self.kinds).clone()
    }

    /// From here on these are the plugins that can be connected. What belongs to one is looked at again. False when that can't be done
    /// now: nobody is given a connection of a plugin that is another one until it could be. It was opened for what the last one said, and
    /// this one can lead somewhere else.
    pub fn brings(&self, plugins: Plugins) -> bool {
        let mut read = lock(&self.files);
        let new = Kinds(Arc::new(plugins));
        let old = std::mem::replace(&mut *lock(&self.kinds), new.clone());
        if self.read(&mut read).is_ok() {
            return true;
        }
        if old.0 != new.0 {
            log::say("the connections can't be read again for the plugins yet");
        }
        let is_same = |c: &One| {
            let package = c.belongs.split_once('/').map(|(package, _)| package);
            package.is_none_or(|package| old.0.get(package) == new.0.get(package))
        };
        let known = Arc::clone(&lock(&self.known));
        let all = known.iter().cloned();
        self.put(
            all.map(|c| if is_same(&c) { c } else { c.closed() })
                .collect(),
        );
        false
    }

    /// The certificate the server of a connection shows, when it isn't asked because of that. None: that is over.
    pub fn shows(&self, id: &str, fingerprint: Option<String>) {
        let known = lock(&self.known);
        let mut shows = lock(&self.shows);
        match fingerprint.filter(|_| known.iter().any(|c| c.id == id)) {
            Some(fingerprint) => _ = shows.insert(id.to_string(), fingerprint),
            None => _ = shows.remove(id),
        }
    }

    /// Those that belong to a plugin and can be used now, each with its kind.
    pub fn of_plugins(&self) -> Vec<(String, Connection)> {
        let known = Arc::clone(&lock(&self.known));
        let own = known.iter().filter(|c| c.belongs.contains('/'));
        own.filter_map(|c| Some((c.belongs.clone(), c.ready.clone()?)))
            .collect()
    }

    pub fn changed(&self) {
        self.changes.send_modify(|n| *n += 1);
    }

    /// Those a source can use now.
    pub fn of(&self, source: &str) -> Vec<Connection> {
        let known = Arc::clone(&lock(&self.known));
        let own = known.iter().filter(|c| c.belongs == source);
        own.filter_map(|c| c.ready.clone()).collect()
    }

    /// What a connection belongs to.
    pub fn source_of(&self, id: &str) -> Option<String> {
        let known = Arc::clone(&lock(&self.known));
        known.iter().find(|c| c.id == id).map(|c| c.belongs.clone())
    }

    /// A secret of a connection as it is kept, also of one that is off. None: there is none, or it can't be opened.
    pub fn kept(&self, id: &str, name: &str) -> Option<Secret> {
        let known = Arc::clone(&lock(&self.known));
        let own = known.iter().find(|c| c.id == id)?.own.as_ref()?;
        own.secrets.get(name).cloned()
    }

    /// The same, when it leads to this address: a secret goes nowhere else. Some with none in it: it does, and has no such secret.
    pub fn kept_at(&self, id: &str, name: &str, address: &str) -> Option<Option<Secret>> {
        let known = Arc::clone(&lock(&self.known));
        let own = known.iter().find(|c| c.id == id)?;
        let at = |address: &str| typed::origin(address.trim());
        let is_there = at(own.address.as_deref()?)? == at(address)?;
        is_there.then(|| own.own.as_ref()?.secrets.get(name).cloned())
    }

    /// Whether there is one of this source, also one that is off.
    pub fn has(&self, source: &str) -> bool {
        lock(&self.known).iter().any(|c| c.belongs == source)
    }

    /// What was typed in this field of every connection of a source.
    pub fn typed_in(&self, source: &str, field: &str) -> Vec<String> {
        let known = Arc::clone(&lock(&self.known));
        let own = known.iter().filter(|c| c.belongs == source);
        own.map(|c| c.field(field)).collect()
    }

    /// How a source says one of its connections is doing. One that is gone or can't be used is not spoken of any more.
    pub fn say(&self, source: &str, id: &str, state: State) {
        let known = lock(&self.known);
        if known.iter().any(|c| c.id == id && c.ready.is_some()) {
            lock(&self.said).insert((source.to_string(), id.to_string()), state);
        }
    }

    /// How a source is doing itself.
    pub fn say_source(&self, source: &str, state: &State) {
        let is_over = match state {
            State::Waiting => true,
            State::Ok { .. } => false,
            State::Stopped { code, .. } => BROKE.contains(&code.as_str()),
        };
        if is_over {
            lock(&self.said).retain(|(of, _), _| of != source);
        }
    }

    /// All of them for the studio, as `WireConnections` has them. `source` is how a source is doing, for what it said nothing of.
    pub fn told(&self, source: impl Fn(&str) -> Option<State>) -> Value {
        let known = Arc::clone(&lock(&self.known));
        let said = lock(&self.said).clone();
        let shows = lock(&self.shows).clone();
        let stopped = |of: &str| source(of).filter(|s| matches!(s, State::Stopped { .. }));
        let one = |c: &One| {
            let own = said.get(&(c.belongs.clone(), c.id.clone())).cloned();
            let doing = lock(&self.flow).of(&c.id);
            c.told(own.or_else(|| stopped(&c.belongs)), doing, shows.get(&c.id))
        };
        // Rust Panel is no connection of the lists: where it is belongs to the choice of the sensors.
        let listed = known.iter().filter(|c| c.belongs != PANEL);
        let mut told = json!({ "connections": listed.map(one).collect::<Vec<_>>() });
        if let Some(why) = lock(&self.unreadable).as_deref() {
            told["note"] = why.into();
        }
        told
    }

    fn stamp(&self) -> Stamp {
        FILES.map(|file| {
            let file = std::fs::metadata(self.store.root().join(file)).ok()?;
            Some((file.modified().ok()?, file.len()))
        })
    }

    /// Reads the files again when they are others: by hand, or out of a backup. While they can't be read, all stays as it was.
    pub fn look(&self) {
        let mut read = lock(&self.files);
        self.write_late(&mut read);
        if read.is_none_or(|read| read != self.stamp()) {
            let _ = self.read(&mut read);
        }
    }

    /// For who holds `files`.
    fn read(&self, read: &mut Option<Stamp>) -> Result<(), Refused> {
        *read = None;
        // Before they are read: what is written in between is seen the next time.
        let stamp = self.stamp();
        let all = self.stored()?;
        // A key whose connection isn't in the file stays, sealed for its address: the file can be missing for a moment, put aside, or an
        // older one from a backup. Only removing a connection takes its key.
        let sealed = Sealed::read(&self.store)?;
        self.signed.read(&all, &sealed);
        let kinds = self.kinds();
        let is_in = |c: &Value| self.signed.is_in(c["id"].as_str().unwrap_or_default());
        let open = |c: &Value| One::open(c, &sealed, is_in(c), &kinds);
        let mut all: Vec<_> = all.iter().map(open).collect();
        let saves = lock(&self.saves).clone();
        for one in &mut all {
            if let Some(ready) = &mut one.ready {
                ready.saves = saves.get(&one.id).copied().unwrap_or_default();
            }
        }
        self.put(all);
        *read = Some(stamp);
        Ok(())
    }

    /// As the store tells them: what may be a secret is not in it.
    fn stored(&self) -> Result<Vec<Value>, Refused> {
        let found = self.store.read(&doc()).and_then(|found| {
            let doc = serde_json::from_slice::<Value>(&found.json);
            doc.map_err(|_| Refused::Unusable(UNREADABLE.into()))
        });
        let found = found.map_err(plainly);
        match &found {
            Ok(_) => self.note(None),
            Err(Refused::Unusable(why)) => self.note(Some(why)),
            Err(Refused::Link) => self.note(Some(UNREADABLE)),
            // It can be read again in a moment.
            Err(_) => {}
        }
        let all = found?["connections"].as_array().cloned();
        Ok(all.unwrap_or_default())
    }

    fn note(&self, say: Option<&str>) {
        *lock(&self.unreadable) = say.map(str::to_string);
        self.store.note("connections", say);
    }

    /// From here on these are the connections.
    fn put(&self, all: Vec<One>) {
        let mut known = lock(&self.known);
        if **known == all {
            return;
        }
        let is_same = |id: &str| {
            let (mut old, mut new) = (known.iter(), all.iter());
            old.find(|c| c.id == id) == new.find(|c| c.id == id)
        };
        lock(&self.said).retain(|(_, id), _| is_same(id));
        lock(&self.shows).retain(|id, _| is_same(id));
        *known = Arc::new(all);
        drop(known);
        self.changed();
    }
}
