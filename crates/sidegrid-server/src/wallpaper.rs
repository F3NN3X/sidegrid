//! Sets Windows' wallpaper to a picture of the library, for a scene that the user made. What was there can always come back, or nothing is
//! changed. The switch in Settings › Safety is looked at before anything here is asked.
use crate::store::{Store, disk};
use crate::values::Values;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sidegrid_sources::Host;
use sidegrid_sources::wallpaper::{Desktop, FILL, Fail, Found, Windows};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// The largest picture that is copied to come back later.
const LARGEST: u64 = 64 * 1024 * 1024;

/// One that nobody needs any more goes after so long.
const STAYS: Duration = Duration::from_secs(30 * 86_400);

/// In the place of Windows, where nothing of it may be touched.
struct Nothing;

impl Desktop for Nothing {
    fn find(&self) -> Result<Found, String> {
        Err("This copy of Sidegrid is only for trying out, so it leaves Windows alone.".into())
    }

    fn put(&self, _: &[(String, PathBuf)], _: Option<i32>) -> Result<(), Fail> {
        Err(Fail::No)
    }
}

/// Windows itself is only for the app of the user: never for a debug build, nor for one with a data folder of its own, as tests have.
fn desktop(is_debug: bool, has_folder: bool) -> Box<dyn Desktop> {
    match is_debug || has_folder {
        true => Box::new(Nothing),
        false => Box::new(Windows),
    }
}

pub struct Wallpaper {
    store: Arc<Store>,
    desktop: Box<dyn Desktop>,
    /// Held from the look at what is there until the new one is, and while one goes back: two at once would take each other's for the user's.
    pub turn: tokio::sync::Mutex<()>,
}

/// Whether the user lets scenes change it, and the monitors.
pub fn is_on(values: &Values) -> bool {
    values.setting("safety.desktop") == Some(Value::Bool(true))
}

/// One monitor in a [`Record`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Monitor {
    /// The name Windows has for it.
    on: String,
    /// What it showed before, and what was in that file.
    file: PathBuf,
    version: String,
    /// The same picture in our own folder, for when that file is another one by then. Windows itself writes over some.
    copy: PathBuf,
    /// What a scene gave it.
    left: PathBuf,
}

/// What a scene made of the wallpaper, and how it was before. Each monitor is by itself: one can be off when all goes back, and another one
/// can show what somebody chose since.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    monitors: Vec<Monitor>,
    /// How the pictures lay there, and how they do since.
    position: i32,
    left: i32,
}

/// What a monitor shows now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shows {
    Before,
    /// What the scene gave it.
    Left,
    /// What somebody chose since.
    Theirs,
}

/// Windows says a path in its own way.
fn is_file(one: &Path, other: &Path) -> bool {
    let plain = |path: &Path| path.to_string_lossy().replace('/', "\\").to_lowercase();
    plain(one) == plain(other)
}

impl Record {
    fn of(&self, on: &str) -> Option<&Monitor> {
        self.monitors.iter().find(|own| own.on == on)
    }

    /// What this monitor shows, and what it showed before. None: it came since, and shows nothing of the scene.
    fn shows(&self, on: &str, now: &Path) -> Option<(Shows, &Monitor)> {
        let Some(own) = self.of(on) else {
            // It came since, and Windows gave it what the others had.
            let mut all = self.monitors.iter();
            return all
                .find(|own| is_file(now, &own.left))
                .map(|own| (Shows::Left, own));
        };
        let shows = match now {
            now if is_file(now, &own.file) || is_file(now, &own.copy) => Shows::Before,
            now if is_file(now, &own.left) => Shows::Left,
            _ => Shows::Theirs,
        };
        Some((shows, own))
    }

    /// Whether it changes nothing.
    pub fn is_nothing(&self) -> bool {
        let is_so = |own: &Monitor| is_file(&own.file, &own.left);
        self.position == self.left && self.monitors.iter().all(is_so)
    }

    /// The same with what there was before `other`, which was there first: on each monitor that still shows what that one gave it, and on each
    /// that is off now.
    pub fn after(mut self, other: &Self) -> Self {
        let mut is_seen = false;
        // One that came since got what the others had from Windows, so it goes back to what they had before.
        for own in &mut self.monitors {
            let mut all = other.monitors.iter();
            let is_new = other.of(&own.on).is_none();
            let first = all.find(|theirs| is_file(&own.file, &theirs.left));
            if let Some(first) = first.filter(|_| is_new) {
                (own.file, own.version) = (first.file.clone(), first.version.clone());
                own.copy.clone_from(&first.copy);
            }
        }
        for theirs in &other.monitors {
            match self.monitors.iter_mut().find(|own| own.on == theirs.on) {
                Some(own) if is_file(&own.file, &theirs.left) => {
                    is_seen = true;
                    let left = std::mem::take(&mut own.left);
                    *own = Monitor {
                        left,
                        ..theirs.clone()
                    };
                }
                Some(_) => {}
                None => self.monitors.push(theirs.clone()),
            }
        }
        if is_seen && self.position == other.left {
            self.position = other.position;
        }
        self
    }

