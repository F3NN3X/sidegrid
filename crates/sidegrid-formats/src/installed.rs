//! Which packages are installed in a data folder: the list of them, and whether each one still is what the user said yes to.
use crate::access::Access;
use crate::names::is_package;
use crate::pack::{digest, digest_with};
use crate::package::is_link;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The list, from the data folder down. No id begins with a dot, so no package can lie where it is.
pub const INSTALLED: &str = "packages/.sidegrid/installed.json";
const FORMAT: u32 = 1;

/// What the list says of one package.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub title: String,
    pub version: String,
    pub author: String,
    /// The SHA-256 of the file it came from. Empty: it only was in a backup, and nobody said yes to it here.
    pub file: String,
    /// What its folder was when it was checked.
    pub folder: String,
    pub installed: String,
    /// What it may do.
    pub agreed: Vec<Access>,
    /// The packages it needs, and what the folder of each was when that was worked out. With another one it can do more than that, so
    /// it doesn't use it.
    #[serde(default)]
    pub with: BTreeMap<String, String>,
}

/// Whose the things are that the plugin of a package kept, when that isn't here any more.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub title: String,
    pub author: String,
}

impl Record {
    /// Whether it was installed on this PC, and not only on one a backup comes from.
    pub fn was_here(&self) -> bool {
        !self.file.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct List {
    format: u32,
    pub packages: BTreeMap<String, Record>,
    /// By the id of the package that was taken away.
    #[serde(default)]
    pub kept: BTreeMap<String, Kept>,
}

impl Default for List {
    fn default() -> Self {
        Self {
            format: FORMAT,
            packages: BTreeMap::new(),
            kept: BTreeMap::new(),
        }
    }
}

impl List {
    /// None when this is no such list.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(bytes).ok()?;
        // A key written twice is read by one reader as the first and by another as the last.
        if crate::dups::first(text).is_some() {
            return None;
        }
        let list: Self = serde_json::from_str(text).ok()?;
        let fits = list.format == FORMAT && list.packages.keys().all(|id| is_package(id));
        fits.then_some(list)
    }

    /// Whether what the user said yes to for `owner` was worked out with this package as it is now.
    pub fn is_agreed(&self, owner: &str, id: &str) -> bool {
        let with = self.packages.get(owner).and_then(|own| own.with.get(id));
        with.is_some_and(|folder| {
            self.packages
                .get(id)
                .is_some_and(|own| own.folder == *folder)
        })
    }
}

/// Whether a package can be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    Yes,
    /// It is not installed: it isn't on the list, or its folder isn't there.
    Missing,
    /// Its files are not what the user said yes to.
    Changed,
    /// Another program holds it, so nobody can say now.
    Later,
    /// The package that names it was agreed to with another version of it, and doesn't work with this one.
    Unfit,
}

impl Use {
    /// The word for why it isn't used, as the pages have it.
    pub fn word(self) -> &'static str {
        match self {
            Self::Yes => "ok",
            Self::Missing => "missing",
            Self::Changed => "changed",
            Self::Later => "busy",
            Self::Unfit => "unfit",
        }
    }
}

/// What was found out about a data folder, so it isn't found out at every question.
#[derive(Default)]
struct Looked {
    /// The last list that could be read.
    list: Option<Arc<List>>,
    /// By id: what its folder had to be, and whether it was that.
    folders: BTreeMap<String, (String, bool)>,
    /// Another one when something was forgotten: what was looked at before that says nothing any more.
    turn: u64,
}

static LOOKED: Mutex<BTreeMap<PathBuf, Looked>> = Mutex::new(BTreeMap::new());

fn looked() -> MutexGuard<'static, BTreeMap<PathBuf, Looked>> {
    LOOKED.lock().unwrap_or_else(PoisonError::into_inner)
}

fn is_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !is_link(&m))
}

/// The list as it is now. While another program holds it the last good one goes on. When it can't be read nothing is installed.
fn list(root: &Path) -> Result<Arc<List>, Use> {
    let file = root.join(INSTALLED);
    let is_there = |path: &Path| match fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Ok(about) if is_link(&about) => Err(Use::Missing),
        _ => Ok(true),
    };
    if !is_there(file.parent().unwrap_or(root))? || !is_there(&file)? {
        return Ok(Arc::default());
    }
    match fs::read(&file) {
        Ok(bytes) => {
            let list = Arc::new(List::parse(&bytes).ok_or(Use::Missing)?);
            looked().entry(root.to_path_buf()).or_default().list = Some(Arc::clone(&list));
            Ok(list)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Arc::default()),
        Err(_) => {
            let looked = looked();
            let last = looked.get(root).and_then(|own| own.list.clone());
            last.ok_or(Use::Later)
        }
    }
}

/// Whether this package can be used. Its files are looked at once, the first time this is asked after a start, and then only when it was
/// installed again.
pub fn state(root: &Path, id: &str) -> Use {
    list(root).map_or_else(|why| why, |list| of(root, &list, id))
}

