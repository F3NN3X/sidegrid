//! Which packages are installed in a data folder: the list of them, and whether each one still is what the user said yes to.
use crate::access::Access;
use crate::names::is_package;
use crate::pack::{digest, digest_with};
use crate::package::is_link;
use crate::signed::{MARKET, Market, Off, State};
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
    /// Whether Themely signed that package. One that doesn't say so counts as signed.
    #[serde(default = "yes")]
    pub signed: bool,
}

fn yes() -> bool {
    true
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
    /// Themely took this version back.
    Pulled,
    /// Themely's word for it doesn't hold any more.
    Unvouched,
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
            Self::Pulled => "pulled",
            Self::Unvouched => "unvouched",
        }
    }
}

/// What is written of the packages: the list of them, and which of them are off.
#[derive(Default)]
struct Written {
    list: List,
    market: Market,
}

/// Whether what is off could be read at the last look.
#[derive(Default, PartialEq)]
enum Damage {
    #[default]
    None,
    New,
    Told,
}

/// What was found out about a data folder, so it isn't found out at every question.
#[derive(Default)]
struct Looked {
    /// The last that could be read.
    written: Option<Arc<Written>>,
    market: Damage,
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

/// The bytes of one of the two files. None: there is none. Busy: another program holds it.
fn bytes(root: &Path, file: &str) -> Result<Option<Vec<u8>>, Use> {
    let file = root.join(file);
    let is_there = |path: &Path| match fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Ok(about) if is_link(&about) => Err(Use::Missing),
        _ => Ok(true),
    };
    if !is_there(file.parent().unwrap_or(root))? || !is_there(&file)? {
        return Ok(None);
    }
    match fs::read(&file) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(_) => Err(Use::Later),
    }
}

/// Both as they are now. While another program holds one the last good ones go on. When the list can't be read nothing is installed.
/// When what is off is damaged, the last that was known of it goes on, and after a start nothing is off: the next look at Themely writes
/// it again.
fn written(root: &Path) -> Result<Arc<Written>, Use> {
    let read = || {
        let list = match bytes(root, INSTALLED)? {
            Some(bytes) => List::parse(&bytes).ok_or(Use::Missing)?,
            None => List::default(),
        };
        // Whoever writes it writes it whole or not at all: beside it first, and then in its place. Otherwise half of it is read here,
        // and after a start what Themely took back would be used again.
        let market = match bytes(root, MARKET)? {
            Some(bytes) => Market::parse(&bytes),
            None => Some(Market::default()),
        };
        Ok((list, market))
    };
    match read() {
        Ok((list, market)) => {
            let mut all = looked();
            let looked = all.entry(root.to_path_buf()).or_default();
            if market.is_some() {
                looked.market = Damage::None;
            } else if looked.market == Damage::None {
                looked.market = Damage::New;
            }
            let last = || looked.written.as_ref().map(|own| own.market.clone());
            let market = market.or_else(last).unwrap_or_default();
            let now = Arc::new(Written { list, market });
            looked.written = Some(Arc::clone(&now));
            Ok(now)
        }
        Err(Use::Later) => {
            let looked = looked();
            let last = looked.get(root).and_then(|own| own.written.clone());
            last.ok_or(Use::Later)
        }
        Err(why) => Err(why),
    }
}

/// Whether the file that says what is off was found damaged since this was last asked. It is said once, until it could be read again.
pub fn is_market_damaged(root: &Path) -> bool {
    let mut all = looked();
    let looked = all.get_mut(root).filter(|own| own.market == Damage::New);
    looked.map(|own| own.market = Damage::Told).is_some()
}

/// Why this package is off, when it is.
pub fn off(root: &Path, id: &str) -> Option<Off> {
    let written = written(root).ok()?;
    let own = written.list.packages.get(id)?;
    written.market.off(id, &own.file).cloned()
}

/// Whether this package can be used. Its files are looked at once, the first time this is asked after a start, and then only when it was
/// installed again.
pub fn state(root: &Path, id: &str) -> Use {
    written(root).map_or_else(|why| why, |written| of(root, &written, id))
}

