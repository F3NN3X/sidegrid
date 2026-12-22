//! The displays and the remotes: which there are, how a new one is let in, who shows which key, and how one is sent away.
pub mod keys;
mod left;
pub mod may;
pub mod pairing;
mod remotes;

use crate::store::{Doc, Kind, Refused, Store};
use crate::values::Values;
use keys::Wrong;
use left::{Left, Ports};
use pairing::{Fetched, Given, Pairing};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Remote {
    pub id: String,
    pub title: String,
    pub key: String,
    pub since: String,
}

/// Who asks for something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Caller {
    /// The app or the studio on this PC, with the token.
    App,
    /// A display, with the hash of the key it showed.
    Display {
        id: String,
        key: String,
    },
    Remote(String),
}

/// Why nobody was let in.
#[derive(Debug)]
pub enum NotIn {
    Pairing(pairing::Refused),
    /// There is no such display.
    Missing,
    /// There are as many remotes as there can be.
    Most,
    Files(Refused),
}

impl From<Refused> for NotIn {
    fn from(why: Refused) -> Self {
        Self::Files(why)
    }
}

#[derive(Default)]
struct Known {
    /// As `displays.json` has them.
    displays: Arc<Vec<Value>>,
    remotes: Vec<Remote>,
    /// The keys, as they are kept, of whoever was sent away while a file could not be written. They are good for nothing, whatever
    /// the file says once it can be read.
    gone: HashSet<String>,
    /// The port where the server is, all that are its own by now, and the one where each key was shown last, as it is kept.
    port: u16,
    ours: HashSet<u16>,
    ports: HashMap<String, u16>,
    /// Where the server was when it ran last. Whoever hasn't come since is taken to be there.
    first: u16,
    /// Whose keys are gone because the server left their port (`left.rs`).
    left: Vec<Left>,
    kept_ports: Option<Ports>,
    /// The displays' file was read since the start.
    is_read: bool,
}

/// Why nobody was sent away, or not for good.
#[derive(Debug)]
pub enum NotAway {
    /// There is no such display or remote.
    Missing,
    /// It is gone, but its file still has the key.
    NotWritten(Refused),
}

pub struct Displays {
    store: Arc<Store>,
    values: Arc<Values>,
    known: Mutex<Known>,
    /// Held by whoever reads or changes the files, so nothing older takes the place of something newer.
    files: Mutex<()>,
    pairing: Mutex<Pairing>,
    wrong: Mutex<Wrong>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn doc() -> Doc {
    Doc::new(Kind::Displays, None).expect("there is one")
}

/// A name for a new one, made from its title: small letters, digits and dashes, and not one that is there.
pub fn new_id(title: &str, front: &str, taken: impl Fn(&str) -> bool) -> String {
    let plain = title.to_lowercase();
    let words = plain.split(|c: char| !c.is_ascii_alphanumeric());
    let words: Vec<_> = words.filter(|w| !w.is_empty()).collect();
    let name: String = words.join("-").chars().take(40).collect();
    let name = name.trim_end_matches('-');
    let name = if name.is_empty() || sidegrid_formats::names::device(name) {
        front
    } else {
        name
    };
    let numbered = (2..).map(|n| format!("{name}-{n}"));
    let mut names = [name.to_string()].into_iter().chain(numbered);
    names.find(|n| !taken(n)).unwrap_or_default()
}

fn id_of(display: &Value) -> &str {
    display["id"].as_str().unwrap_or_default()
}

fn list(doc: &Value) -> Vec<Value> {
    let found = doc.get("displays").and_then(Value::as_array);
    found.cloned().unwrap_or_default()
}

impl Displays {
    pub fn new(store: Arc<Store>, values: Arc<Values>, port: u16) -> Self {
        let last = left::last(&store);
        let first = last.as_ref().map_or(port, |last| last.port);
        let left = last.map(|last| last.left).unwrap_or_default();
        let displays = Self {
            store,
            values,
            known: Mutex::new(Known {
                gone: left.iter().map(|left| left.key.clone()).collect(),
                port,
                ours: HashSet::from([port]),
                first,
                left,
                ..Known::default()
            }),
            files: Mutex::default(),
            pairing: Mutex::default(),
            wrong: Mutex::default(),
        };
        displays.read_remotes();
        displays.read();
        displays
    }

