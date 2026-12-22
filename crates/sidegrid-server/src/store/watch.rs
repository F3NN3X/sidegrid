//! Which files of the data folder are others than they were, whoever changed them: the studio, an editor, or an install.
//!
//! What the server saves is told at once. The rest is found by a look at the folder, twice a second at the documents and every few
//! seconds at what lies beside them, and told when it is the same at two looks: an editor empties a file before it fills it, or takes
//! it away before it puts the new one there. Nobody looks as long as nobody listens.
use super::{Doc, Kind, Store, beside, disk, lock};
use sidegrid_formats::installed;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::watch;

pub const EVERY: Duration = Duration::from_millis(500);
/// How often the files beside the documents are looked at: there can be thousands, and each look costs as many.
const BESIDE_EVERY: Duration = Duration::from_secs(5);
/// What a package that is installed is called among the kinds.
const PACKAGES: &str = "packages";

/// A file as it is told of: its kind, its id, and its name beside the document. Empty when there is none.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Name {
    pub kind: &'static str,
    pub id: String,
    pub file: String,
}

impl Name {
    fn of(doc: &Doc) -> Self {
        Self {
            kind: doc.kind.word(),
            id: doc.id().to_string(),
            file: String::new(),
        }
    }

    fn beside(doc: &Doc, file: String) -> Self {
        Self {
            file,
            ..Self::of(doc)
        }
    }
}

/// What one look finds of a file.
struct Now {
    /// Another one when the file is, without a look into it.
    mark: String,
    /// None: it has to be read for that.
    version: Option<String>,
    doc: Option<Doc>,
}

#[derive(Default)]
struct Seen {
    mark: Option<String>,
    /// None: it is gone.
    version: Option<String>,
    /// When it was last another one.
    turn: u64,
    /// What the last look found, when that was something new.
    waits: Option<Option<String>>,
}

#[derive(Default)]
struct Files {
    /// Whether it is known how all of them are.
    is_on: bool,
    /// Goes up with every change.
    turn: u64,
    all: BTreeMap<Name, Seen>,
}

impl Files {
    fn say(&mut self, name: Name, version: Option<String>) {
        let seen = self.all.entry(name).or_default();
        if seen.version != version {
            self.turn += 1;
            seen.turn = self.turn;
            seen.version = version;
        }
        seen.waits = None;
    }
}

pub struct Watch {
    files: Mutex<Files>,
    /// Held for a look: one at a time. When the files beside the documents were last looked at.
    looks: Mutex<Option<Instant>>,
    turns: watch::Sender<u64>,
    /// Goes up with every backup that is put back.
    restores: watch::Sender<u64>,
}

impl Default for Watch {
    fn default() -> Self {
        Self {
            files: Mutex::default(),
            looks: Mutex::default(),
            turns: watch::Sender::new(0),
            restores: watch::Sender::new(0),
        }
    }
}

/// One that is told of every change from now on.
pub struct Hears {
    watch: Arc<Watch>,
    turns: watch::Receiver<u64>,
    restores: watch::Receiver<u64>,
    told: u64,
    pub has_news: bool,
}

impl Hears {
    /// Waits until there is something new.
    pub async fn news(&mut self) {
        if self.has_news || self.turns.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
        self.has_news = true;
    }

    /// Whether a backup was put back since this was last asked.
    pub fn was_restored(&mut self) -> bool {
        let is_new = self.restores.has_changed().unwrap_or(false);
        self.restores.mark_unchanged();
        is_new
    }

    /// What is another one since this was last asked, each once and as it is now. Without a version it is gone.
    pub fn changed(&mut self) -> Vec<(Name, Option<String>)> {
        self.has_news = false;
        let files = lock(&self.watch.files);
        let since = std::mem::replace(&mut self.told, files.turn);
        let new = files.all.iter().filter(|(_, seen)| seen.turn > since);
        new.map(|(name, seen)| (name.clone(), seen.version.clone()))
            .collect()
    }
}

impl Watch {
    /// The server did this itself.
    fn saved(&self, change: impl FnOnce(&mut Files)) {
        let mut files = lock(&self.files);
        // Whoever comes next finds it as it is.
        if files.is_on {
            let before = files.turn;
            change(&mut files);
            if files.turn != before {
                self.turns.send_replace(files.turn);
            }
        }
    }

    pub fn restored(&self) {
        self.restores.send_modify(|count| *count += 1);
        // Whoever listens is told now, and of the files once somebody looked.
        self.turns.send_modify(|_| {});
    }

    pub fn saved_one(&self, doc: &Doc, version: &str) {
        self.saved(|files| files.say(Name::of(doc), Some(version.to_string())));
    }

    /// The same for one that is new with all that lies beside it.
    pub fn saved_whole(&self, root: &Path, doc: &Doc, version: &str) {
        let all = beside::all(root, &doc.whole(root), doc.kind).unwrap_or_default();
        self.saved(|files| {
            files.say(Name::of(doc), Some(version.to_string()));
            for one in all {
                files.say(Name::beside(doc, one.name), Some(one.version));
            }
        });
    }

    /// It was thrown away, with all that lay beside it.
    pub fn gone(&self, doc: &Doc) {
        let own = Name::of(doc);
        self.saved(|files| {
            let is_its = |name: &&Name| name.kind == own.kind && name.id == own.id;
            let all: Vec<_> = files.all.keys().filter(is_its).cloned().collect();
            all.into_iter().for_each(|name| files.say(name, None));
        });
    }
}