/// Whether a screen can use this package. `owner`: the package the screen is of. None: it is the user's own.
pub fn state_for(root: &Path, owner: Option<&str>, id: &str) -> Use {
    let list = match list(root) {
        Ok(list) => list,
        Err(why) => return why,
    };
    match (of(root, &list, id), owner) {
        (Use::Yes, Some(owner)) if owner != id && !list.is_agreed(owner, id) => Use::Unfit,
        (state, _) => state,
    }
}

fn of(root: &Path, list: &List, id: &str) -> Use {
    let Some(own) = list.packages.get(id).filter(|own| own.was_here()) else {
        return Use::Missing;
    };
    let folder = root.join("packages").join(id);
    if !is_dir(&folder) {
        return Use::Missing;
    }
    let turn = {
        let mut all = looked();
        let looked = all.entry(root.to_path_buf()).or_default();
        match looked.folders.get(id) {
            Some((was, true)) if *was == own.folder => return Use::Yes,
            Some((was, false)) if *was == own.folder => return Use::Changed,
            _ => looked.turn,
        }
    };
    let is_it = match digest(&folder) {
        Ok(now) => now == own.folder,
        Err(why) if why.link => false,
        Err(_) => return Use::Later,
    };
    let mut all = looked();
    let looked = all.entry(root.to_path_buf()).or_default();
    if looked.turn == turn {
        let found = (own.folder.clone(), is_it);
        looked.folders.insert(id.to_string(), found);
    }
    if is_it { Use::Yes } else { Use::Changed }
}

const PLUGIN: &str = "plugin/plugin.json";
const SCRIPT: &str = "plugin/plugin.js";

/// What a package's plugin is, as the user said yes to it.
#[derive(Debug, Clone, PartialEq)]
pub struct Brought {
    /// What the package's folder was when it was checked: another one when any of its files is.
    pub folder: String,
    pub plugin: Value,
    pub script: String,
}

/// The packages on the list that were installed here, with what the folder of each has to be.
pub fn all(root: &Path) -> Result<BTreeMap<String, String>, Use> {
    let list = list(root)?;
    let here = list.packages.iter().filter(|(_, own)| own.was_here());
    Ok(here
        .map(|(id, own)| (id.clone(), own.folder.clone()))
        .collect())
}

/// The plugin of a package, from the very bytes that are held against what was installed: nothing is read again after that, so nothing
/// else can be run. None when the package has no plugin.
pub fn plugin(root: &Path, id: &str) -> Result<Option<Brought>, Use> {
    let list = list(root)?;
    let own = list.packages.get(id).filter(|own| own.was_here());
    let own = own.ok_or(Use::Missing)?;
    let folder = root.join("packages").join(id);
    if !is_dir(&folder) {
        return Err(Use::Missing);
    }
    let mut kept = BTreeMap::from([(PLUGIN, None), (SCRIPT, None)]);
    let now = digest_with(&folder, &mut kept);
    let now = now.map_err(|why| if why.link { Use::Changed } else { Use::Later })?;
    if now != own.folder {
        return Err(Use::Changed);
    }
    let mut text = |name| String::from_utf8(kept.remove(name)??).ok();
    let (plugin, script) = (text(PLUGIN), text(SCRIPT));
    let read = |(plugin, script): (String, String)| {
        let plugin = serde_json::from_str(plugin.trim_start_matches('\u{feff}')).ok()?;
        Some(Brought {
            folder: now,
            plugin,
            script,
        })
    };
    Ok(plugin.zip(script).and_then(read))
}

/// Whether it was found to be changed. Nothing is looked at for this.
pub fn is_known_changed(root: &Path, id: &str) -> bool {
    let all = looked();
    let found = all.get(root).and_then(|looked| looked.folders.get(id));
    found.is_some_and(|(_, is_it)| !is_it)
}

/// The files of this package are looked at again when it is about to be used. Without an id: of all of them, as after a start.
pub fn look_again(root: &Path, id: Option<&str>) {
    let mut all = looked();
    let Some(looked) = all.get_mut(root) else {
        return;
    };
    looked.turn += 1;
    match id {
        Some(id) => _ = looked.folders.remove(id),
        None => {
            looked.folders.clear();
            looked.list = None;
        }
    }
}

/// The packages that can be used, of those that `wanted` says yes to.
pub(crate) fn usable(root: &Path, wanted: impl Fn(&str) -> bool) -> Vec<String> {
    let list = list(root).unwrap_or_default();
    let ids = list.packages.keys().filter(|id| wanted(id));
    ids.filter(|id| of(root, &list, id) == Use::Yes)
        .cloned()
        .collect()
}

/// What the folders of these packages were when they were installed.
pub fn folders<'a>(root: &Path, ids: impl Iterator<Item = &'a str>) -> BTreeMap<String, String> {
    let list = list(root).unwrap_or_default();
    ids.filter_map(|id| Some((id.to_string(), list.packages.get(id)?.folder.clone())))
        .collect()
}
