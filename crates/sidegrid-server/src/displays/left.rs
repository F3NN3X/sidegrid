//! Displays whose port the server left. One that didn't come along goes on sending its key there, whoever has that port by then: so the key
//! is good for nothing from then on, and the display has to be let in again. Where the server was last is kept, so it is the same when
//! another port counts at a start, or when the server ends while some of them are still on their way.
use super::{Displays, Known, id_of, lock};
use crate::log;
use crate::store::Store;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// It is this PC's own, so it is in no backup.
const FILE: &str = "ports.json";
const FORMAT: u32 = 1;

/// A display that is still at this port, or was when the port was left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Left {
    id: String,
    /// As it is kept.
    pub key: String,
    port: u16,
}

/// `left` are those whose keys are good for nothing at the next start, whatever the displays' own file says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Ports {
    format: u32,
    pub port: u16,
    pub left: Vec<Left>,
}

/// What the last server wrote. None when there is nothing that can be used: then nobody knows of another port.
pub(super) fn last(store: &Store) -> Option<Ports> {
    let found = store.own_file(FILE).ok()??;
    let found = serde_json::from_slice::<Ports>(&found).ok();
    found.filter(|found| found.format == FORMAT)
}

impl Known {
    /// Which of these showed their key last at a port like this.
    fn shown_at(&self, displays: &[Value], is_it: impl Fn(u16) -> bool) -> Vec<Left> {
        let one = |display: &Value| {
            let key = display["key"].as_str()?.to_string();
            let port = *self.ports.get(&key).unwrap_or(&self.first);
            let id = id_of(display).to_string();
            is_it(port).then_some(Left { id, key, port })
        };
        displays.iter().filter_map(one).collect()
    }

    /// The keys that were shown last at a port like this are good for nothing any more.
    fn void(&mut self, displays: &[Value], is_it: impl Fn(u16) -> bool) {
        for left in self.shown_at(displays, is_it) {
            if self.gone.insert(left.key.clone()) {
                self.left.push(left);
            }
        }
    }
}

impl Displays {
    /// The server is at this port now. Whoever waits for its key asks for another code there.
    pub fn go_to(&self, port: u16) {
        {
            let mut known = lock(&self.known);
            known.port = port;
            known.ours.insert(port);
        }
        lock(&self.pairing).forget();
    }

    /// This port isn't ours any more, or wasn't for a while. Whether a display was still there.
    pub fn leave(&self, port: u16) -> bool {
        let _files = lock(&self.files);
        let mut all = self.all().to_vec();
        {
            let mut known = lock(&self.known);
            if port != known.port {
                known.ours.remove(&port);
            }
            known.void(&all, |at| at == port);
        }
        let had_some = self.without_gone(&mut all);
        if had_some {
            self.put(all);
            if let Err(why) = self.change(&|all| _ = self.without_gone(all)) {
                log::say(&format!(
                    "keys that were left are still in the file: {why:?}"
                ));
            }
        }
        self.keep_ports();
        had_some
    }

    /// The same for all ports that aren't ours, with what was just read.
    pub(super) fn leave_lost(&self, displays: &[Value]) {
        let mut known = lock(&self.known);
        let ours = known.ours.clone();
        known.void(displays, |port| !ours.contains(&port));
    }

    /// Writes where the server is, and who isn't there, when that is something else than before. For who holds `files`, and only once the
    /// displays were read. Not written, all of them have to be let in again at the next start.
    pub(super) fn keep_ports(&self) {
        let now = {
            let mut known = lock(&self.known);
            if !known.is_read {
                return;
            }
            let displays = known.displays.clone();
            // Not of one that was let in again, or removed.
            known.left.retain(|left| {
                let own = displays.iter().find(|d| id_of(d) == left.id);
                own.is_some_and(|d| d["key"].as_str().is_none_or(|key| key == left.key))
            });
            let here = known.port;
            let behind = known.shown_at(&displays, |port| port != here);
            let left = known.left.iter().cloned().chain(behind).collect();
            let now = Ports {
                format: FORMAT,
                port: here,
                left,
            };
            if known.kept_ports.as_ref() == Some(&now) {
                return;
            }
            now
        };
        let json = serde_json::to_vec(&now).unwrap_or_default();
        match self.store.write_own_file(FILE, &json) {
            Ok(()) => lock(&self.known).kept_ports = Some(now),
            // It is tried again at the next look.
            Err(why) => log::say(&format!("the port can't be kept: {why:?}")),
        }
    }

    /// The port where this display's key was good last, when it has to be let in again because the server left that one.
    pub fn left_at(&self, id: &str) -> Option<u16> {
        let known = lock(&self.known);
        let own = known.displays.iter().find(|d| id_of(d) == id)?;
        let mut left = known.left.iter().rev();
        let left = left.find(|left| left.id == id && own["key"].is_null())?;
        Some(left.port)
    }
}