    /// Reads the displays again. While their file can't be read they stay as they were. Whether they are others now.
    pub fn read(&self) -> bool {
        let _files = lock(&self.files);
        let Ok(found) = self.store.read(&doc()) else {
            return false;
        };
        let found = serde_json::from_slice(&found.json).unwrap_or_default();
        let mut displays = list(&found);
        self.leave_lost(&displays);
        if self.without_gone(&mut displays) {
            let written = self.store.amend(&doc(), &|doc| {
                if let Some(all) = doc.get_mut("displays").and_then(Value::as_array_mut) {
                    self.without_gone(all);
                }
            });
            // Said when it was sent away. It is tried again at the next look.
            let _ = written;
        }
        let differs = *lock(&self.known).displays != displays;
        if differs {
            self.put(displays);
        }
        lock(&self.known).is_read = true;
        self.keep_ports();
        differs
    }

    /// Takes the keys away that are gone. Whether there were any.
    fn without_gone(&self, displays: &mut [Value]) -> bool {
        let known = lock(&self.known);
        let is_gone = |d: &&mut Value| d["key"].as_str().is_some_and(|k| known.gone.contains(k));
        let mut differs = false;
        for display in displays.iter_mut().filter(is_gone) {
            differs |= display
                .as_object_mut()
                .is_some_and(|d| d.remove("key").is_some());
        }
        differs
    }

    /// From here on these are the displays, and every connection of one that isn't among them any more ends.
    fn put(&self, displays: Vec<Value>) {
        lock(&self.known).displays = Arc::new(displays);
        let connections = &self.values.connections;
        connections.keep(|id, key| self.has(id, key));
    }

    fn has(&self, id: &str, key: &str) -> bool {
        let known = lock(&self.known);
        let mut all = known.displays.iter();
        all.any(|d| id_of(d) == id && d["key"].as_str().is_some_and(|k| keys::same(k, key)))
    }

    pub fn all(&self) -> Arc<Vec<Value>> {
        Arc::clone(&lock(&self.known).displays)
    }

    pub fn remotes(&self) -> Vec<Remote> {
        lock(&self.known).remotes.clone()
    }

    /// Whether somebody who was let in still is.
    pub fn still(&self, caller: &Caller) -> bool {
        match caller {
            Caller::App => true,
            Caller::Display { id, key } => self.has(id, key),
            Caller::Remote(id) => lock(&self.known).remotes.iter().any(|r| r.id == *id),
        }
    }

    /// Whose key this is. Every key there is, is looked at, so the time doesn't tell which one it is.
    pub fn who(&self, key: &str) -> Option<Caller> {
        let hash = keys::hash(key);
        let known = lock(&self.known);
        let mut found = None;
        for display in known.displays.iter() {
            if display["key"]
                .as_str()
                .is_some_and(|k| keys::same(k, &hash))
            {
                found = Some(Caller::Display {
                    id: id_of(display).to_string(),
                    key: hash.clone(),
                });
            }
        }
        for remote in &known.remotes {
            if keys::same(&remote.key, &hash) {
                found = Some(Caller::Remote(remote.id.clone()));
            }
        }
        found
    }

    /// Whoever was let in came by this port.
    pub fn came_by(&self, caller: &Caller, port: u16) {
        if let Caller::Display { key, .. } = caller {
            let mut known = lock(&self.known);
            if known.ports.get(key) != Some(&port) {
                known.ports.insert(key.clone(), port);
            }
        }
    }

    /// A key that is nobody's came from here. Whether those are too many by now.
    pub fn wrong(&self, from: IpAddr) -> bool {
        lock(&self.wrong).add(Instant::now(), keys::one(from))
    }

    pub fn wait(&self, from: IpAddr) -> Result<(String, String), pairing::Refused> {
        lock(&self.pairing).ask(Instant::now(), keys::one(from))
    }

