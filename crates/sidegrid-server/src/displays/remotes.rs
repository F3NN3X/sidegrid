//! The remotes, and beside them the other PCs that may edit: how one is let in and sent away, and the file they are in.
use super::{Displays, NotAway, NotIn, Remote, lock, new_id};
use crate::clock;
use crate::log;
use crate::store::{Refused, Store};
use serde::{Deserialize, Serialize};

/// Remotes with their keys. It is this PC's own, so it is in no backup.
const REMOTES: &str = "remotes.json";
const MOST_REMOTES: usize = 50;

#[derive(Serialize, Deserialize)]
struct Remotes {
    format: u32,
    remotes: Vec<Remote>,
}

/// Takes the other PCs that may edit out of the file, for who begins anew while no server runs.
pub fn forget_editors(store: &Store) -> Result<(), Refused> {
    let Some(found) = store.own_file(REMOTES)? else {
        return Ok(());
    };
    // One that can't be read lets nobody in.
    let Ok(mut all) = serde_json::from_slice::<Remotes>(&found) else {
        return Ok(());
    };
    all.remotes.retain(|remote| !remote.edits);
    let json = serde_json::to_vec(&all).map_err(|e| Refused::Failed(e.to_string()))?;
    store.write_own_file(REMOTES, &json)
}

