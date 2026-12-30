//! Putting a package in its place, or taking it away, so that a stop at any moment leaves the old one or the new one, whole.
//!
//! The folders are moved and never written to: the old one out of the way, the new one in, and then the list says so. A mark says first
//! what is going on. Whoever finds a mark looks at the list: when it has the change, all is done, and when it doesn't, all is put back as
//! it was. Nobody else has a file open meanwhile, and what is slow is done before or after. When something holds a folder so that it
//! can't even be put back, its mark stays, and stops nobody but its own package.
use super::list;
use super::needed::{Changes, needing};
use super::offer::{keeps, kept};
use super::vouched;
use crate::clock;
use crate::log;
use crate::store::{Refused, Store, disk};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sidegrid_formats::Unpacked;
use sidegrid_formats::installed::{Kept, List, Record};
use sidegrid_formats::names::is_package;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

pub const PACKAGES: &str = "packages";
/// What goes on, by the id of the package. It lies with the list, where no package can be.
pub const MARKS: &str = "packages/.sidegrid/changing.json";
const DATA: &str = "state/plugins";
/// The same from `state` down.
const NOTES: &str = "plugins";
/// How the name begins of a folder that was moved out of the way. No package can be called this.
const OLD: &str = "sidegrid-old-";
/// How long another program may hold a folder: a virus scanner looks into one that was just unpacked.
pub const PATIENCE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 5 });
const AGAIN: Duration = Duration::from_millis(50);
const BY_HAND: &str =
    "A folder that Sidegrid didn't install was where a package goes, so it was moved aside.";

/// What is to be so of one package.
#[derive(Clone)]
pub struct Change {
    pub id: String,
    /// What the list has to say of it now: what the user saw when they said yes.
    pub before: Option<Record>,
    /// None: it goes.
    pub new: Option<Record>,
    /// What a plugin of this name kept goes too.
    pub data: bool,
    /// Whose that is, as the user was told.
    pub kept: Option<Kept>,
    /// Themely signed the new one, or it is the one that is here, as the user changed it.
    pub is_trusted: bool,
    /// The packages that need this one, when it is put in.
    pub others: Changes,
    /// What Themely said of the new one. None: nobody signed it.
    pub word: Option<Value>,
}

