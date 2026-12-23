//! Displays and remotes whose port the server left. One that didn't come along goes on sending its key there, whoever has that port by
//! then: so the key is good for nothing from then on, and it has to be let in again. Where the server was last is kept, so it is the same
//! when another port counts at a start, or when the server ends while some of them are still on their way.
use super::{Displays, Known, Remote, id_of, lock};
use crate::log;
use crate::store::Store;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// It is this PC's own, so it is in no backup.
const FILE: &str = "ports.json";
const FORMAT: u32 = 1;

/// A display or a remote that is still at this port, or was when the port was left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Left {
    id: String,
    /// As it is kept.
    pub key: String,
    pub port: u16,
    #[serde(default)]
    is_remote: bool,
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

/// Where the server on this folder was last. None when nobody knows.
pub fn last_port(store: &Store) -> Option<u16> {
    last(store).map(|last| last.port)
}

impl Known {
    fn shown(&self, key: &str) -> u16 {
        *self.ports.get(key).unwrap_or(&self.first)
    }

    /// Which of these showed their key last at a port like this.
    fn shown_at(&self, displays: &[Value], is_it: impl Fn(u16) -> bool) -> Vec<Left> {
        let one = |display: &Value| {
            let key = display["key"].as_str()?.to_string();
            let port = self.shown(&key);
            let id = id_of(display).to_string();
            let is_remote = false;
            is_it(port).then_some(Left {
                id,
                key,
                port,
                is_remote,
            })
        };
        displays.iter().filter_map(one).collect()
    }

    /// The same for remotes.
    fn remotes_at(&self, remotes: &[Remote], is_it: impl Fn(u16) -> bool) -> Vec<Left> {
        let one = |remote: &Remote| {
            let port = self.shown(&remote.key);
            (remote.left.is_none() && is_it(port)).then(|| Left {
                id: remote.id.clone(),
                key: remote.key.clone(),
                port,
                is_remote: true,
            })
        };
        remotes.iter().filter_map(one).collect()
    }

    /// The keys that were shown last at a port like this are good for nothing any more.
    fn void(&mut self, those: Vec<Left>) {
        for left in those {
            if self.gone.insert(left.key.clone()) {
                self.left.push(left);
            }
        }
    }

    /// The same for the remotes at ports that aren't ours, with what was just read. They stay among them without a key, and those that were
    /// sent away go. Whether there were any.
    pub(super) fn leave_remotes(&mut self, remotes: &mut Vec<Remote>) -> bool {
        self.void(self.remotes_at(remotes, |port| !self.ours.contains(&port)));
        let mut differs = false;
        remotes.retain_mut(|remote| {
            if remote.left.is_some() || !self.gone.contains(&remote.key) {
                return true;
            }
            differs = true;
            let left = self.left.iter().find(|left| left.key == remote.key);
            remote.left = left.map(|left| left.port);
            remote.key.clear();
            remote.left.is_some()
        });
        differs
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

    /// This port isn't ours any more, or wasn't for a while. Whether a display or a remote was still there.
    pub fn leave(&self, port: u16) -> bool {
        let _files = lock(&self.files);
        let mut all = self.all().to_vec();
        let had_remotes = {
            let mut known = lock(&self.known);
            if port != known.port {
                known.ours.remove(&port);
            }
            let mut those = known.shown_at(&all, |at| at == port);
            let mut remotes = std::mem::take(&mut known.remotes);
            those.extend(known.remotes_at(&remotes, |at| at == port));
            known.void(those);
            let had_some = known.leave_remotes(&mut remotes);
            known.remotes = remotes;
            known.is_behind |= had_some;
            had_some
        };
        if had_remotes {
            self.end_others();
            self.catch_up();
        }
        let had_some = self.without_gone(&mut all);
        if had_some {
            self.put(all);
            if let Err(why) = self.change(&|_| ()) {
                log::say(&format!(
                    "keys that were left are still in the file: {why:?}"
                ));
            }
        }
        self.keep_ports();
        had_some || had_remotes
    }

    /// The same for all ports that aren't ours, with what was just read.
    pub(super) fn leave_lost(&self, displays: &[Value]) {
        let mut known = lock(&self.known);
        let those = known.shown_at(displays, |port| !known.ours.contains(&port));
        known.void(those);
    }

    /// Writes where the server is, and who isn't there, when that is something else than before. For who holds `files`, and only once the
    /// displays and the remotes were read. Not written, all of them have to be let in again at the next start.
    pub(super) fn keep_ports(&self) {
        let now = {
            let mut known = lock(&self.known);
            if !known.is_read || !known.are_remotes_read {
                return;
            }
            let (displays, is_behind) = (known.displays.clone(), known.is_behind);
            // Not of one that was let in again, or removed.
            known.left.retain(|left| {
                if left.is_remote {
                    // Its own file says it, once that is written.
                    return is_behind;
                }
                let own = displays.iter().find(|d| id_of(d) == left.id);
                own.is_some_and(|d| d["key"].as_str().is_none_or(|key| key == left.key))
            });
            let here = known.port;
            let mut behind = known.shown_at(&displays, |port| port != here);
            behind.extend(known.remotes_at(&known.remotes, |port| port != here));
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
        let left = left.find(|left| left.id == id && !left.is_remote && own["key"].is_null())?;
        Some(left.port)
    }
}
