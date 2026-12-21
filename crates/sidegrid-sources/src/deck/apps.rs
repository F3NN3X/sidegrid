//! Which decks in the Stream Deck app are ours, kept on the disk with what the user answered there. Only one of these is ever deleted, and
//! only when the user forgot or renamed it: one that is merely wanted no more, as after an older backup, stays with its keys.
//!
//! The decks and what hands them their work run in one task, so nothing here is waited for: [`Apps::keep_up`] alone reads and writes.
use super::decks::{Deck, Gone, is_numbered, is_same};
use super::wire::VirtualDevice;
use crate::Context;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::timeout;

/// The wait after what is kept couldn't be read.
const AGAIN: Duration = Duration::from_secs(1);

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Own {
    /// The deck here that it is, or was.
    id: String,
    name: String,
    /// What the app calls it. Empty while it is being made.
    app: String,
    /// It has to go.
    #[serde(default)]
    leaves: bool,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct All {
    decks: Vec<Own>,
    /// Up to when it is known what the user forgot or renamed.
    until: u64,
    /// The code of the key that the user said no to.
    no: Option<String>,
}

#[derive(Default)]
struct Now {
    /// None until it is read. Then nothing is kept over it.
    all: Option<All>,
    /// It is to be read.
    reads: bool,
    /// What is to be written.
    writes: Option<Value>,
    is_over: bool,
}

#[derive(Default)]
pub struct Apps {
    now: Mutex<Now>,
    work: Notify,
    /// Told when it was read.
    pub read: Notify,
}

/// What the app has under the name of a deck.
pub enum Found {
    /// This one, which is ours.
    Own(String),
    /// One that the user made.
    Other,
    Nothing,
}

impl Apps {
    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn see<T>(&self, see: impl FnOnce(&All) -> T) -> Option<T> {
        self.now().all.as_ref().map(see)
    }

    fn change(&self, change: impl FnOnce(&mut All)) {
        let mut now = self.now();
        let Some(all) = now.all.as_mut() else { return };
        let before = all.clone();
        change(all);
        if *all != before {
            now.writes = Some(json!(all));
            self.work.notify_one();
        }
    }

    /// Reads and writes, one after another, until it is over and all is written.
    pub async fn keep_up(&self, ctx: &Context) {
        let mut is_said = false;
        loop {
            let (writes, reads, is_over) = {
                let mut now = self.now();
                (now.writes.take(), now.reads, now.is_over)
            };
            if let Some(all) = writes {
                let is_kept = ctx.keep(all.clone()).await;
                if !is_kept && !is_said {
                    ctx.log("which decks are its own can't be written now");
                }
                is_said = !is_kept;
                if !is_kept {
                    self.now().writes.get_or_insert(all);
                    if is_over {
                        return;
                    }
                    let _ = timeout(AGAIN, self.work.notified()).await;
                }
            } else if is_over {
                return;
            } else if !reads {
                self.work.notified().await;
            } else if let Ok(kept) = ctx.kept().await {
                let mut now = self.now();
                // It can be switched off by now.
                if std::mem::take(&mut now.reads) {
                    let kept = kept.and_then(|kept| serde_json::from_value(kept).ok());
                    now.all = Some(kept.unwrap_or_default());
                    self.read.notify_one();
                }
            } else {
                let _ = timeout(AGAIN, self.work.notified()).await;
            }
        }
    }

    pub fn over(&self) {
        self.now().is_over = true;
        self.work.notify_one();
    }

    pub fn is_known(&self) -> bool {
        self.now().all.is_some()
    }

    /// The connection is gone or off. What was kept is read again when it is back.
    pub fn forget(&self) {
        let mut now = self.now();
        now.all = None;
        now.reads = false;
    }

    /// These are wanted now, and those the user forgot or renamed have to go. One that is wanted again before it went stays.
    pub fn want(&self, decks: &[Deck], gone: &[Gone]) {
        if !self.is_known() {
            self.now().reads = true;
            self.work.notify_one();
            return;
        }
        self.change(|all| {
            let until = all.until;
            let new = || gone.iter().filter(|g| g.at > until);
            for own in &mut all.decks {
                let is_wanted = decks.iter().any(|d| is_same(&d.name, &own.name));
                own.leaves |= new().any(|g| is_same(&g.name, &own.name));
                own.leaves &= !is_wanted;
            }
            all.until = new().map(|g| g.at).max().unwrap_or(until);
        });
    }

    /// The decks that have something to go.
    pub fn leaving(&self) -> BTreeSet<String> {
        let ids = |all: &All| {
            let old = all.decks.iter().filter(|own| own.leaves);
            old.map(|own| own.id.clone()).collect()
        };
        self.see(ids).unwrap_or_default()
    }

    /// What the app calls those of this deck that have to go.
    pub fn old(&self, id: &str) -> Vec<String> {
        let apps = |all: &All| {
            let old = all.decks.iter().filter(|own| own.leaves && own.id == id);
            old.map(|own| own.app.clone()).collect()
        };
        self.see(apps).unwrap_or_default()
    }

    pub fn leaves(&self, app: &str) -> bool {
        let is_it = |own: &Own| own.leaves && own.app == app;
        self.see(|all| all.decks.iter().any(is_it)) == Some(true)
    }

    /// Whether the one that the app makes for this deck now has to go when it is there.
    pub fn leaves_unmade(&self, id: &str) -> bool {
        self.old(id).iter().any(String::is_empty)
    }

    /// The link was lost while the app made one for this deck: with what the app has now, it is known whether it did.
    pub fn settle(&self, id: &str, list: &[VirtualDevice]) {
        self.change(|all| {
            let Some(at) = all
                .decks
                .iter()
                .position(|o| o.id == id && o.app.is_empty())
            else {
                return;
            };
            let is_new = |d: &&VirtualDevice| {
                is_same(&d.name, &all.decks[at].name) && all.decks.iter().all(|o| o.app != d.id)
            };
            match list.iter().find(is_new).map(|d| d.id.clone()) {
                Some(app) => all.decks[at].app = app,
                None => _ = all.decks.remove(at),
            }
        });
    }

    /// By its name only one of ours is taken, or one that is called as only ours are.
    pub fn find(&self, name: &str, list: &[VirtualDevice]) -> Found {
        let own = self.see(|all| all.decks.clone()).unwrap_or_default();
        let is_own = |d: &&VirtualDevice| {
            let mut own = own.iter();
            own.any(|own| own.app == d.id && is_same(&own.name, name))
        };
        if let Some(found) = list.iter().find(is_own) {
            return Found::Own(found.id.clone());
        }
        let is_free = |d: &VirtualDevice| own.iter().all(|own| own.app != d.id);
        match list.iter().find(|d| is_same(&d.name, name)) {
            Some(found) if is_numbered(&found.name) && is_free(found) => {
                Found::Own(found.id.clone())
            }
            Some(_) => Found::Other,
            None => Found::Nothing,
        }
    }

    /// The app has it under this name, or is about to: then `app` is empty.
    pub fn has(&self, id: &str, name: &str, app: &str, leaves: bool) {
        self.change(|all| {
            all.decks.retain(|own| {
                let is_made = own.id == id && own.app.is_empty();
                let is_it = !app.is_empty() && own.app == app;
                !is_it && !is_made && (own.leaves || !is_same(&own.name, name))
            });
            all.decks.push(Own {
                id: id.into(),
                name: name.into(),
                app: app.into(),
                leaves,
            });
        });
    }

    /// The app has this one no more.
    pub fn went(&self, id: &str, app: &str) {
        self.change(|all| all.decks.retain(|own| own.id != id || own.app != app));
    }

    /// Whether the user said no to the key with this code.
    pub fn is_no(&self, code: &str) -> bool {
        self.see(|all| all.no.as_deref() == Some(code)) == Some(true)
    }

    pub fn say_no(&self, code: Option<String>) {
        self.change(|all| all.no = code);
    }
}
