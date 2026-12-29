//! The displays and the remotes: which there are, how a new one is let in, who shows which key, and how one is sent away.
pub mod before;
pub mod keys;
pub mod known;
mod left;
pub mod may;
pub mod pairing;
mod remotes;
pub mod together;
pub use remotes::forget_editors;

pub use left::last_port;

use crate::store::{Doc, Kind, Refused, Store};
use crate::values::Values;
use keys::Wrong;
use left::{Left, Ports};
use pairing::{Fetched, Given, Pairing};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sidegrid_sources::Host;
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Remote {
    pub id: String,
    pub title: String,
    /// As it is kept. Empty when the server left the port where it was good.
    pub key: String,
    pub since: String,
    /// The user lets it read values.
    #[serde(default)]
    pub reads: bool,
    /// It is no remote but another PC that may edit. Said once, when its code was typed, and never changed.
    #[serde(default)]
    pub edits: bool,
    /// That port.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<u16>,
}

/// Who asks for something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Caller {
    /// The app or the studio on this PC, with the token.
    App,
    /// A display, with the hash of the key it showed.
    Display { id: String, key: String },
    /// The same for a remote.
    Remote { id: String, key: String },
    /// The same for another PC that may edit.
    Editor { id: String, key: String },
}

/// Why nobody was let in.
#[derive(Debug)]
pub enum NotIn {
    Pairing(pairing::Refused),
    /// There is no such display.
    Missing,
    /// It is no window of the app.
    NoWindow,
    /// There are as many remotes as there can be.
    Most,
    /// The user lets no other PC edit.
    NoEditors,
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
    /// The remotes' file can still have the key of one that was sent away or left.
    is_behind: bool,
    /// It was read since the start.
    are_remotes_read: bool,
    /// The windows that were sent away, as they were, until their file says so too: else the app opens them again.
    sent: Vec<Value>,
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

/// Where a display is that gets another key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The app's own window. Only for a display that is one.
    Window,
    /// A page anywhere, by an address with the key in it.
    Address,
}

/// Its key is with a page from here on, or with nobody: the app has no window for it any more.
pub fn to_page(display: &mut Map<String, Value>) {
    display.insert("kind".into(), "page".into());
    display.remove("monitor");
    display.remove("path");
    display.remove("taken");
}

/// Whether this one is a window on the monitor with this path.
pub fn has_window_on(display: &Value, path: &str) -> bool {
    let own = display["path"].as_str().unwrap_or_default();
    display["kind"] == "window" && !path.is_empty() && own.eq_ignore_ascii_case(path)
}

/// Whether a window belongs on this monitor. One of an old version has only the monitor's name.
pub fn may_have_window_on(display: &Value, monitor: &str, path: &str) -> bool {
    let text = |name: &str| display[name].as_str().unwrap_or_default();
    let name = text("monitor");
    let is_named =
        text("path").is_empty() && !name.is_empty() && name.eq_ignore_ascii_case(monitor);
    has_window_on(display, path) || display["kind"] == "window" && is_named
}