impl Displays {
    /// For who holds `files`.
    fn read_remotes(&self) {
        match self.stored_remotes() {
            Ok(remotes) => {
                let mut known = lock(&self.known);
                known.remotes = remotes;
                known.are_remotes_read = true;
            }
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
        let mut known = lock(&self.known);
        let mut remotes = usable
            .flatten()
            .map_or_else(|| known.remotes.clone(), |found| found.remotes);
        if known.are_remotes_read {
            remotes.retain_mut(|remote| {
                let own = known.remotes.iter().find(|own| own.id == remote.id);
                // The file can still say that one may read values that was told it may not.
                remote.reads &= own.is_some_and(|own| own.reads);
                // None becomes another PC that edits because its file says so, and nothing else either.
                !remote.edits || own.is_some_and(|own| own.edits)
            });
        }
        known.is_behind |= known.leave_remotes(&mut remotes);
        Ok(remotes)
    }

    pub fn pair_remote(&self, code: &str, title: &str, reads: bool) -> Result<String, NotIn> {
        self.pair_as("remote", code, title, reads)
    }

    /// Lets in another PC, which may edit from then on. Only while the user lets any.
    pub fn pair_editor(&self, code: &str, title: &str) -> Result<String, NotIn> {
        if !self.may_edit() {
            return Err(NotIn::NoEditors);
        }
        self.pair_as("editor", code, title, false)
    }

    fn pair_as(
        &self,
        kind: &'static str,
        code: &str,
        title: &str,
        reads: bool,
    ) -> Result<String, NotIn> {
        let edits = kind == "editor";
        self.pair(code, kind, |hash| {
            let _files = lock(&self.files);
            let mut remotes = self.stored_remotes()?;
            // The same one, let in again.
            remotes.retain(|r| r.left.is_none() || r.title != title || r.edits != edits);
            if remotes.len() >= MOST_REMOTES {
                return Err(NotIn::Most);
            }
            let id = new_id(title, kind, |id| remotes.iter().any(|r| r.id == id));
            remotes.push(Remote {
                id: id.clone(),
                title: title.to_string(),
                key: hash.to_string(),
                since: clock::iso(clock::now()),
                reads,
                edits,
                left: None,
            });
            self.keep_remotes(remotes)?;
            self.is_here(hash);
            Ok(id)
        })
    }

    /// Has a remote read values, or not any more. That it may not counts at once, whatever its file is like, and that it may only once it is
    /// written.
    pub fn let_read(&self, id: &str, reads: bool) -> Result<(), NotAway> {
        let _files = lock(&self.files);
        let title = {
            let mut known = lock(&self.known);
            let mut all = known.remotes.iter_mut();
            let own = all.find(|r| r.id == id && r.left.is_none() && !r.edits);
            let own = own.ok_or(NotAway::Missing)?;
            own.reads &= reads;
            let title = own.title.clone();
            known.is_behind |= !reads;
            title
        };
        self.end_others();
        let mut remotes = self.stored_remotes().map_err(NotAway::NotWritten)?;
        let own = remotes.iter_mut().find(|r| r.id == id);
        own.ok_or(NotAway::Missing)?.reads = reads;
        self.keep_remotes(remotes).map_err(NotAway::NotWritten)?;
        let how = if reads { "may read" } else { "reads no" };
        log::say(&format!("the remote {title:?} {how} values from now on"));
        Ok(())
    }

    /// The same for a remote.
    pub fn send_remote_away(&self, id: &str) -> Result<(), NotAway> {
        let _files = lock(&self.files);
        {
            let mut known = lock(&self.known);
            let at = known.remotes.iter().position(|r| r.id == id);
            let gone = known.remotes.remove(at.ok_or(NotAway::Missing)?);
            // One that was left has none any more.
            if gone.left.is_none() {
                known.left.retain(|left| left.key != gone.key);
                known.gone.insert(gone.key);
                known.is_behind = true;
            }
        }
        self.end_others();
        let written = self.stored_remotes().and_then(|mut remotes| {
            remotes.retain(|r| r.id != id);
            self.keep_remotes(remotes)
        });
        written.map_err(NotAway::NotWritten)
    }

    /// Every other PC that may edit. One whose going couldn't be written is out too, and that is tried again.
    pub fn send_editors_away(&self) {
        for editor in self.remotes().iter().filter(|remote| remote.edits) {
            let _ = self.send_remote_away(&editor.id);
        }
    }

    /// Writes the remotes without the keys that are gone. For who holds `files`.
    fn without_gone_remotes(&self) -> Result<(), Refused> {
        self.keep_remotes(self.stored_remotes()?)
    }

    /// The same when it couldn't be done yet: else one of them is let in again at the next start. That it couldn't was said when it was
    /// sent away. Also reads them when that couldn't be done. For who holds `files`.
    pub(super) fn catch_up(&self) {
        if !lock(&self.known).are_remotes_read {
            self.read_remotes();
        }
        let is_behind = lock(&self.known).is_behind;
        if is_behind {
            let _ = self.without_gone_remotes();
        }
    }

    /// Ends every connection of who isn't among them any more, or may not edit any more, and has those of the remotes read values or not.
    pub fn end_others(&self) {
        let connections = &self.values.connections;
        connections.keep(|caller| self.still(caller));
        connections.let_read(|caller| self.reads(caller));
    }

    fn keep_remotes(&self, remotes: Vec<Remote>) -> Result<(), Refused> {
        let file = Remotes { format: 1, remotes };
        let json = serde_json::to_vec(&file).map_err(|e| Refused::Failed(e.to_string()))?;
        self.store.write_own_file(REMOTES, &json)?;
        {
            let mut known = lock(&self.known);
            known.remotes = file.remotes;
            (known.is_behind, known.are_remotes_read) = (false, true);
        }
        self.end_others();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn who_begins_anew_without_a_server_lets_no_other_pc_edit() {
        let root = std::env::temp_dir().join(format!("sidegrid-editors-{}", std::process::id()));
        fs::create_dir_all(root.join("state")).expect("a folder");
        let one = |id: &str, edits: bool| serde_json::json!({ "id": id, "title": id, "key": "sha256:00", "since": "2026-12-23T10:00:00Z", "reads": false, "edits": edits });
        let all = serde_json::json!({ "format": 1, "remotes": [one("phone", false), one("laptop", true)] });
        let file = root.join("state").join(REMOTES);
        fs::write(&file, all.to_string()).expect("written");
        forget_editors(&Store::open(&root, "test")).expect("forgotten");
        let left: Remotes =
            serde_json::from_slice(&fs::read(&file).expect("the file")).expect("JSON");
        let _ = fs::remove_dir_all(&root);
        let left: Vec<_> = left.remotes.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(left, ["phone"]);
    }
}
