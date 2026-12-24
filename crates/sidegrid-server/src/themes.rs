//! The themes a display wears: where each lies, when it is another one, and all of it for a page. One that comes with Sidegrid and one of
//! the user's own go the same way as one of a package.
use crate::store::{Refused, Store, disk};
use axum::body::Bytes;
use serde_json::{Map, Value, json};
use sidegrid_formats::installed::{self, Use};
use sidegrid_formats::screen::part_folder;
use sidegrid_formats::worn::{FOLDERS, Files, Held, worn};
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

/// Every file of the themes that come with Sidegrid, as `<theme>/<file>`.
const BUILT_IN: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/themes.rs"));
/// The answers that are kept take no more than this together, in bytes.
const MOST_KEPT: usize = 24 * 1024 * 1024;
/// And there are no more than these: some are only a line that says no.
const MOST_ANSWERS: usize = 64;

/// The files of one that comes with Sidegrid, by their names in its folder.
pub fn built_in(own: &str) -> impl Iterator<Item = (&'static str, &'static [u8])> {
    BUILT_IN.iter().filter_map(move |(file, bytes)| {
        let file = file.strip_prefix(own)?.strip_prefix('/')?;
        Some((file, *bytes))
    })
}

/// None when there is none, or when its package can't be used.
fn files(root: &Path, name: &str) -> Option<Files> {
    let (package, own) = name.split_once('/')?;
    if package == "sidegrid" {
        return Some(Files::BuiltIn(built_in(own).collect()));
    }
    if package != "mine" && installed::state(root, package) != Use::Yes {
        return None;
    }
    let folder = part_folder(root, name, "themes")?;
    (!disk::has_link(root, &folder)).then_some(Files::Folder(folder))
}

/// The files that are looked at for a change by hand. What a package has is only changed by who installs it.
pub fn files_of(root: &Path, name: &str) -> Vec<PathBuf> {
    let Some(folder) = part_folder(root, name, "themes") else {
        return Vec::new();
    };
    let mut all = vec![folder.join("theme.json")];
    if !name.starts_with("mine/") {
        return all;
    }
    for inside in FOLDERS.map(|inside| folder.join(inside)) {
        // What a link leads to is not the theme's.
        if !disk::has_link(root, &inside) {
            let found = fs::read_dir(&inside).into_iter().flatten().flatten();
            all.extend(found.map(|entry| entry.path()));
        }
        // One that comes later changes the folder.
        all.push(inside);
    }
    all
}

/// Another one when anything of the theme is, or when its scripts may run and may not. `runs`: they may.
pub fn version(root: &Path, name: &str, runs: bool) -> String {
    let (package, own) = name.split_once('/').unwrap_or_default();
    let of = match package {
        "sidegrid" => {
            let of_it = BUILT_IN.iter().filter(|(file, _)| file.starts_with(own));
            let of_it = of_it.map(|(file, bytes)| (file, disk::version(bytes)));
            json!(of_it.collect::<Vec<_>>())
        }
        "mine" => {
            let one = |file: PathBuf| {
                let about = fs::metadata(&file).ok()?;
                let since = about
                    .modified()
                    .ok()?
                    .duration_since(SystemTime::UNIX_EPOCH);
                Some(json!([
                    file,
                    about.len(),
                    since.ok()?.as_nanos().to_string()
                ]))
            };
            let all = files_of(root, name).into_iter().filter_map(one);
            json!(all.collect::<Vec<_>>())
        }
        _ => json!(installed::folders(root, [package].into_iter())),
    };
    disk::version(json!([name, of, runs]).to_string().as_bytes())
}

/// A theme as `WireTheme`, or why no page can wear it.
type Told = Result<Bytes, String>;

/// The themes that were asked for last, so that many displays with the same one have it worked out once.
#[derive(Default)]
pub struct Themes {
    /// The one that was asked for last is the last one.
    kept: Mutex<VecDeque<(String, Told)>>,
    /// For who works one out: it takes a lot of memory, so it is done one after the other.
    works: Mutex<()>,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Themes {
    /// The theme with this palette and these options, without the scripts of its effects when none may run.
    pub fn whole(
        &self,
        store: &Store,
        name: &str,
        palette: Option<&str>,
        options: &Map<String, Value>,
        runs: bool,
    ) -> Result<Bytes, Refused> {
        let key = |version: &str| json!([name, version, palette, options]).to_string();
        let known = self.known(&key(&store.within(|root| version(root, name, runs))));
        let told = match known {
            Some(told) => told,
            None => {
                let _one = lock(&self.works);
                // Before it is read: one that is changed meanwhile has another version next time.
                let version = store.within(|root| version(root, name, runs));
                let key = key(&version);
                // Somebody else can have worked it out meanwhile.
                match self.known(&key) {
                    Some(told) => told,
                    None => {
                        // Only the files are read while no restore moves them. What takes long comes after that.
                        let held = store.within(|root| Held::read(&files(root, name)?));
                        let held = held.ok_or(Refused::Missing)?;
                        let is_all = held.is_all;
                        let told = told(held, &version, palette, options, runs);
                        if is_all {
                            self.keep(key, told.clone());
                        }
                        told
                    }
                }
            }
        };
        told.map_err(Refused::Unusable)
    }

    /// The same of a theme in a folder that no screen can name. Nothing of it is kept. `version`: another one when anything of it is.
    pub fn whole_in(
        &self,
        folder: PathBuf,
        version: &str,
        palette: Option<&str>,
        options: &Map<String, Value>,
        runs: bool,
    ) -> Result<Bytes, Refused> {
        let _one = lock(&self.works);
        let held = Held::read(&Files::Folder(folder)).ok_or(Refused::Missing)?;
        told(held, version, palette, options, runs).map_err(Refused::Unusable)
    }

    fn known(&self, key: &str) -> Option<Told> {
        let mut kept = lock(&self.kept);
        let at = kept.iter().position(|(own, _)| own == key)?;
        let found = kept.remove(at)?;
        kept.push_back(found.clone());
        Some(found.1)
    }

    fn keep(&self, key: String, told: Told) {
        let mut kept = lock(&self.kept);
        kept.push_back((key, told));
        let size = |(key, told): &(String, Told)| {
            key.len() + told.as_ref().map_or_else(String::len, Bytes::len)
        };
        let mut all: usize = kept.iter().map(size).sum();
        while all > MOST_KEPT || kept.len() > MOST_ANSWERS {
            let Some(oldest) = kept.pop_front() else {
                break;
            };
            all -= size(&oldest);
        }
    }
}

fn told(
    held: Held,
    version: &str,
    palette: Option<&str>,
    options: &Map<String, Value>,
    runs: bool,
) -> Told {
    let mut all = worn(held, palette, options)?;
    if !runs {
        all.effects = Default::default();
    }
    let told = all.told(version);
    Ok(told.to_string().into())
}

/// A font, a picture or a drawing of the theme, by its name in the theme's folder.
pub fn file(root: &Path, name: &str, file: &str) -> Option<Vec<u8>> {
    drawn(&files(root, name)?, file)
}

fn drawn(files: &Files, file: &str) -> Option<Vec<u8>> {
    // Only what a drawing is for is said in the theme itself.
    let doc = match file.starts_with("drawings/") {
        true => files.theme()?,
        false => Value::Null,
    };
    files.drawn(file, &doc)
}

/// The same of a theme in a folder that no screen can name.
pub fn file_in(folder: PathBuf, file: &str) -> Option<Vec<u8>> {
    drawn(&Files::Folder(folder), file)
}
