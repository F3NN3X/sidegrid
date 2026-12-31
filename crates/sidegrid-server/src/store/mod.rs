//! Everything in `mine/` and `state/` is read and written here, and nowhere else.
//!
//! A write says which version it was made from, and is refused when the file is another one by now: a second window, or an edit
//! by hand. It is checked first, and goes to a new file that takes the old one's place. Nothing the app replaces is deleted: it is
//! moved to `state/replaced/`, `state/set-aside/` or `state/trash/`.
mod after;
mod aside;
mod backup;
mod beside;
mod brought;
mod copy;
mod days;
pub mod disk;
mod drafts;
mod first;
mod health;
mod inside;
mod keys;
mod kind;
mod library;
mod old_names;
mod pace;
pub mod picture;
mod replaced;
mod rescue;
mod restore;
mod schedule;
mod script;
mod secrets;
mod settings;
pub mod sites;
#[cfg(test)]
mod tests;
mod text;
mod trash;
mod tree;
mod value_uses;
mod versions;
mod watch;

pub use after::{documents, is_cut_off};
pub use aside::Aside;
pub use backup::{KEPT_BY_SOURCE, Made, TOLD, Why};
pub use beside::{Beside, all as beside};
pub use copy::built_in_files;
pub use inside::{Backup, Counts, Inside as InBackup, Package};
pub use kind::{Doc, Kind};
pub use library::{
    Face, LARGEST_FONT, LARGEST_SIDE, Listed as InLibrary, Place, Use, WIDTHS, bare, made_again,
    pack, width_for,
};
pub use rescue::{Before, Lost, lost_settings};
pub use schedule::Trouble;
pub use settings::{settings, written};
pub use value_uses::names;
pub use watch::{EVERY as LOOKS_EVERY, Hears, Name};

use crate::packages::sent;
use crate::{clock, log};
use backup::Instead;
use health::Health;
use pace::Pace;
use restore::About;
use serde_json::Value;
use sidegrid_formats::types::WireDataState;
use sidegrid_formats::{
    Finding, Level, Rule, check_document, guide_for_own_theme, hide_secrets, keep_secrets,
    saved_by_later, written_twice,
};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::Duration;
use watch::Watch;

/// Why something was not done. Nothing has changed then.
#[derive(Debug)]
pub enum Refused {
    /// There is no such document.
    Missing,
    /// It cannot be called this.
    Name,
    /// What is changed is in a theme of the user's that isn't there.
    NoTheme,
    /// The file is another one than the change was made from: the version it has now, if it is there.
    Stale(Option<String>),
    /// Something uses it, and whoever wants it gone wasn't told of that: what does.
    Used(String),
    /// The checker finds errors in the document.
    Wrong(Vec<Finding>),
    /// What was sent is not what it has to be.
    Unusable(String),
    /// The file there now cannot be used: why, and its version.
    Broken(String, String),
    /// The same of one that a later version saved: what it is, who saved it and what can be done, and its version.
    OfLater(String, String),
    /// The backup doesn't have all there was, and nobody has said that is all right.
    LeavesOut(Vec<String>),
    /// Something on the way to the file is a link.
    Link,
    /// Another program holds the file.
    Busy,
    ReadOnly,
    Full,
    /// A restore came to a stop halfway, and goes on when nobody holds its files.
    Halfway,
    Failed(String),
}

/// Why this document, as it is in its file, can't be used.
fn cannot_use(root: &Path, doc: &Doc, bytes: &[u8], why: String) -> Refused {
    if text::is_later(bytes, doc.format()) {
        of_later(root, doc.kind.said(), &doc.file(root), bytes)
    } else {
        Refused::Broken(why, disk::version(bytes))
    }
}

/// `what`: what the file is to the user.
fn of_later(root: &Path, what: &str, file: &Path, bytes: &[u8]) -> Refused {
    let doc = serde_json::from_slice::<Value>(text::without_mark(bytes)).unwrap_or_default();
    let by = saved_by_later(&doc).or_else(|| saved_by_later(&doc["doc"]));
    let by = by.map_or("A later Sidegrid".into(), |by| format!("Sidegrid {by}"));
    let file = aside::within(root, file);
    let say = format!(
        "{by} saved {what} ({file}), and this version can't read that file. Update Sidegrid, or put back a backup from before the update."
    );
    Refused::OfLater(say, disk::version(bytes))
}

/// Which version a change was made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MadeFrom {
    /// It is new, and nothing may be there.
    Nothing,
    Version(String),
}

pub struct Read {
    pub json: Vec<u8>,
    /// None when there is no file, and this is what is used without one.
    pub version: Option<String>,
    /// Which backup was put back last.
    pub restored: Option<String>,
}

#[derive(Debug)]
pub struct Saved {
    pub version: String,
    /// What the checker says that is no error.
    pub findings: Vec<Finding>,
    /// Where the text is that was written by hand while this was saved, from the data folder down.
    pub copy: Option<String>,
    /// What is saved, when what was sent had names from before.
    pub renamed: Option<Vec<u8>>,
}

pub struct Listed {
    pub id: String,
    pub title: Option<String>,
    /// None when another program holds the file.
    pub version: Option<String>,
}

/// One of the user's own, as the studio draws and changes it.
pub struct Own {
    pub id: String,
    /// None when another program holds the file.
    pub version: Option<String>,
    /// None when it can't be used.
    pub doc: Option<Value>,
    /// What lies beside it, with the version of each.
    pub files: Vec<(String, String)>,
}

/// A file that a later version saved and this one can't read.
pub struct Later {
    /// Where it is, from the data folder down.
    pub file: String,
    /// Which version, when it says it.
    pub by: Option<String>,
}