    /// The files it needs, and those that are still shown because of it.
    pub fn files(&self) -> impl Iterator<Item = &PathBuf> {
        self.monitors
            .iter()
            .flat_map(|own| [&own.file, &own.copy, &own.left])
    }
}

const ELSEWHERE: &str = "changed since, or on another desktop";

/// What came of going back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gone {
    Back,
    /// All was as before already, so nothing was done. Another desktop of Windows can still show what the scene gave it.
    Already,
    /// Back as far as it is still the scene's: why not the rest.
    Mostly(String),
    /// Some of it can still go back later: why not now.
    NotNow(String),
}

/// Why a picture isn't there, and whether all is as it was before that.
#[derive(Debug, PartialEq, Eq)]
pub struct NotPut {
    pub say: String,
    pub is_back: bool,
}

impl Wallpaper {
    pub fn new(store: Arc<Store>) -> Self {
        let has_folder = std::env::var_os("SIDEGRID_DATA_DIR").is_some();
        Self::on(store, desktop(cfg!(debug_assertions), has_folder))
    }

    pub fn on(store: Arc<Store>, desktop: Box<dyn Desktop>) -> Self {
        Self {
            store,
            desktop,
            turn: tokio::sync::Mutex::default(),
        }
    }

    /// Has this picture of the library ready for every monitor that is on, and remembers what is there now. Nothing of Windows is changed.
    /// `kept`: the files that something can go back to.
    pub fn look(&self, picture: &str, kept: &[PathBuf]) -> Result<Record, String> {
        let now = self.desktop.find()?.judged(Path::is_file)?;
        let name = picture.strip_prefix("mine/").unwrap_or_default();
        let made = self.store.for_windows(name).map_err(|_| {
            "This picture isn't in your library any more, or can't be a wallpaper.".to_string()
        })?;
        let left = self.keep(&made.1, made.0)?;
        let mut olds: HashMap<PathBuf, (String, PathBuf)> = HashMap::new();
        let mut monitors = Vec::new();
        for (on, file) in now.pictures {
            let (version, copy) = match olds.get(&file) {
                Some(old) => old.clone(),
                None => {
                    let old = self.copy(&file)?;
                    olds.insert(file.clone(), old.clone());
                    old
                }
            };
            let left = left.clone();
            monitors.push(Monitor {
                on,
                file,
                version,
                copy,
                left,
            });
        }
        let record = Record {
            monitors,
            position: now.position,
            left: FILL,
        };
        self.tidy(record.files().chain(kept));
        Ok(record)
    }

    fn folder(&self) -> PathBuf {
        self.store.root().join("state").join("wallpaper")
    }

    /// Writes this to our own folder, by what is in it.
    fn keep(&self, bytes: &[u8], ending: &str) -> Result<PathBuf, String> {
        let name = format!("{}.{ending}", disk::version(bytes));
        let file = self.folder().join(name);
        if file.is_file() {
            // It is needed anew: see `tidy`.
            let opened = std::fs::File::options().write(true).open(&file);
            let _ = opened.and_then(|file| file.set_modified(SystemTime::now()));
            return Ok(file);
        }
        let written = disk::write(self.store.root(), &file, bytes);
        written.map_err(|_| "Can't write the wallpaper to the data folder.".to_string())?;
        Ok(file)
    }

    /// The user's own picture in our folder too, and what is in it.
    fn copy(&self, file: &Path) -> Result<(String, PathBuf), String> {
        let cannot = || {
            Err("Can't remember the wallpaper you have now, so it couldn't come back. Choose another picture in Windows.".to_string())
        };
        let is_small = std::fs::metadata(file).is_ok_and(|file| file.len() <= LARGEST);
        let Some(bytes) = std::fs::read(file).ok().filter(|_| is_small) else {
            return cannot();
        };
        let version = disk::version(&bytes);
        // Windows' own copy has no ending, and what it reads goes by that.
        let ending = image::guess_format(&bytes).ok();
        let ending = ending.and_then(|format| format.extensions_str().first().copied());
        let own = file.extension().and_then(|own| own.to_str());
        let Some(ending) = ending.or(own) else {
            return cannot();
        };
        Ok((version, self.keep(&bytes, ending)?))
    }