/// Whether a screen can use this package. `owner`: the package the screen is of. None: it is the user's own.
pub fn state_for(root: &Path, owner: Option<&str>, id: &str) -> Use {
    let written = match written(root) {
        Ok(written) => written,
        Err(why) => return why,
    };
    match (of(root, &written, id), owner) {
        (Use::Yes, Some(owner)) if owner != id && !written.list.is_agreed(owner, id) => Use::Unfit,
        (state, _) => state,
    }
}

/// The package on the list and its folder, when it is here and not off.
fn found<'a>(root: &Path, written: &'a Written, id: &str) -> Result<(&'a Record, PathBuf), Use> {
    let own = written.list.packages.get(id).filter(|own| own.was_here());
    let own = own.ok_or(Use::Missing)?;
    let folder = root.join("packages").join(id);
    if !is_dir(&folder) {
        return Err(Use::Missing);
    }
    match written.market.off(id, &own.file).map(|off| off.state) {
        Some(State::Pulled) => Err(Use::Pulled),
        Some(State::Unvouched) => Err(Use::Unvouched),
        None => Ok((own, folder)),
    }
}

fn of(root: &Path, written: &Written, id: &str) -> Use {
    let (own, folder) = match found(root, written, id) {
        Ok(found) => found,
        Err(why) => return why,
    };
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

/// Whether its folder is what was installed, looked at now. It says nothing of whether it is off, and what is known of it stays: this is
/// for who is about to put another one in its place.
pub fn is_untouched(root: &Path, id: &str) -> Result<bool, Use> {
    let written = written(root)?;
    let own = written.list.packages.get(id).filter(|own| own.was_here());
    let own = own.ok_or(Use::Missing)?;
    let folder = root.join("packages").join(id);
    if !is_dir(&folder) {
        return Err(Use::Missing);
    }
    match digest(&folder) {
        Ok(now) => Ok(now == own.folder),
        Err(why) if why.link => Ok(false),
        Err(_) => Err(Use::Later),
    }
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
    let written = written(root)?;
    let here = written
        .list
        .packages
        .iter()
        .filter(|(_, own)| own.was_here());
    Ok(here
        .map(|(id, own)| (id.clone(), own.folder.clone()))
        .collect())
}

/// The same, each with something that is another one when its folder is, and when it goes off or can be used again.
pub fn marks(root: &Path) -> Result<BTreeMap<String, String>, Use> {
    let written = written(root)?;
    let one = |(id, own): (&String, &Record)| {
        let off = written.market.off(id, &own.file).map(|off| off.state);
        let mark = match off {
            None => own.folder.clone(),
            Some(State::Pulled) => format!("{}-pulled", own.folder),
            Some(State::Unvouched) => format!("{}-unvouched", own.folder),
        };
        (id.clone(), mark)
    };
    let here = written.list.packages.iter();
    Ok(here.filter(|(_, own)| own.was_here()).map(one).collect())
}

/// The plugin of a package, from the very bytes that are held against what was installed: nothing is read again after that, so nothing
/// else can be run. None when the package has no plugin.
pub fn plugin(root: &Path, id: &str) -> Result<Option<Brought>, Use> {
    let written = written(root)?;
    let (own, folder) = found(root, &written, id)?;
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
            looked.written = None;
        }
    }
}

/// The packages that can be used, of those that `wanted` says yes to.
pub(crate) fn usable(root: &Path, wanted: impl Fn(&str) -> bool) -> Vec<String> {
    let written = written(root).unwrap_or_default();
    let ids = written.list.packages.keys().filter(|id| wanted(id));
    ids.filter(|id| of(root, &written, id) == Use::Yes)
        .cloned()
        .collect()
}

/// What the folders of these packages were when they were installed.
pub fn folders<'a>(root: &Path, ids: impl Iterator<Item = &'a str>) -> BTreeMap<String, String> {
    let written = written(root).unwrap_or_default();
    ids.filter_map(|id| {
        Some((
            id.to_string(),
            written.list.packages.get(id)?.folder.clone(),
        ))
    })
    .collect()
}
