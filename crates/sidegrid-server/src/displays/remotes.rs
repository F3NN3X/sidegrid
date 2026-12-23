//! The remotes: how one is let in and sent away, and the file they are in.
use super::{Displays, NotAway, NotIn, Remote, lock, new_id};
use crate::clock;
use crate::log;
use crate::store::Refused;
use serde::{Deserialize, Serialize};

/// Remotes with their keys. It is this PC's own, so it is in no backup.
const REMOTES: &str = "remotes.json";
const MOST_REMOTES: usize = 50;

#[derive(Serialize, Deserialize)]
struct Remotes {
    format: u32,
    remotes: Vec<Remote>,
}

impl Displays {
    pub(super) fn read_remotes(&self) {
        let _files = lock(&self.files);
        match self.stored_remotes() {
            Ok(remotes) => lock(&self.known).remotes = remotes,
            Err(why) => log::say(&format!("the remotes can't be read: {why:?}")),
        }
    }

    /// The remotes in their file. For who holds `files`. What can't be used is put aside, and then they are those that are known: at the
    /// start none, and later all that were let in.
    fn stored_remotes(&self) -> Result<Vec<Remote>, Refused> {
        let found = self.store.own_file(REMOTES)?;
        let usable = found.as_ref().map(|found| {
            let found = serde_json::from_slice::<Remotes>(found).ok();
            found.filter(|found| found.format == 1)
        });
        if matches!(usable, Some(None)) {
            let file = self.store.root().join("state").join(REMOTES);
            let aside = self.store.put_aside(&file, "It can't be read.", 3);
            aside.map_err(|e| Refused::Failed(e.to_string()))?;
        }
        let known = lock(&self.known);
        let mut remotes = usable
            .flatten()
            .map_or_else(|| known.remotes.clone(), |found| found.remotes);
        remotes.retain(|r| !known.gone.contains(&r.key));
        Ok(remotes)
    }

    pub fn pair_remote(&self, code: &str, title: &str) -> Result<String, NotIn> {
        self.pair(code, "remote", |hash| {
            let _files = lock(&self.files);
            let mut remotes = self.stored_remotes()?;
            if remotes.len() >= MOST_REMOTES {
                return Err(NotIn::Most);
            }
            let id = new_id(title, "remote", |id| remotes.iter().any(|r| r.id == id));
            remotes.push(Remote {
                id: id.clone(),
                title: title.to_string(),
                key: hash.to_string(),
                since: clock::iso(clock::now()),
            });
            self.keep_remotes(remotes)?;
            Ok(id)
        })
    }

    /// The same for a remote.
    pub fn send_remote_away(&self, id: &str) -> Result<(), NotAway> {
        let _files = lock(&self.files);
        {
            let mut known = lock(&self.known);
            let at = known.remotes.iter().position(|r| r.id == id);
            let gone = known.remotes.remove(at.ok_or(NotAway::Missing)?);
            known.gone.insert(gone.key);
            known.is_behind = true;
        }
        self.end_others();
        self.without_gone_remotes().map_err(NotAway::NotWritten)
    }

    /// Writes the remotes without those that were sent away. For who holds `files`.
    fn without_gone_remotes(&self) -> Result<(), Refused> {
        self.keep_remotes(self.stored_remotes()?)
    }

    /// The same when it couldn't be done yet: else one of them is let in again at the next start. That it couldn't was said when it was
    /// sent away. For who holds `files`.
    pub(super) fn catch_up(&self) {
        let is_behind = lock(&self.known).is_behind;
        if is_behind {
            let _ = self.without_gone_remotes();
        }
    }

    /// Ends every connection of a display or a remote that isn't among them any more.
    pub(super) fn end_others(&self) {
        let connections = &self.values.connections;
        connections.keep(|caller| self.still(caller));
    }

    fn keep_remotes(&self, remotes: Vec<Remote>) -> Result<(), Refused> {
        let file = Remotes { format: 1, remotes };
        let json = serde_json::to_vec(&file).map_err(|e| Refused::Failed(e.to_string()))?;
        self.store.write_own_file(REMOTES, &json)?;
        {
            let mut known = lock(&self.known);
            known.remotes = file.remotes;
            known.is_behind = false;
        }
        self.end_others();
        Ok(())
    }
}