impl Change {
    /// The list once this one is in.
    pub fn on(&self, list: &mut List) {
        if let Some(new) = &self.new {
            list.packages.insert(self.id.clone(), new.clone());
            let others = self.others.iter();
            let others = others.filter_map(|(id, (_, after))| Some((id.clone(), after.clone()?)));
            list.packages.extend(others);
            list.kept.remove(&self.id);
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Mark {
    /// Where the folder goes that was there. None: there was none.
    pub old: Option<String>,
    /// Where the things go that its plugin kept. None: they stay, or there are none.
    pub data: Option<String>,
    pub new: Option<Record>,
    /// What Themely said of that. It is written once the list has the change, so it is here until then.
    #[serde(default)]
    pub word: Option<Value>,
    /// What is connected to it goes too, once it is gone: the mark stays until then. Nobody else gets it meanwhile, as it counts as kept.
    #[serde(default)]
    pub connections: bool,
}

impl Mark {
    /// The package is gone, and only what was connected to it isn't yet.
    fn of_connections() -> Self {
        Self {
            old: None,
            data: None,
            new: None,
            word: None,
            connections: true,
        }
    }

    fn has_folders(&self) -> bool {
        self.old.is_some() || self.data.is_some() || self.new.is_some()
    }
}

pub type Marks = BTreeMap<String, Mark>;

/// Where a plugin keeps its own things.
pub fn data(root: &Path, id: &str) -> PathBuf {
    root.join(DATA).join(id)
}

/// The same for the server's own files, which are all in `state`.
pub fn notes_in(id: &str) -> String {
    format!("{NOTES}/{id}")
}

/// Whose the things are that a package with this record kept.
pub fn whose(root: &Path, id: &str, record: &Record) -> Kept {
    Kept {
        // While nobody can say, it counts as signed: then what is kept is no gift to one that nobody signed.
        signed: !matches!(vouched::whose(root, id, record), vouched::Word::Nobodys),
        title: record.title.clone(),
        author: record.author.clone(),
    }
}

/// A name that was never given before.
pub fn new_old() -> String {
    static MADE: AtomicU32 = AtomicU32::new(0);
    let made = MADE.fetch_add(1, Ordering::Relaxed);
    format!("{OLD}{}-{made}", clock::millis())
}

fn is_old(name: &str) -> bool {
    let number = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    let rest = name.strip_prefix(OLD).and_then(|n| n.split_once('-'));
    rest.is_some_and(|(time, made)| number(time) && number(made))
}

/// The marks there are. What is no mark is none: names that are given here, and no paths.
fn marks(root: &Path) -> Result<Marks, Refused> {
    let found = disk::read(root, &root.join(MARKS)).map_err(|e| disk::refused(&e))?;
    let marks = found.and_then(|json| serde_json::from_slice::<Marks>(&json).ok());
    let mut marks = marks.unwrap_or_default();
    marks.retain(|id, mark| {
        is_package(id) && mark.old.iter().chain(&mark.data).all(|name| is_old(name))
    });
    Ok(marks)
}

pub fn write_marks(root: &Path, marks: &Marks) -> Result<(), Refused> {
    let file = root.join(MARKS);
    let done = if !marks.is_empty() {
        let json = serde_json::to_vec(marks).map_err(|e| Refused::Failed(e.to_string()))?;
        disk::write(root, &file, &json)
    } else if disk::is_missing(&file) {
        Ok(())
    } else {
        disk::remove(root, &file)
    };
    done.map_err(|e| disk::refused(&e))
}

/// Does it, or changes nothing. While another program holds a folder it is tried again for a while, and everybody else goes on between
/// two tries. `package` is what goes in the place. After an error it can be tried again, as long as its folder is where it was unpacked.
pub fn change(store: &Store, change: &Change, package: Option<&Unpacked>) -> Result<(), Refused> {
    let began = Instant::now();
    loop {
        let done = store.alone(|_| once(store, change, package));
        let can_go_on = package.is_none_or(|p| p.path().is_dir());
        match done {
            Err(Refused::Busy) if can_go_on && began.elapsed() < PATIENCE => {
                std::thread::sleep(AGAIN);
            }
            done => return done,
        }
    }
}

fn once(store: &Store, change: &Change, package: Option<&Unpacked>) -> Result<(), Refused> {
    let root = store.root();
    let (id, mut list) = (&change.id, list::read(root)?);
    let mut marks = marks(root)?;
    if let Some(mark) = marks.get(id) {
        // What was connected to it went before this began.
        settle(root, &list, id, mark).map_err(|e| disk::refused(&e))?;
        marks.remove(id);
    }
    if !is_what_was_asked(root, &list, change)? {
        return Err(Refused::Stale(None));
    }
    let (folder, data) = (root.join(PACKAGES).join(id), data(root, id));
    // A link in the place of either is moved like a folder, and nothing goes where it leads. One on the way there stops this before
    // anything is begun.
    let ways = [Some(PACKAGES), change.data.then_some(DATA)];
    if ways
        .iter()
        .flatten()
        .any(|way| disk::has_link(root, &root.join(way)))
    {
        return Err(Refused::Link);
    }
    let was_here = change.before.as_ref().is_some_and(Record::was_here);
    let is_there = |path: &Path| !disk::is_missing(path);
    if !was_here && change.new.is_some() && is_there(&folder) && !disk::is_link_itself(&folder) {
        let aside = store.put_aside(&folder, BY_HAND, 3);
        aside.map_err(|e| disk::refused(&e))?;
    }
    let mark = Mark {
        old: is_there(&folder).then(new_old),
        data: (change.data && is_there(&data)).then(new_old),
        new: change.new.clone(),
        word: change.word.clone(),
        connections: change.data && change.new.is_none(),
    };
    marks.insert(id.clone(), mark);
    write_marks(root, &marks)?;
    let mark = &marks[id];
    let did = go(root, change, mark, &mut list, package);
    if did.is_err()
        && let Err(why) = list::read(root)
            .and_then(|list| settle(root, &list, id, mark).map_err(|e| disk::refused(&e)))
    {
        // Its mark stays, and all of it is put back when nobody holds it any more.
        log::say(&format!("the package {id} is put back later: {why:?}"));
        return did;
    }
    if did.is_ok()
        && let Err(why) = vouched::keep(root, id, mark.word.as_ref())
    {
        // It is installed. The mark stays, and has what is still to be written.
        log::say(&format!("what Themely said of {id} is kept later: {why}"));
        return did;
    }
    let waits = did.is_ok() && mark.connections;
    marks.remove(id);
    if waits {
        marks.insert(id.clone(), Mark::of_connections());
    }
    if let Err(why) = write_marks(root, &marks) {
        log::say(&format!("the mark of {id} is still there: {why:?}"));
    }
    did
}

/// Whether all is still as it was when the user was asked: the package itself, those it needs, those that need it, and what an earlier one
/// of its name kept. That can have come since, and then the question never said that somebody else gets it.
fn is_what_was_asked(root: &Path, list: &List, change: &Change) -> Result<bool, Refused> {
    let id = &change.id;
    let Some(new) = &change.new else {
        return Ok(list.packages.get(id) == change.before.as_ref());
    };
    let is_there = |(id, folder): (&String, &String)| {
        let own = list.packages.get(id);
        own.is_some_and(|own| own.folder == *folder)
    };
    let others = change.others.iter().map(|(id, (was, _))| (id, was));
    let is_same = list.packages.get(id) == change.before.as_ref()
        && new.with.iter().all(is_there)
        && needing(list, id).eq(others);
    // When all of it goes, it doesn't matter what it is.
    Ok(is_same && (change.data || kept(root, list, id, new, change.is_trusted)? == change.kept))
}

fn go(
    root: &Path,
    change: &Change,
    mark: &Mark,
    list: &mut List,
    package: Option<&Unpacked>,
) -> Result<(), Refused> {
    let (id, packages) = (&change.id, root.join(PACKAGES));
    let (folder, data) = (packages.join(id), data(root, id));
    for (from, to) in [(&folder, &mark.old), (&data, &mark.data)] {
        if let Some(to) = to {
            disk::take_itself(root, from, &packages.join(to)).map_err(|e| disk::refused(&e))?;
        }
    }
    if let Some(package) = package {
        package.move_to(&folder).map_err(|e| disk::refused(&e))?;
    }
    // All of it is one file, so a stop leaves all of it old or all of it new.
    match &mark.new {
        Some(_) => change.on(list),
        None => {
            list.packages.remove(id);
            let was = change.before.as_ref().filter(|was| was.was_here());
            // Its connections can be all that it kept. While nobody can say, whose they are is noted too.
            if !keeps(root, id).unwrap_or(true) {
                list.kept.remove(id);
            } else if let Some(was) = was {
                list.kept.insert(id.clone(), whose(root, id, was));
            }
        }
    }
    let written = list::write(root, list);
    if let (Err(_), Some(package)) = (&written, package) {
        // Back to where it was unpacked, so the user's next yes finds it.
        if let Err(e) = disk::retry(|| package.move_back(&folder)) {
            log::say(&format!("{id} can't go back to where it was unpacked: {e}"));
        }
    }
    written
}

/// What a mark still asks for, whichever way it goes by the list. Every step looks at what is there, so this can be done again from
/// wherever it stopped. Whether the change is in.
fn settle(root: &Path, list: &List, id: &str, mark: &Mark) -> io::Result<bool> {
    let packages = root.join(PACKAGES);
    let (folder, data) = (packages.join(id), data(root, id));
    let moved = |name: &Option<String>| {
        let path = name.as_ref().map(|name| packages.join(name));
        path.filter(|path| !disk::is_missing(path))
    };
    let (old, kept) = (moved(&mark.old), moved(&mark.data));
    // One that was on no list isn't on it before either: it is gone when all of it was moved.
    let is_all_moved = mark.new.is_some()
        || ((mark.old.is_none() || disk::is_missing(&folder))
            && (mark.data.is_none() || disk::is_missing(&data)));
    if list.packages.get(id) == mark.new.as_ref() && is_all_moved {
        // What was moved out of the way goes later.
        return vouched::keep(root, id, mark.word.as_ref()).map(|()| true);
    }
    // The new one goes away again. Without the old one out of the way, what is in its place is the old one itself. And when nothing new
    // was to come, nothing here takes a folder that couldn't be taken before: the user was told that it stays.
    let is_new = mark.new.is_some() && (mark.old.is_none() || old.is_some());
    if is_new && !disk::is_missing(&folder) {
        disk::take_itself(root, &folder, &packages.join(new_old()))?;
    }
    for (from, to) in [(old, &folder), (kept, &data)] {
        if let Some(from) = from.filter(|_| disk::is_missing(to)) {
            disk::take_itself(root, &from, to)?;
            log::say(&format!("{id} is put back as it was"));
        }
    }
    Ok(false)
}

/// Goes on with those that a stop or another program cut off, for this long. Gives the packages there were.
pub fn go_on(store: &Store, patience: Duration) -> Vec<String> {
    if disk::is_missing(&store.root().join(MARKS)) {
        return Vec::new();
    }
    let marks = store.within(marks).unwrap_or_default().into_iter();
    let ids = marks.filter(|(_, mark)| mark.has_folders());
    let ids = ids.map(|(id, _)| id);
    let began = Instant::now();
    loop {
        match store.alone(settle_all) {
            Err(Refused::Busy) if began.elapsed() < patience => std::thread::sleep(AGAIN),
            Err(why) => {
                log::say(&format!("a package is not put back yet: {why:?}"));
                return ids.collect();
            }
            Ok(()) => return ids.collect(),
        }
    }
}

fn settle_all(root: &Path) -> Result<(), Refused> {
    let list = list::read(root)?;
    let mut marks = marks(root)?;
    let mut stuck = None;
    marks.retain(|id, mark| {
        let done = settle(root, &list, id, mark);
        stuck = stuck.take().or(done.as_ref().err().map(disk::refused));
        let is_in = matches!(done, Ok(true));
        if is_in && mark.connections {
            *mark = Mark::of_connections();
        }
        done.is_err() || (is_in && mark.connections)
    });
    write_marks(root, &marks)?;
    stuck.map_or(Ok(()), Err)
}

/// The packages that are gone and whose connections aren't yet.
pub fn connected(root: &Path) -> Result<Vec<String>, Refused> {
    if disk::is_missing(&root.join(MARKS)) {
        return Ok(Vec::new());
    }
    let list = list::read(root)?;
    let all = marks(root)?.into_iter();
    let gone = all.filter(|(id, mark)| {
        mark.connections && !mark.has_folders() && !list.packages.contains_key(id)
    });
    Ok(gone.map(|(id, _)| id).collect())
}

/// They are gone too.
pub fn has_none_connected(root: &Path, id: &str) -> Result<(), Refused> {
    let mut marks = marks(root)?;
    marks.remove(id);
    write_marks(root, &marks)
}

/// Takes away what was moved out of the way. That is slow, so it is only looked up while nobody changes anything: no name is given twice.
pub fn clear(store: &Store) {
    let all = store.within(|root| {
        // What a mark names can still have to go back.
        let marks = marks(root).ok()?;
        let named = |name: &String| {
            let mut kept = marks.values().flat_map(|m| m.old.iter().chain(&m.data));
            kept.any(|old| old == name)
        };
        let mut all = disk::names(root, &root.join(PACKAGES)).unwrap_or_default();
        all.retain(|name| is_old(name) && !named(name));
        Some(all)
    });
    for name in all.into_iter().flatten() {
        let _ = disk::remove_itself(store.root(), &store.root().join(PACKAGES).join(name));
    }
}