    /// Takes out what nobody needs any more. Another desktop of Windows can still show one that nothing here knows of, so each stays a while.
    fn tidy<'a>(&self, used: impl Iterator<Item = &'a PathBuf>) {
        let used: Vec<_> = used.collect();
        for old in std::fs::read_dir(self.folder())
            .into_iter()
            .flatten()
            .flatten()
        {
            let at = old.metadata().and_then(|file| file.modified());
            let age = at.ok().and_then(|at| at.elapsed().ok());
            let is_old = age.is_some_and(|age| age > STAYS);
            if is_old && !used.iter().any(|used| is_file(used, &old.path())) {
                let _ = std::fs::remove_file(old.path());
            }
        }
    }

    /// Has Windows show what the record says that the scene gives, and looks whether it does. If not, it goes back at once.
    pub fn put(&self, record: &Record) -> Result<(), NotPut> {
        let all = record.monitors.iter();
        let all: Vec<_> = all.map(|own| (own.on.clone(), own.left.clone())).collect();
        let is_there = || {
            let found = self.desktop.find()?;
            let is_so = |(on, now): &(String, PathBuf)| {
                let own = record.of(on);
                own.is_none_or(|own| is_file(now, &own.left))
            };
            Ok::<_, String>(found.position == record.left && found.pictures.iter().all(is_so))
        };
        let why = match self.desktop.put(&all, Some(record.left)) {
            Ok(()) => match is_there() {
                Ok(true) => return Ok(()),
                Ok(false) => Fail::No,
                Err(say) => {
                    return Err(NotPut {
                        say,
                        is_back: false,
                    });
                }
            },
            Err(why) => why,
        };
        Err(NotPut {
            say: why.say().into(),
            // What is late can still come, also after this.
            is_back: why != Fail::Late
                && matches!(self.go_back(record), Gone::Back | Gone::Already),
        })
    }

    /// Puts back on each monitor what was there before, where it still shows what the scene gave it.
    pub fn go_back(&self, record: &Record) -> Gone {
        let found = match self.desktop.find() {
            Ok(found) => found,
            Err(why) => return Gone::NotNow(why),
        };
        if let Err(why) = found.free() {
            return Gone::NotNow(why);
        }
        let (mut puts, mut theirs, mut has_before, mut is_lost) = (Vec::new(), 0, false, false);
        for (on, now) in &found.pictures {
            match record.shows(on, now) {
                Some((Shows::Left, own)) => match own.file() {
                    Some(file) => puts.push((on.clone(), file)),
                    None => is_lost = true,
                },
                Some((Shows::Before, _)) => has_before = true,
                Some((Shows::Theirs, _)) => theirs += 1,
                None => {}
            }
        }
        if puts.is_empty() && !has_before && !is_lost {
            return Gone::NotNow(ELSEWHERE.into());
        }
        // It is one for all of them. One that somebody chose since is theirs.
        let lies = |now: i32| now == record.left && now != record.position;
        let position = lies(found.position).then_some(record.position);
        let is_done = !puts.is_empty() || position.is_some();
        if is_done {
            if let Err(why) = self.desktop.put(&puts, position) {
                return Gone::NotNow(why.say().into());
            }
            let is_so = self.desktop.find().is_ok_and(|now| {
                let mut all = now.pictures.iter();
                let is_so = |(on, file): &(String, PathBuf)| {
                    let mut puts = puts.iter();
                    puts.find(|(own, _)| own == on)
                        .is_none_or(|(_, own)| is_file(own, file))
                };
                all.all(is_so) && !lies(now.position)
            });
            if !is_so {
                return Gone::NotNow(Fail::No.say().into());
            }
        }
        let is_on = |own: &Monitor| found.pictures.iter().any(|(on, _)| *on == own.on);
        if is_lost {
            return Gone::NotNow("the old picture isn't there".into());
        }
        if !record.monitors.iter().all(is_on) {
            return Gone::NotNow("a monitor is off that still has it".into());
        }
        match theirs {
            0 if !is_done => Gone::Already,
            _ if !is_done => Gone::NotNow(ELSEWHERE.into()),
            0 => Gone::Back,
            1 => Gone::Mostly("one monitor has another one since".into()),
            many => Gone::Mostly(format!("{many} monitors have another one since")),
        }
    }
}

impl Monitor {
    /// The user's own file, if that is still the same picture. Else our copy of it.
    fn file(&self) -> Option<PathBuf> {
        let is_small = std::fs::metadata(&self.file).is_ok_and(|file| file.len() <= LARGEST);
        let bytes = std::fs::read(&self.file).ok().filter(|_| is_small);
        if bytes.is_some_and(|bytes| disk::version(&bytes) == self.version) {
            return Some(self.file.clone());
        }
        self.copy.is_file().then(|| self.copy.clone())
    }
}

#[cfg(test)]
pub mod tests;

#[test]
fn only_the_app_of_the_user_reaches_windows() {
    for (is_debug, has_folder) in [(true, false), (false, true), (true, true)] {
        assert!(desktop(is_debug, has_folder).find().is_err());
    }
}
