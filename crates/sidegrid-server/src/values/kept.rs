//! What a source keeps for itself, in a file of its own in `state`. It goes with the connection it is there because of.
use super::{Values, lock};
use crate::connections::{Leaving, Not, kinds};
use crate::log;
use crate::store::KEPT_BY_SOURCE;
use serde_json::Value;
use sidegrid_sources::Unread;
use sidegrid_sources::accounts::steam;

/// The file in `state` with what a source keeps for itself.
fn kept_in(source: &str) -> String {
    format!("{KEPT_BY_SOURCE}{source}.json")
}

impl Values {
    /// Takes a connection away, with what its source kept because of it. For what comes back: [`Saved::remove`].
    pub fn disconnect(&self, id: &str) -> Result<Option<Leaving>, Not> {
        let source = self.saved.source_of(id);
        let done = self.saved.remove(id);
        // Also when something else of it couldn't be taken away.
        if let Some(source) = source.filter(|_| self.saved.source_of(id).is_none()) {
            self.forget_kept(&source);
        }
        done
    }

    /// What a source keeps goes with its last connection. Of what was played, only that of the accounts that are left stays.
    fn forget_kept(&self, source: &str) {
        let _one = lock(&self.keeping);
        let (name, left) = (kept_in(source), self.saved.typed_in(source, steam::ACCOUNT));
        // Copies that couldn't be read can have it too.
        let _ = self.store.drop_aside(&format!("state/{name}"));
        let found = match self.store.own_file(&name) {
            Ok(None) => return,
            Ok(Some(found)) => serde_json::from_slice(&found).ok(),
            // Another program holds it. What the connections that are left have made can't be had back, so then all of it stays.
            Err(_) if self.saved.has(source) => {
                log::say(&format!(
                    "{name} can't be read now, so nothing of it is taken away"
                ));
                return;
            }
            Err(_) => None,
        };
        let stays = found.and_then(|kept: Value| match source {
            "steam" => steam::left(kept, &left),
            _ => self.saved.has(source).then_some(kept),
        });
        let done = match stays {
            Some(kept) => self
                .store
                .write_own_file(&name, kept.to_string().as_bytes()),
            None => self.store.remove_own_file(&name),
        };
        if done.is_err() {
            log::say(&format!("{name} can't be taken away"));
        }
    }

    pub(super) fn read_kept(&self, source: &str) -> Result<Option<Value>, Unread> {
        let name = kept_in(source);
        let found = self.store.own_file(&name).map_err(|_| Unread)?;
        let Some(found) = found else { return Ok(None) };
        if let Ok(kept) = serde_json::from_slice(&found) {
            return Ok(Some(kept));
        }
        let file = self.store.root().join("state").join(name);
        let aside = self.store.put_aside(&file, "It can't be read.", 3);
        aside.map(|()| None).map_err(|_| Unread)
    }

    pub(super) fn write_kept(&self, source: &str, what: &Value) -> bool {
        let _one = lock(&self.keeping);
        // Its last connection went while this was on its way.
        if kinds::own(source).is_some() && !self.saved.has(source) {
            return false;
        }
        let written = self
            .store
            .write_own_file(&kept_in(source), what.to_string().as_bytes());
        written.is_ok()
    }
}