/// Whether this is that window still, and wasn't put on a monitor anew.
fn is_same_window(a: &Value, b: &Value) -> bool {
    let names = ["id", "kind", "key", "monitor", "path"];
    names.iter().all(|name| a[*name] == b[*name])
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
        displays.read();
        displays
    }

    /// Reads the displays again. While their file can't be read they stay as they were. Whether they are others now.
    pub fn read(&self) -> bool {
        let _files = lock(&self.files);
        self.catch_up();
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
            if written.is_ok() {
                lock(&self.known).sent.clear();
            }
        } else {
            lock(&self.known).sent.clear();
        }
        let differs = *lock(&self.known).displays != displays;
        if differs {
            self.put(displays);
        }
        lock(&self.known).is_read = true;
        self.keep_ports();
        differs
    }

    /// Takes the keys away that are gone, and makes a page of each window that was sent away. Whether there were any.
    fn without_gone(&self, displays: &mut [Value]) -> bool {
        let known = lock(&self.known);
        let mut differs = false;
        for display in displays {
            let is_gone = display["key"]
                .as_str()
                .is_some_and(|k| known.gone.contains(k));
            let is_sent = known.sent.iter().any(|sent| is_same_window(sent, display));
            let Some(own) = display.as_object_mut().filter(|_| is_gone || is_sent) else {
                continue;
            };
            own.remove("key");
            if is_sent {
                to_page(own);
            }
            differs = true;
        }
        differs
    }

    /// From here on these are the displays, and every connection of one that isn't among them any more ends.
    fn put(&self, displays: Vec<Value>) {
        lock(&self.known).displays = Arc::new(displays);
        self.end_others();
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
            Caller::Remote { id, key } => self.has_remote(id, key, false),
            Caller::Editor { id, key } => self.may_edit() && self.has_remote(id, key, true),
        }
    }

    fn has_remote(&self, id: &str, key: &str, edits: bool) -> bool {
        let known = lock(&self.known);
        let mut all = known.remotes.iter();
        all.any(|r| r.id == id && r.edits == edits && keys::same(&r.key, key))
    }

    /// Whether the user lets other PCs edit at all.
    pub fn may_edit(&self) -> bool {
        self.values.setting("network.edit") == Some(Value::Bool(true))
    }

    /// Whether somebody who was let in may read values as a remote does.
    pub fn reads(&self, caller: &Caller) -> bool {
        let Caller::Remote { id, key } = caller else {
            return matches!(caller, Caller::App | Caller::Editor { .. }) && self.still(caller);
        };
        let known = lock(&self.known);
        let mut all = known.remotes.iter();
        all.any(|r| r.id == *id && r.reads && keys::same(&r.key, key))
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
                let (id, key) = (remote.id.clone(), hash.clone());
                found = Some(match remote.edits {
                    true => Caller::Editor { id, key },
                    false => Caller::Remote { id, key },
                });
            }
        }
        found
    }

    /// Whoever was let in came by this port.
    pub fn came_by(&self, caller: &Caller, port: u16) {
        if let Caller::Display { key, .. }
        | Caller::Remote { key, .. }
        | Caller::Editor { key, .. } = caller
        {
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
                    own.as_object_mut().into_iter().for_each(to_page);
                    return;
                }
                // Whoever has a second page finds the way to it.
                let mut new =
                    json!({ "id": id, "title": title, "kind": "page", "key": hash, "dots": true });
                if let Some(screen) = screen {
                    new["screen"] = screen.into();
                }
                all.push(new);
            })?;
            // Whoever waits for it waits there.
            self.is_here(hash);
            Ok(id)
        })
    }

    /// Whoever has the key with this hash is where the server is now.
    fn is_here(&self, hash: &str) {
        let mut known = lock(&self.known);
        let port = known.port;
        known.ports.insert(hash.to_string(), port);
    }

    /// Another key for a display that needs no code: the app on this PC asks for it. It is told once, and whoever had the last one is sent
    /// away.
    pub fn new_key(&self, id: &str, place: Place) -> Result<String, NotIn> {
        let key = keys::new().ok_or(NotIn::Pairing(pairing::Refused::Failed))?;
        let hash = keys::hash(&key);
        let _files = lock(&self.files);
        let mut all = list(&self.stored()?);
        self.without_gone(&mut all);
        let own = all.iter().find(|d| id_of(d) == id).ok_or(NotIn::Missing)?;
        if place == Place::Window && own["kind"] != "window" {
            return Err(NotIn::NoWindow);
        }
        self.change(&|all| {
            let own = all.iter_mut().find(|d| id_of(d) == id);
            if let Some(own) = own.and_then(Value::as_object_mut) {
                own.insert("key".into(), hash.as_str().into());
                if place == Place::Address {
                    to_page(own);
                }
            }
        })?;
        self.is_here(&hash);
        Ok(key)
    }

    /// The window that this display has on this monitor is a page in another program from here on, which has the key with this hash.
    pub fn window_to_page(&self, id: &str, path: &str, hash: Option<&str>) -> Result<(), NotIn> {
        let _files = lock(&self.files);
        self.change(&|all| {
            // It can be another one by now, or on another monitor.
            let is_it = |d: &&mut Value| id_of(d) == id && has_window_on(d, path);
            let own = all.iter_mut().find(is_it);
            if let Some(own) = own.and_then(Value::as_object_mut) {
                let monitor = own.get("monitor").cloned().unwrap_or_default();
                let path = own.get("path").cloned().unwrap_or_default();
                to_page(own);
                // For the way back, when that program doesn't show it any more.
                own.insert("taken".into(), json!({ "monitor": monitor, "path": path }));
                own.remove("key");
                if let Some(hash) = hash {
                    own.insert("key".into(), hash.into());
                }
            }
        })?;
        let all = self.all();
        let own = all.iter().find(|d| id_of(d) == id).ok_or(NotIn::Missing)?;
        if own["kind"] == "window" || own["key"].as_str() != hash {
            return Err(NotIn::NoWindow);
        }
        if let Some(hash) = hash {
            self.is_here(hash);
        }
        Ok(())
    }

    /// The other way round: a window on this monitor, for which the app gets a key by itself. Gives the hash of the one before. With `hash` only
    /// while that is the key it has: somebody else can have been let in as this display since.
    pub fn page_to_window(
        &self,
        id: &str,
        monitor: &str,
        path: &str,
        hash: Option<&str>,
    ) -> Result<Option<String>, NotIn> {
        let _files = lock(&self.files);
        let before = Mutex::new(None);
        self.change(&|all| {
            if all.iter().any(|d| has_window_on(d, path)) {
                return;
            }
            let is_same = |d: &Value| hash.is_none_or(|hash| d["key"] == hash);
            let is_it = |d: &&mut Value| id_of(d) == id && d["kind"] != "window" && is_same(d);
            let own = all.iter_mut().find(is_it);
            if let Some(own) = own.and_then(Value::as_object_mut) {
                own.insert("kind".into(), "window".into());
                own.insert("monitor".into(), monitor.into());
                own.insert("path".into(), path.into());
                own.remove("taken");
                *lock(&before) = own.remove("key");
            }
        })?;
        let all = self.all();
        let is_it = |d: &Value| id_of(d) == id && has_window_on(d, path);
        if !all.iter().any(is_it) {
            return Err(NotIn::NoWindow);
        }
        let before = lock(&before).take();
        Ok(before.and_then(|key| key.as_str().map(str::to_string)))
    }

    /// A page becomes a window on the monitor that was chosen for it, and those in `leaves` that have theirs there have it no more. It gets the touchscreen of
    /// the first of them that has one: that belongs to the monitor.
    pub fn put_on(
        &self,
        id: &str,
        monitor: &str,
        path: &str,
        leaves: &[String],
    ) -> Result<(), NotIn> {
        let _files = lock(&self.files);
        self.change(&|all| {
            // One can have gone to another monitor since it was named.
            let leaves = |d: &Value| {
                may_have_window_on(d, monitor, path) && leaves.iter().any(|l| l == id_of(d))
            };
            let is_it = |d: &Value| id_of(d) == id && d["kind"] != "window";
            let is_full = all.iter().any(|d| has_window_on(d, path) && !leaves(d));
            if is_full || !all.iter().any(is_it) {
                return;
            }
            let mut touch = None;
            for left in all.iter_mut().filter(|d| leaves(d)) {
                if let Some(left) = left.as_object_mut() {
                    to_page(left);
                    left.remove("key");
                    touch = touch.take().or(left.remove("panel"));
                }
            }
            let own = all.iter_mut().find(|d| is_it(d));
            if let Some(own) = own.and_then(Value::as_object_mut) {
                own.insert("kind".into(), "window".into());
                own.insert("monitor".into(), monitor.into());
                own.insert("path".into(), path.into());
                own.remove("taken");
                own.remove("key");
                if let Some(touch) = touch {
                    own.insert("panel".into(), touch);
                }
            }
        })?;
        let all = self.all();
        let is_there = |d: &Value| id_of(d) == id && has_window_on(d, path);
        let is_there = all.iter().any(is_there);
        is_there.then_some(()).ok_or(NotIn::NoWindow)
    }

    /// The display's key is good for nothing any more, and its connections end, whatever its file is like. Its settings stay.
    pub fn send_away(&self, id: &str) -> Result<(), NotAway> {
        let _files = lock(&self.files);
        let mut all = self.all().to_vec();
        let own = all.iter_mut().find(|d| id_of(d) == id);
        let own = own.ok_or(NotAway::Missing)?;
        if own["kind"] == "window" {
            lock(&self.known).sent.push(own.clone());
        }
        let own = own.as_object_mut().ok_or(NotAway::Missing)?;
        let key = own.remove("key");
        to_page(own);
        if let Some(Value::String(key)) = key {
            lock(&self.known).gone.insert(key);
        }
        self.put(all);
        self.change(&|all| {
            let own = all.iter_mut().find(|d| id_of(d) == id);
            if let Some(own) = own.and_then(Value::as_object_mut) {
                own.remove("key");
                to_page(own);
            }
        })
        .map_err(NotAway::NotWritten)
    }

    /// Has a display show this screen from now on, or, without one, what displays without their own show.
    pub fn give_screen(&self, id: &str, screen: Option<&str>) -> Result<(), NotIn> {
        let _files = lock(&self.files);
        if !list(&self.stored()?).iter().any(|d| id_of(d) == id) {
            return Err(NotIn::Missing);
        }
        self.change(&|all| {
            let own = all.iter_mut().find(|d| id_of(d) == id);
            let Some(own) = own.and_then(Value::as_object_mut) else {
                return;
            };
            // The page it was held to is one of the screen before.
            own.remove("page");
            match screen {
                Some(screen) => own.insert("screen".into(), screen.into()),
                None => own.remove("screen"),
            };
        })?;
        Ok(())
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
                self.without_gone(all);
                change(all);
            }
        })?;
        lock(&self.known).sent.clear();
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