    pub fn fetch(&self, secret: &str) -> Fetched {
        lock(&self.pairing).fetch(Instant::now(), secret)
    }

    /// Takes a code, has `let_in` make room for the key with this hash, and gives the key to whoever waits.
    fn pair(
        &self,
        code: &str,
        kind: &'static str,
        let_in: impl FnOnce(&str) -> Result<String, NotIn>,
    ) -> Result<String, NotIn> {
        let taken = lock(&self.pairing).take(Instant::now(), code);
        let code = taken.map_err(NotIn::Pairing)?;
        let key = keys::new().ok_or(NotIn::Pairing(pairing::Refused::Failed));
        let done = key.and_then(|key| Ok((let_in(&keys::hash(&key))?, key)));
        let mut pairing = lock(&self.pairing);
        match done {
            Ok((id, key)) => {
                let id_given = id.clone();
                let given = Given {
                    kind,
                    id: id_given,
                    key,
                };
                pairing.give(Instant::now(), &code, given);
                Ok(id)
            }
            Err(why) => {
                pairing.leave(&code);
                Err(why)
            }
        }
    }

    /// Lets in the display that shows this code: as one there is, or as a new one with this title and screen.
    pub fn pair_display(
        &self,
        code: &str,
        display: Option<&str>,
        title: &str,
        screen: Option<&str>,
    ) -> Result<String, NotIn> {
        self.pair(code, "display", |hash| {
            let _files = lock(&self.files);
            let all = list(&self.stored()?);
            let id = match display {
                Some(id) if all.iter().any(|d| id_of(d) == id) => id.to_string(),
                Some(_) => return Err(NotIn::Missing),
                None => new_id(title, "display", |id| all.iter().any(|d| id_of(d) == id)),
            };
            self.change(&|all| {
                if let Some(own) = all.iter_mut().find(|d| id_of(d) == id) {
                    own["key"] = hash.into();
                    return;
                }
                let mut new = json!({ "id": id, "title": title, "kind": "page", "key": hash });
                if let Some(screen) = screen {
                    new["screen"] = screen.into();
                }
                all.push(new);
            })?;
            // Whoever waits for it waits there.
            let mut known = lock(&self.known);
            let port = known.port;
            known.ports.insert(hash.to_string(), port);
            Ok(id)
        })
    }

    /// The display's key is good for nothing any more, and its connections end, whatever its file is like. Its settings stay.
    pub fn send_away(&self, id: &str) -> Result<(), NotAway> {
        let _files = lock(&self.files);
        let mut all = self.all().to_vec();
        let own = all.iter_mut().find(|d| id_of(d) == id);
        let own = own.and_then(Value::as_object_mut);
        let key = own.ok_or(NotAway::Missing)?.remove("key");
        if let Some(Value::String(key)) = key {
            lock(&self.known).gone.insert(key);
        }
        self.put(all);
        self.change(&|all| {
            let own = all.iter_mut().find(|d| id_of(d) == id);
            if let Some(own) = own.and_then(Value::as_object_mut) {
                own.remove("key");
            }
        })
        .map_err(NotAway::NotWritten)
    }

    /// The file as it is. For who holds `files`.
    fn stored(&self) -> Result<Value, Refused> {
        let found = self.store.read(&doc())?;
        serde_json::from_slice(&found.json).map_err(|e| Refused::Unusable(e.to_string()))
    }

    /// Changes the list in the file, and then the one that counts. For who holds `files`.
    fn change(&self, change: &dyn Fn(&mut Vec<Value>)) -> Result<(), Refused> {
        self.store.amend(&doc(), &|doc| {
            if let Some(all) = doc.get_mut("displays").and_then(Value::as_array_mut) {
                change(all);
            }
        })?;
        // It is written, so it counts, also when the file can't be read again right now.
        let mut now = self.stored().map(|doc| list(&doc)).unwrap_or_else(|_| {
            let mut all = self.all().to_vec();
            change(&mut all);
            all
        });
        self.without_gone(&mut now);
        self.put(now);
        Ok(())
    }
}