impl Store {
    /// Tells of every change from now on. It takes a look at the folder when nobody was listening.
    pub fn hear(&self) -> Hears {
        let turns = self.watch.turns.subscribe();
        let restores = self.watch.restores.subscribe();
        let mut looked = lock(&self.watch.looks);
        if !lock(&self.watch.files).is_on {
            *looked = Some(Instant::now());
            self.look_at_all(true, true);
        }
        let told = lock(&self.watch.files).turn;
        Hears {
            watch: Arc::clone(&self.watch),
            turns,
            restores,
            told,
            has_news: false,
        }
    }

    /// Whether anybody listens, or did at the last look.
    pub fn is_heard(&self) -> bool {
        self.watch.turns.receiver_count() > 0 || lock(&self.watch.files).is_on
    }

    /// Looks for what somebody else changed.
    pub fn look_for_changes(&self) {
        let mut looked = lock(&self.watch.looks);
        if self.watch.turns.receiver_count() == 0 {
            // What is known grows old from here on.
            let mut files = lock(&self.watch.files);
            *files = Files {
                turn: files.turn,
                ..Files::default()
            };
        } else if lock(&self.watch.files).is_on {
            // One that waits for its second look doesn't wait long for it.
            let waits = lock(&self.watch.files)
                .all
                .iter()
                .any(|(name, seen)| !name.file.is_empty() && seen.waits.is_some());
            let is_due = waits || looked.is_none_or(|at| at.elapsed() >= BESIDE_EVERY);
            if is_due {
                *looked = Some(Instant::now());
            }
            self.look_at_all(false, is_due);
        }
    }

    /// `is_first`: nothing was known, and nobody is told of what is found.
    /// `with_beside`: the files beside the documents are looked at too.
    fn look_at_all(&self, is_first: bool, with_beside: bool) {
        let _inside = self.enter();
        let from = lock(&self.watch.files).turn;
        let (now, unread) = self.find_all(with_beside);
        let mark = |name: &Name| now.get(name).map(|now| now.mark.clone());
        let is_known =
            |name: &Name| !unread.contains(name.kind) && (with_beside || name.file.is_empty());
        let mut others = Vec::new();
        {
            let mut files = lock(&self.watch.files);
            for name in now.keys() {
                files.all.entry(name.clone()).or_default();
            }
            for (name, seen) in files.all.iter_mut().filter(|(name, _)| is_known(name)) {
                let mark = mark(name);
                if seen.mark == mark {
                    seen.waits = None;
                } else if is_first || seen.waits.as_ref() == Some(&mark) {
                    others.push((name.clone(), mark));
                } else {
                    seen.waits = Some(mark);
                }
            }
        }
        let mut read = Vec::new();
        for (name, mark) in others {
            let version = match now.get(&name) {
                None => None,
                Some(found) => match (&found.version, &found.doc) {
                    (None, Some(doc)) => {
                        let own = self.own(doc);
                        let _own = lock(&own);
                        match self.bytes(doc) {
                            Ok(bytes) => bytes.as_deref().map(disk::version),
                            // Another program holds it. The next look finds it as new as this one.
                            Err(_) => continue,
                        }
                    }
                    (version, _) => version.clone(),
                },
            };
            read.push((name, mark, version));
        }
        let mut files = lock(&self.watch.files);
        for (name, mark, version) in read {
            // The server saved it since: what was read can be older than that.
            if files.all.get(&name).is_some_and(|seen| seen.turn > from) {
                continue;
            }
            if is_first {
                files.all.entry(name.clone()).or_default().version = version;
            } else {
                files.say(name.clone(), version);
            }
            if let Some(seen) = files.all.get_mut(&name) {
                seen.mark = mark;
            }
        }
        files.is_on = true;
        if files.turn != from {
            self.watch.turns.send_replace(files.turn);
        }
    }

    /// Every file there is, and the kinds that nobody can look at now.
    fn find_all(&self, with_beside: bool) -> (BTreeMap<Name, Now>, BTreeSet<&'static str>) {
        let (root, mut found, mut unread) = (&self.root, BTreeMap::new(), BTreeSet::new());
        for kind in Kind::ALL {
            let Ok(docs) = self.all(kind) else {
                unread.insert(kind.word());
                continue;
            };
            for doc in docs {
                let file = doc.file(root);
                // A link in the place of one, or of its folder, is none of the user's documents, as for `Store::each`.
                if disk::has_link(root, &file) {
                    continue;
                }
                let Some(mark) = beside::stamp(&file) else {
                    continue;
                };
                if with_beside && kind.is_item() {
                    let Ok(all) = beside::all(root, &doc.whole(root), kind) else {
                        unread.insert(kind.word());
                        continue;
                    };
                    found.extend(all.into_iter().map(|one| {
                        let now = Now {
                            mark: one.version.clone(),
                            version: Some(one.version),
                            doc: None,
                        };
                        (Name::beside(&doc, one.name), now)
                    }));
                }
                let now = Now {
                    mark,
                    version: None,
                    doc: Some(doc.clone()),
                };
                found.insert(Name::of(&doc), now);
            }
        }
        match installed::all(root) {
            Err(_) => _ = unread.insert(PACKAGES),
            Ok(all) => found.extend(all.into_iter().map(|(id, folder)| {
                let name = Name {
                    kind: PACKAGES,
                    id,
                    file: String::new(),
                };
                let now = Now {
                    mark: folder.clone(),
                    version: Some(folder),
                    doc: None,
                };
                (name, now)
            })),
        }
        (found, unread)
    }
}