pub struct Restored {
    /// Where everything is that was replaced, from the data folder down.
    pub before: String,
    pub backup: String,
    /// The packages the backup says there were.
    pub packages: Vec<Value>,
    /// What it says was sent to Themely.
    pub sent: Value,
}

pub struct Store {
    root: PathBuf,
    program: String,
    /// Held by every change, and by a restore for itself alone.
    changes: RwLock<()>,
    /// Held by everything that touches the files, and by a restore for itself alone.
    gate: RwLock<()>,
    /// Held while a backup is made or put back: one at a time.
    making: Mutex<()>,
    /// So many wait for that.
    waiting: AtomicUsize,
    locks: Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>,
    halfway: AtomicBool,
    health: Health,
    /// What the user should know, by what it is about.
    notes: Mutex<BTreeMap<&'static str, String>>,
    watch: Arc<Watch>,
    library: Mutex<library::Library>,
    /// Another word for each backup that was put back.
    restored: Mutex<Option<String>>,
    /// What a later version saved and this one can't read.
    later: Mutex<Vec<Doc>>,
    schedule: Mutex<schedule::Schedule>,
    /// What is wrong with those backups. Apart, since the other is held as long as one is made.
    trouble: Mutex<Option<Trouble>>,
}

/// A document with its bytes. None: another program holds it.
type Found = (Doc, Option<Vec<u8>>);
type Inside<'a> = RwLockReadGuard<'a, ()>;

/// How long a start waits for the mark of a restore that another program holds.
const MARK_PATIENCE: Duration = Duration::from_millis(if cfg!(test) { 200 } else { 10_000 });
/// The keys of the connections, sealed for this PC alone.
pub const SECRETS: &str = "state/secrets.json";
const CHECK_AGAIN: Duration = Duration::from_millis(300);
/// With so many locks those that nobody holds go.
const MOST_LOCKS: usize = 256;
/// Notes that the studio says already where they belong, in Data sources and in the Marketplace, and one that nobody has to do anything about.
const NOT_FOR_ALL: [&str; 3] = ["connections", "packages-unread", "history-rows"];
/// The settings the server last started with or saved, for when their own file can't be read.
const LAST_GOOD: &str = "state/last-good/settings.json";

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Store {
    /// Opens the data folder, whatever state it is in: finishes what was cut off, and puts aside what can't be used. When another
    /// version of the program had it, that waits for [`Store::settle`].
    pub fn open(root: &Path, program: &str) -> Self {
        let store = Self {
            root: root.to_path_buf(),
            program: program.to_string(),
            changes: RwLock::new(()),
            gate: RwLock::new(()),
            making: Mutex::default(),
            waiting: AtomicUsize::default(),
            locks: Mutex::default(),
            halfway: AtomicBool::default(),
            health: Health::default(),
            notes: Mutex::default(),
            watch: Arc::default(),
            library: Mutex::default(),
            restored: Mutex::default(),
            later: Mutex::default(),
            schedule: Mutex::default(),
            trouble: Mutex::default(),
        };
        let found = restore::finish(root, MARK_PATIENCE);
        *lock(&store.restored) = restore::last(root);
        if let Err(e) = sites::finish(root) {
            log::say(&format!("the sign-ins to sites aren't deleted yet: {e}"));
        }
        if !matches!(found, restore::Found::Halfway) {
            first::look(root);
        }
        if store.found(&found) && !store.is_new_program() {
            versions::settle(root, program, || {
                store.make_backup(Why::Update, None, || {})
            });
            // There is one for this at most: with one that can never be renamed, each start would push a good one out.
            if !versions::has_for_names(root) && old_names::any(root, &store.documents()) {
                match store.make_backup(Why::Update, None, || {}) {
                    Ok(_) => versions::made_for_names(root, program),
                    Err(why) => log::say(&format!("no backup: {why:?}")),
                }
            }
            store.look_through();
        }
        store
    }

    /// What came of a restore that was cut off. Unless it is still halfway the folder can be used, and is made ready for that. Before
    /// that nothing is made in it: a folder that is there is in the way of the one that is to come.
    fn found(&self, found: &restore::Found) -> bool {
        let halfway = matches!(found, restore::Found::Halfway);
        self.halfway.store(halfway, Ordering::SeqCst);
        self.note("restore", match found {
            restore::Found::Nothing => None,
            restore::Found::Undone => Some("Restoring a backup or resetting Sidegrid didn't finish. Everything is as it was before. You can try it again in Settings."),
            restore::Found::Halfway => Some("A backup is only partly restored, or not everything is reset yet, probably because another program is using a file. Close the programs that could have it open, and Sidegrid goes on by itself. Until then nothing can be saved."),
        });
        if halfway {
            return false;
        }
        for folder in ["mine", "state"] {
            // In a folder that can't be written to there is still something to read.
            if let Err(e) = std::fs::create_dir_all(self.root.join(folder)) {
                log::say(&format!("{folder} can't be made: {e}"));
            }
        }
        for doc in replaced::marked(&self.root) {
            let _ = replaced::recover(&self.root, &doc);
        }
        replaced::blank_all(&self.root);
        // A document that still waits needs what would be swept.
        if replaced::marked(&self.root).is_empty() {
            let folders = [
                ("mine", 3),
                ("state", 0),
                ("state/last-good", 0),
                ("state/replacing", 0),
                ("drafts", 2),
                ("packages/.sidegrid", 1),
                ("backups", 0),
                ("cache", 2),
            ];
            for (folder, deep) in folders {
                disk::sweep(&self.root, &self.root.join(folder), deep);
            }
        }
        true
    }

    /// Goes on with a restore that came to a stop halfway. Whether it was.
    pub fn go_on(&self) -> bool {
        if !self.halfway.load(Ordering::SeqCst) {
            return false;
        }
        let _change = self.changes.write().unwrap_or_else(PoisonError::into_inner);
        let _alone = self.gate.write().unwrap_or_else(PoisonError::into_inner);
        if self.found(&restore::finish(&self.root, Duration::ZERO)) {
            self.look_through();
            self.has_restored();
        }
        true
    }

    fn is_new_program(&self) -> bool {
        versions::before(&self.root, &self.program).is_some()
    }

    /// Makes the backup between two versions, before the new one changes anything. `ready` is called as soon as nothing can be
    /// changed any more, and from then on everything can be read. Saving goes on once the documents are in the backup.
    pub fn settle(&self, ready: impl FnOnce()) {
        let _one = self.my_turn();
        let alone = self.changes.write().unwrap_or_else(PoisonError::into_inner);
        let is_due = !self.halfway.load(Ordering::SeqCst) && self.is_new_program();
        // By its old names a document can't be read, so nobody does before it has the new ones.
        let mut ready = Some(ready);
        if !(is_due && old_names::any(&self.root, &self.documents())) {
            ready.take().into_iter().for_each(|ready| ready());
        }
        if is_due {
            let make = || self.make_backup(Why::Update, None, || drop(alone));
            versions::settle(&self.root, &self.program, make);
            let _alone = self.gate.write().unwrap_or_else(PoisonError::into_inner);
            self.look_through();
        }
        ready.into_iter().for_each(|ready| ready());
    }

    /// All the documents can be others now. A change that was made to one before that isn't for it any more. For whoever has the gate for
    /// itself.
    fn has_restored(&self) {
        let last = restore::last(&self.root);
        *lock(&self.restored) = last.or_else(|| Some(clock::millis().to_string()));
        let _ = first::is_over(&self.root);
        self.watch.restored();
    }

    /// Which backup was put back last.
    pub fn restored(&self) -> Option<String> {
        lock(&self.restored).clone()
    }

    /// Makes one. When nobody asked for it, the oldest of those goes. `keep` is one that stays.
    fn make_backup(
        &self,
        why: Why,
        keep: Option<&str>,
        have_documents: impl FnOnce(),
    ) -> Result<Made, Refused> {
        let made = self.pack(why, None, have_documents)?;
        if why.is_automatic() && made.has_all_read() {
            backup::prune(&self.root, keep);
        }
        Ok(made)
    }

    fn pack(
        &self,
        why: Why,
        instead: Option<Instead>,
        have_documents: impl FnOnce(),
    ) -> Result<Made, Refused> {
        let read = |doc: &Doc| {
            let _inside = self.enter();
            let own = self.own(doc);
            let _own = lock(&own);
            self.bytes(doc)
        };
        let pace = match why {
            Why::Schedule => Pace::making_way(&self.waiting),
            _ => Pace::default(),
        };
        backup::make(&self.root, why, instead, &read, have_documents, &pace)
    }

    /// The turn to make a backup or put one back, for somebody who waits for it: one on a schedule hurries up then.
    fn my_turn(&self) -> MutexGuard<'_, ()> {
        self.waiting.fetch_add(1, Ordering::SeqCst);
        let turn = lock(&self.making);
        self.waiting.fetch_sub(1, Ordering::SeqCst);
        turn
    }

    /// Says something in the status, or stops saying it.
    pub fn note(&self, about: &'static str, say: Option<&str>) {
        let mut notes = lock(&self.notes);
        match say {
            Some(say) => notes.insert(about, say.to_string()),
            None => notes.remove(about),
        };
    }

    pub fn notes(&self) -> Vec<String> {
        lock(&self.notes).values().cloned().collect()
    }

    /// Those that the user should hear of wherever they are.
    pub fn notes_for_all(&self) -> Vec<String> {
        let notes = lock(&self.notes);
        let rest = notes
            .iter()
            .filter(|(about, _)| !NOT_FOR_ALL.contains(about));
        rest.map(|(_, say)| say.clone()).collect()
    }

    /// Puts a file aside that can't be used, with why. Of those that were put aside before, only the last ones stay: so many in all.
    pub fn put_aside(&self, file: &Path, why: &str, last: usize) -> std::io::Result<()> {
        aside::put(&self.root, file, file, why)?;
        aside::keep_last(&self.root, file, last);
        Ok(())
    }

    /// Takes away what was put aside of this file, by its path from the data folder down.
    pub fn drop_aside(&self, file: &str) -> Result<(), Refused> {
        let _inside = self.enter_to_change()?;
        aside::keep_last(&self.root, &self.root.join(file), 0);
        Ok(())
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn enter(&self) -> Inside<'_> {
        self.gate.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn enter_to_change(&self) -> Result<(Inside<'_>, Inside<'_>), Refused> {
        let change = self.changes.read().unwrap_or_else(PoisonError::into_inner);
        self.can_change().map(|()| (change, self.enter()))
    }

    fn change_alone(&self) -> Result<RwLockWriteGuard<'_, ()>, Refused> {
        let alone = self.changes.write().unwrap_or_else(PoisonError::into_inner);
        self.can_change().map(|()| alone)
    }

    fn can_change(&self) -> Result<(), Refused> {
        if self.halfway.load(Ordering::SeqCst) {
            return Err(Refused::Halfway);
        }
        Ok(())
    }

    /// One change at a time to each document.
    fn own(&self, doc: &Doc) -> Arc<Mutex<()>> {
        let mut locks = lock(&self.locks);
        if locks.len() >= MOST_LOCKS {
            // Nobody has one but this map, and nobody can get one meanwhile.
            locks.retain(|_, own| Arc::strong_count(own) > 1);
        }
        Arc::clone(locks.entry(doc.file(&self.root)).or_default())
    }

    /// Its file as it is now, unless a link leads to it. One that a write left without a file gets it back first, or is busy: it is never
    /// taken for one that isn't there. Neither is one that a restore has moved and not brought yet.
    fn bytes(&self, doc: &Doc) -> Result<Option<Vec<u8>>, Refused> {
        let read = || disk::read(&self.root, &doc.file(&self.root)).map_err(|e| disk::refused(&e));
        let mut found = read()?;
        if found.is_none() {
            replaced::recover(&self.root, doc)?;
            found = read()?;
        }
        if found.is_none() && self.halfway.load(Ordering::SeqCst) {
            return Err(Refused::Halfway);
        }
        Ok(found)
    }

    /// Why something outside of this couldn't be done: Windows says "in use" also of a folder that can never be written to.
    pub fn why(&self, e: &std::io::Error) -> Refused {
        self.health.why(&self.root, disk::refused(e))
    }

    /// Does something that changes the folder, and says why when it can't be done.
    fn change<T>(&self, change: impl FnOnce() -> Result<T, Refused>) -> Result<T, Refused> {
        change().map_err(|why| self.health.why(&self.root, why))
    }

    /// Every document there is of a kind, by the names in its folder.
    fn all(&self, kind: Kind) -> Result<Vec<Doc>, Refused> {
        if !kind.many() {
            return Ok(Doc::new(kind, None).into_iter().collect());
        }
        let folder = self.root.join("mine").join(kind.word());
        let end = if kind.is_item() { "" } else { ".json" };
        kind::listed(&self.root, &folder, kind, end).map_err(|e| disk::refused(&e))
    }

    /// At the start: what cannot be used makes room for what is used without it. What another program holds is left where it is.
    fn look_through(&self) {
        let all = self.documents();
        let left = old_names::rename_all(&self.root, &all);
        let of_later = |doc: &&Doc| self.is_of_later(doc).is_some();
        *lock(&self.later) = all.iter().filter(of_later).cloned().collect();
        let usual = all.iter().filter(|doc| !left.contains(doc));
        usual.for_each(|doc| self.look_at(doc));
    }

    /// What a later version saved and this one can't read, as it was found at the start or after a backup was put back.
    pub fn later(&self) -> Vec<Later> {
        let _inside = self.enter();
        let found = lock(&self.later).clone();
        found
            .iter()
            .filter_map(|doc| self.is_of_later(doc))
            .collect()
    }

    fn is_of_later(&self, doc: &Doc) -> Option<Later> {
        let file = doc.file(&self.root);
        let bytes = disk::read(&self.root, &file).ok()??;
        text::usable(&bytes, doc.format()).err()?;
        let doc: Option<Value> = text::is_later(&bytes, doc.format())
            .then(|| serde_json::from_slice(text::without_mark(&bytes)).ok())?;
        Some(Later {
            file: aside::within(&self.root, &file),
            by: saved_by_later(&doc?),
        })
    }

    fn documents(&self) -> Vec<Doc> {
        let all = Kind::ALL.into_iter().flat_map(|k| self.all(k));
        all.flatten().collect()
    }

    /// The same for one document. For whoever is the only one on the folder.
    pub fn look_at(&self, doc: &Doc) {
        let whole = doc.whole(&self.root);
        let bytes = match self.bytes(doc) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return,
            Err(why) => {
                log::say(&format!("{} is left as it is: {why:?}", whole.display()));
                return;
            }
        };
        match text::usable(&bytes, doc.format()) {
            Ok(_) if doc.kind == Kind::Settings => self.keep_good(&bytes),
            Ok(_) => {}
            Err(why) if text::is_later(&bytes, doc.format()) => {
                log::say(&format!("{} is left as it is: {why}", whole.display()));
            }
            Err(why) => {
                if let Err(e) = aside::put(&self.root, &whole, &whole, &why) {
                    log::say(&format!("{} cannot be put aside: {e}", whole.display()));
                } else if doc.kind == Kind::Settings
                    && let Some(rest) = settings::without_address(&bytes)
                {
                    // The rest of them goes on.
                    if let Err(e) = disk::write(&self.root, &whole, &tree::saved(&rest)) {
                        log::say(&format!("the settings are not written again: {e}"));
                    }
                    self.keep_good(&rest);
                }
            }
        }
    }

    fn without_file(&self, doc: &Doc) -> Option<Value> {
        match doc.kind {
            Kind::Settings => Some(settings::without_file(&self.root)),
            _ => doc.default(),
        }
    }

    fn keep_good(&self, settings: &[u8]) {
        let file = self.root.join(LAST_GOOD);
        if !matches!(disk::read(&self.root, &file), Ok(Some(kept)) if kept == settings) {
            let _ = disk::write(&self.root, &file, settings);
        }
    }

    /// Takes away what has been thrown away, left or replaced for 30 days.
    pub fn clear(&self) {
        let Ok(_inside) = self.enter_to_change() else {
            return;
        };
        let root = &self.root;
        let all = [
            trash::all(root),
            drafts::all(root),
            aside::restored(root),
            replaced::all_by_hand(root),
        ];
        for path in days::over(root, all.concat()) {
            if let Err(e) = disk::remove(root, &path) {
                log::say(&format!("{} is not taken away: {e}", path.display()));
            }
        }
    }

    pub fn aside(&self) -> Vec<Aside> {
        aside::all(&self.root)
    }

    pub fn state(&self) -> WireDataState {
        self.health.state(&self.root)
    }

    pub fn read(&self, doc: &Doc) -> Result<Read, Refused> {
        let _inside = self.enter();
        let restored = self.restored();
        // Not between the two moves of a write.
        let bytes = {
            let own = self.own(doc);
            let _own = lock(&own);
            self.bytes(doc)?
        };
        let Some(bytes) = bytes else {
            let default = self.without_file(doc).ok_or(Refused::Missing)?;
            return Ok(Read {
                json: default.to_string().into_bytes(),
                version: None,
                restored,
            });
        };
        let version = disk::version(&bytes);
        let mut found = text::usable(&bytes, doc.format())
            .map_err(|why| cannot_use(&self.root, doc, &bytes, why))?;
        let json = if doc.kind == Kind::Connections {
            hide_secrets(&mut found, &self.root);
            found.to_string().into_bytes()
        } else {
            bytes
        };
        Ok(Read {
            json,
            version: Some(version),
            restored,
        })
    }

    pub fn list(&self, kind: Kind) -> Result<Vec<Listed>, Refused> {
        let _inside = self.enter();
        let one = |(doc, bytes): Found| {
            let found = bytes.as_ref().map(|b| text::usable(b, doc.format()));
            let title = found
                .and_then(Result::ok)
                .and_then(|d| d.get("title")?.as_str().map(str::to_string));
            Listed {
                id: doc.id().to_string(),
                title,
                version: bytes.as_deref().map(disk::version),
            }
        };
        Ok(self.each(kind)?.into_iter().map(one).collect())
    }

    /// The same with what is in them and beside them, for the kinds that have a folder each.
    pub fn whole(&self, kind: Kind) -> Result<Vec<Own>, Refused> {
        let _inside = self.enter();
        let one = |(doc, bytes): Found| {
            let beside = beside::all(&self.root, &doc.whole(&self.root), kind);
            let beside = beside.map_err(|e| disk::refused(&e))?.into_iter();
            Ok(Own {
                id: doc.id().to_string(),
                version: bytes.as_deref().map(disk::version),
                doc: bytes.and_then(|b| text::usable(&b, doc.format()).ok()),
                files: beside.map(|one| (one.name, one.version)).collect(),
            })
        };
        self.each(kind)?.into_iter().map(one).collect()
    }

    /// Every document of a kind.
    fn each(&self, kind: Kind) -> Result<Vec<Found>, Refused> {
        let mut each = Vec::new();
        let mut docs = self.all(kind)?;
        for doc in replaced::marked(&self.root) {
            if doc.kind == kind && !docs.contains(&doc) {
                docs.push(doc);
            }
        }
        for doc in docs {
            let own = self.own(&doc);
            let bytes = {
                let _own = lock(&own);
                self.bytes(&doc)
            };
            let bytes = match bytes {
                Ok(Some(bytes)) => Some(bytes),
                Ok(None) | Err(Refused::Link) => continue,
                Err(Refused::Busy) => None,
                Err(why) => return Err(why),
            };
            each.push((doc, bytes));
        }
        Ok(each)
    }

    /// The file as it is now, when it is the one the change was made from.
    fn same(&self, doc: &Doc, from: &MadeFrom) -> Result<Option<Vec<u8>>, Refused> {
        let now = self.bytes(doc)?;
        let version = now.as_deref().map(disk::version);
        let same = match from {
            MadeFrom::Nothing => version.is_none(),
            MadeFrom::Version(from) => version.as_ref() == Some(from),
        };
        if same {
            Ok(now)
        } else {
            Err(Refused::Stale(version))
        }
    }

    /// Looks at the files while no restore moves them.
    pub fn within<T>(&self, look: impl FnOnce(&Path) -> T) -> T {
        let _inside = self.enter();
        look(&self.root)
    }

    /// Does something while nobody else reads or writes a file of the folder. It has to be short: every display waits for it.
    pub fn alone<T>(&self, work: impl FnOnce(&Path) -> Result<T, Refused>) -> Result<T, Refused> {
        let _change = self.changes.read().unwrap_or_else(PoisonError::into_inner);
        self.can_change()?;
        let _alone = self.gate.write().unwrap_or_else(PoisonError::into_inner);
        self.change(|| work(&self.root))
    }

    /// One of the server's own files in `state/`, which nobody else writes. None when there is none.
    pub fn own_file(&self, name: &str) -> Result<Option<Vec<u8>>, Refused> {
        let _inside = self.enter();
        let file = self.root.join("state").join(name);
        disk::read(&self.root, &file).map_err(|e| disk::refused(&e))
    }

    pub fn write_own_file(&self, name: &str, bytes: &[u8]) -> Result<(), Refused> {
        let _inside = self.enter_to_change()?;
        let file = self.root.join("state").join(name);
        self.change(|| disk::write(&self.root, &file, bytes).map_err(|e| disk::refused(&e)))
    }

    pub fn remove_own_file(&self, name: &str) -> Result<(), Refused> {
        let _inside = self.enter_to_change()?;
        let file = self.root.join("state").join(name);
        self.change(|| disk::remove(&self.root, &file).map_err(|e| disk::refused(&e)))
    }

    /// Writes the document.
    pub fn write(&self, doc: &Doc, json: &[u8], from: &MadeFrom) -> Result<Saved, Refused> {
        self.write_knowing(doc, json, from, None)
    }

    /// The same for a page, which says which backup it knows was put back last, or an empty word. A change that was made before another one
    /// was isn't for what is there now, also when that is the same version again.
    pub fn write_knowing(
        &self,
        doc: &Doc,
        json: &[u8],
        from: &MadeFrom,
        knows: Option<&str>,
    ) -> Result<Saved, Refused> {
        let _inside = self.enter_to_change()?;
        if self.is_before(knows) {
            let now = self.bytes(doc)?;
            return Err(Refused::Stale(now.as_deref().map(disk::version)));
        }
        self.change(|| self.save(doc, json, from, None))
    }

    /// Whether whoever knows this one last doesn't know the one that was put back since.
    fn is_before(&self, knows: Option<&str>) -> bool {
        knows.is_some_and(|knows| self.restored().is_some_and(|restored| restored != knows))
    }

    /// Changes a document as it is now. What was wrong with it before is no reason to leave it as it is: a display can be sent away
    /// also when another one shows a screen that is gone.
    pub fn amend(&self, doc: &Doc, change: &dyn Fn(&mut Value)) -> Result<Saved, Refused> {
        let _inside = self.enter_to_change()?;
        let mut tries = 0;
        loop {
            tries += 1;
            let bytes = {
                let own = self.own(doc);
                let _own = lock(&own);
                self.bytes(doc)?
            };
            let (old, from) = match &bytes {
                Some(bytes) => {
                    let version = disk::version(bytes);
                    let old = text::usable(bytes, doc.format())
                        .map_err(|why| cannot_use(&self.root, doc, bytes, why))?;
                    (old, MadeFrom::Version(version))
                }
                None => (
                    self.without_file(doc).ok_or(Refused::Missing)?,
                    MadeFrom::Nothing,
                ),
            };
            let mut new = old.clone();
            change(&mut new);
            let json = new.to_string();
            match self.change(|| self.save(doc, json.as_bytes(), &from, Some(&old))) {
                Err(Refused::Stale(_)) if tries < 3 => {}
                done => return done,
            }
        }
    }

    /// `old_doc`: what is wrong in this too stops nothing. With it, it is the server itself that changes the document.
    fn save(
        &self,
        doc: &Doc,
        json: &[u8],
        from: &MadeFrom,
        old_doc: Option<&Value>,
    ) -> Result<Saved, Refused> {
        let own = self.own(doc);
        let _own = lock(&own);
        let old = self.same(doc, from)?;
        // Whatever this version makes of it, there was more in it.
        if let Some(old) = &old
            && let Err(why) = text::usable(old, doc.format())
            && text::is_later(old, doc.format())
        {
            return Err(cannot_use(&self.root, doc, old, why));
        }
        if old.is_none() && doc.is_of_no_theme(&self.root) {
            return Err(Refused::NoTheme);
        }
        // What a page kept in its browser since before an update is saved too.
        let is_kept = doc.kind.many() || matches!(doc.kind, Kind::Scenes | Kind::Settings);
        let renamed = is_kept.then(|| old_names::renamed(&self.root, doc.kind, json));
        let renamed = renamed.flatten();
        let json = renamed.as_deref().unwrap_or(json);
        let known = if doc.kind == Kind::Displays && old_doc.is_none() {
            keys::only_known(&parsed(json)?, old.as_deref()).map(|known| known.to_string())
        } else {
            None
        };
        let json = known.as_ref().map_or(json, String::as_bytes);
        let (json, kept) = self.with_kept(doc, json, old.as_deref())?;
        let findings = self.check(doc, &json, &kept, old_doc)?;

        let tidied = tree::saved(&json);
        let version = disk::version(&tidied);
        let mut saved = Saved {
            version,
            findings,
            copy: None,
            renamed: renamed.is_some().then(|| tidied.clone()),
        };
        if old.as_ref() == Some(&tidied) {
            return Ok(saved);
        }
        let (root, file) = (&self.root, doc.file(&self.root));
        let new = disk::make_new(root, &file, &tidied).map_err(|e| disk::refused(&e))?;
        let replaced = replaced::put(root, doc, &new, from)?;
        let broken = old.and_then(|old| text::usable(&old, doc.format()).err());
        if let Some(old) = replaced.path {
            if replaced.by_hand {
                saved.copy = Some(aside::within(root, &old));
            } else if let Some(why) = broken
                && let Err(e) = aside::put(root, &old, &file, &why)
            {
                log::say(&format!("{} stays there: {e}", old.display()));
            }
        }
        if doc.kind == Kind::Settings {
            self.keep_good(&tidied);
        }
        self.watch.saved_one(doc, &saved.version);
        Ok(saved)
    }

    /// The document with what it says is kept, from the file as it is now, and where that is.
    fn with_kept<'a>(
        &self,
        doc: &Doc,
        json: &'a [u8],
        old: Option<&[u8]>,
    ) -> Result<(Cow<'a, [u8]>, Vec<String>), Refused> {
        if doc.kind != Kind::Connections {
            return Ok((Cow::Borrowed(json), Vec::new()));
        }
        let mut new = parsed(json)?;
        let old = old.and_then(|old| text::usable(old, doc.format()).ok());
        let kept = keep_secrets(&mut new, &old.unwrap_or_default()).map_err(Refused::Unusable)?;
        if kept.is_empty() {
            return Ok((Cow::Borrowed(json), kept));
        }
        Ok((Cow::Owned(new.to_string().into_bytes()), kept))
    }

    /// What the checker says about a document that has no errors.
    /// `kept` are places that hold what is on the disk already: what is wrong there is told, and stops nothing.
    fn check(
        &self,
        doc: &Doc,
        json: &[u8],
        kept: &[String],
        old: Option<&Value>,
    ) -> Result<Vec<Finding>, Refused> {
        let new = parsed(json)?;
        let known = old.map(|old| check_document(&self.root, doc.place(), old));
        let known = known.unwrap_or_default();
        let is_wrong = |f: &Finding| f.level == Level::Error;
        let look = || {
            let mut findings = check_document(&self.root, doc.place(), &new);
            // Each counts once, wherever in its list it is now: taking one away moves those after it.
            let mut known: Vec<_> = known
                .iter()
                .map(|k| (unnumbered(&k.at), &k.problem))
                .collect();
            let mut is_known = |f: &Finding| {
                let own = (unnumbered(&f.at), &f.problem);
                let found = known.iter().position(|k| *k == own);
                found.map(|i| known.swap_remove(i)).is_some()
            };
            let stays = |f: &&mut Finding| kept.contains(&f.at) || is_known(f);
            for finding in findings.iter_mut().filter(stays) {
                finding.level = Level::Warning;
            }
            findings
        };
        let mut findings = look();
        if findings
            .iter()
            .any(|f| is_wrong(f) && f.rule == Rule::Names)
        {
            // What it names can be on its way: another document is being saved.
            std::thread::sleep(CHECK_AGAIN);
            findings = look();
        }
        if findings.iter().any(is_wrong) {
            return Err(Refused::Wrong(findings));
        }
        Ok(findings)
    }

    /// What the checker says about a document, were it saved now.
    pub fn look(&self, doc: &Doc, json: &[u8]) -> Result<Vec<Finding>, Refused> {
        let _inside = self.enter();
        let new = parsed(json)?;
        let twice = std::str::from_utf8(json).ok().and_then(written_twice);
        let mut findings = check_document(&self.root, doc.place(), &new);
        findings.extend(twice);
        Ok(findings)
    }

    /// Throws a screen, a widget or a theme away, or what the user changed about a theme. It can be taken back out of `state/trash/` for 30 days.
    /// Gives what it goes by there.
    pub fn delete(&self, doc: &Doc, from: &MadeFrom) -> Result<String, Refused> {
        let _inside = self.enter_to_change()?;
        let own = self.own(doc);
        let _own = lock(&own);
        if !doc.kind.many() || self.same(doc, from)?.is_none() {
            return Err(Refused::Missing);
        }
        let folder = self.change(|| trash::put(&self.root, doc).map_err(|e| disk::refused(&e)))?;
        if let Some(changes) = doc.changes() {
            // One that is saved just now is there before this goes on, and after it there is no theme to save any for.
            let own = self.own(&changes);
            let _own = lock(&own);
            if !disk::is_missing(&changes.file(&self.root)) {
                match trash::put_in(&self.root, &folder, &changes) {
                    Ok(()) => self.watch.gone(&changes),
                    // They are where they were, and hold again when the theme is put back.
                    Err(e) => log::say(&format!("the changes to a deleted theme stay: {e}")),
                }
            }
        }
        // Who had something isn't at the start any more, also when it was the last one.
        let _ = first::is_over(&self.root);
        self.watch.gone(doc);
        let entry = folder.file_name().unwrap_or_default();
        Ok(entry.to_string_lossy().into_owned())
    }

    /// Whether the studio begins with the first start. Whoever has a screen is through, also when the PC was turned off in the middle.
    pub fn is_first_start(&self) -> Result<bool, Refused> {
        Ok(first::is_to_come(&self.root) && self.list(Kind::Screens)?.is_empty())
    }

    pub fn first_start_is_over(&self) -> Result<(), Refused> {
        self.change(|| first::is_over(&self.root).map_err(|e| disk::refused(&e)))
    }

    /// Keeps a picture beside a screen, and gives the name the screen calls it by. The same picture twice is one file.
    pub fn picture(&self, screen: &Doc, bytes: &[u8]) -> Result<String, Refused> {
        let _inside = self.enter_to_change()?;
        let own = self.own(screen);
        let _own = lock(&own);
        self.bytes(screen)?.ok_or(Refused::Missing)?;
        let extension = picture::extension(bytes).ok_or_else(|| {
            Refused::Unusable("this is no picture: it can be png, jpg or webp".into())
        })?;
        let name = format!("files/{}.{extension}", disk::version(bytes));
        let file = screen.whole(&self.root).join(&name);
        if !file.is_file() {
            self.change(|| disk::write(&self.root, &file, bytes).map_err(|e| disk::refused(&e)))?;
        }
        Ok(name)
    }

    /// Puts beside one of the user's own themes what an agent has to know that writes it. Gives its folder, and where what somebody else
    /// wrote in its place is now.
    pub fn guide(&self, theme: &Doc) -> Result<(PathBuf, Option<PathBuf>), Refused> {
        let _inside = self.enter_to_change()?;
        let own = self.own(theme);
        let _own = lock(&own);
        if theme.kind != Kind::Themes {
            return Err(Refused::Missing);
        }
        self.bytes(theme)?.ok_or(Refused::Missing)?;
        let folder = theme.whole(&self.root);
        let file = folder.join("AGENTS.md");
        let guide = signed(&guide_for_own_theme(theme.id()));
        let aside = self.change(|| {
            let put = || {
                let is_other = disk::read(&self.root, &file)?.is_some_and(|old| !is_signed(&old));
                let why = "It was where the guide for an agent goes.";
                let aside = is_other.then(|| aside::put(&self.root, &file, &file, why));
                let aside = aside.transpose()?;
                disk::write(&self.root, &file, guide.as_bytes())?;
                Ok(aside)
            };
            put().map_err(|e| disk::refused(&e))
        })?;
        Ok((folder, aside))
    }

    pub fn draft(&self, doc: &Doc) -> Result<Vec<u8>, Refused> {
        let _inside = self.enter();
        drafts::read(&self.root, doc)
    }

    pub fn keep_draft(&self, doc: &Doc, json: &[u8]) -> Result<(), Refused> {
        let _inside = self.enter_to_change()?;
        self.change(|| {
            match drafts::read(&self.root, doc) {
                Ok(old) if old_names::is_draft_of_later(doc.kind, &old) => {
                    let file = drafts::file(&self.root, doc);
                    return Err(of_later(
                        &self.root,
                        "work that isn't finished",
                        &file,
                        &old,
                    ));
                }
                Ok(_) | Err(Refused::Missing) => {}
                Err(why) => return Err(why),
            }
            drafts::write(&self.root, doc, &tree::saved(json))
        })
    }

    pub fn drop_draft(&self, doc: &Doc) -> Result<(), Refused> {
        let _inside = self.enter_to_change()?;
        self.change(|| drafts::remove(&self.root, doc))
    }

    /// The backups there are, the newest first, and how much there is now of what one has.
    pub fn backups(&self) -> Result<(Vec<Backup>, Option<Counts>), Refused> {
        let _inside = self.enter();
        Ok((inside::all(&self.root)?, inside::now(&self.root)))
    }

    /// The file of a backup, open to be read, and how long it is.
    pub fn backup_file(&self, name: &str) -> Result<(File, u64), Refused> {
        let file = backup::find(&self.root, name)?;
        let open = File::open(file).and_then(|file| Ok((file.metadata()?.len(), file)));
        let (bytes, file) = open.map_err(|e| disk::refused(&e))?;
        Ok((file, bytes))
    }

    pub fn delete_backup(&self, name: &str) -> Result<(), Refused> {
        let _one = self.my_turn();
        self.change(|| backup::delete(&self.root, name))
    }

    /// Takes in a backup from a file, and gives what it is called here. Nothing is put back by that.
    pub fn take_in_backup(&self, from: impl std::io::Read) -> Result<String, Refused> {
        self.can_change()?;
        self.change(|| brought::take_in(&self.root, from))
    }

    /// Whoever saves meanwhile doesn't wait for it.
    pub fn back_up(&self) -> Result<Made, Refused> {
        let _one = self.my_turn();
        self.can_change()?;
        self.change(|| self.make_backup(Why::You, None, || {}))
    }

    /// The one without which no other version is put in the place of this one. That version makes another when it starts, with what was
    /// saved until then, and takes this one away.
    pub fn back_up_before_update(&self) -> Result<Made, Refused> {
        let _one = self.my_turn();
        self.can_change()?;
        let made = self.change(|| self.make_backup(Why::Update, None, || {}))?;
        versions::is_leaving(&self.root, &self.program, &made.name);
        Ok(made)
    }

    /// Puts a backup in the place of everything the user has, after making a backup of that. When the backup doesn't have all there
    /// was, it only goes on with `accept`. The keys are in no backup and stay as they are, so they alone are nothing to ask about. What
    /// is allowed on this PC stays too, and who gets in when the backup came from a file.
    pub fn restore(&self, name: &str, accept: bool) -> Result<Restored, Refused> {
        let _one = self.my_turn();
        self.can_change()?;
        let file = backup::find(&self.root, name)?;
        let About {
            left,
            packages,
            sent,
        } = self.change(|| restore::unpack(&self.root, &file))?;
        if !accept && left.iter().any(|left| left != SECRETS) {
            restore::forget(&self.root);
            return Err(Refused::LeavesOut(left));
        }
        let forget = |_: &Refused| restore::forget(&self.root);
        // What is saved from here on is not in this one. The restore puts it aside with the rest.
        let made = self.pack(Why::Restore, None, || {}).inspect_err(forget)?;
        // Everything is as it was, so it is of no use, and the others stay.
        let undo = || _ = backup::delete(&self.root, &made.name);
        let forget = |why: &Refused| {
            forget(why);
            undo();
        };
        let _change = self.change_alone().inspect_err(forget)?;
        let _alone = self.gate.write().unwrap_or_else(PoisonError::into_inner);
        for doc in replaced::marked(&self.root) {
            replaced::recover(&self.root, &doc).inspect_err(forget)?;
        }
        let is_from_file = backup::why(name) == Why::File;
        keys::keep(&self.root, is_from_file).inspect_err(forget)?;
        brought::settle(&self.root, is_from_file).inspect_err(forget)?;
        sent::all_replaced(&self.root).inspect_err(forget)?;
        let before = restore::swap(&self.root, false).map_err(|stopped| {
            self.halfway.store(stopped.halfway, Ordering::SeqCst);
            if stopped.halfway {
                return Refused::Halfway;
            }
            undo();
            stopped.why
        })?;
        if made.has_all_read() {
            backup::prune(&self.root, Some(name));
        }
        self.look_through();
        self.note("restore", None);
        self.has_restored();
        Ok(Restored {
            before,
            backup: made.name,
            packages,
            sent,
        })
    }
}

/// Before the version of what is over it, in the last line of a guide: so it is known again, also an older one, unless somebody wrote in it.
const SIGNED: &str = "\n<!-- Written by Sidegrid: ";

fn signed(guide: &str) -> String {
    let version = disk::version(guide.as_bytes());
    format!("{guide}{SIGNED}{version} -->\n")
}

fn is_signed(file: &[u8]) -> bool {
    let text = std::str::from_utf8(file).unwrap_or_default();
    text.rsplit_once(SIGNED)
        .is_some_and(|(guide, _)| signed(guide) == text)
}

/// A place in a document without the numbers in its lists.
fn unnumbered(at: &str) -> String {
    at.split('[')
        .map(|part| part.trim_start_matches(|c: char| c.is_ascii_digit()))
        .collect::<Vec<_>>()
        .join("[")
}

fn parsed(json: &[u8]) -> Result<Value, Refused> {
    serde_json::from_slice(json)
        .map_err(|e| Refused::Unusable(format!("this is not valid JSON: {e}")))
}
