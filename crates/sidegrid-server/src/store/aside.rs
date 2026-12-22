//! What could not be used and was put aside: in `state/set-aside/<time>/`, with why. What a restore replaced is there too, and is the
//! only thing in it that ever goes away.
use super::disk;
use crate::{clock, log};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

pub const FOLDER: &str = "state/set-aside";
const WHY: &str = "why.json";
const BEFORE_RESTORE: &str = "-before-restore";
/// This many are told about, the newest.
const MOST: usize = 50;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Aside {
    /// Where it was, from the data folder down.
    pub file: String,
    pub why: String,
    /// Where it is now, from the data folder down.
    pub now: String,
}

pub fn within(root: &Path, path: &Path) -> String {
    let short = path.strip_prefix(root).unwrap_or(path);
    short.to_string_lossy().replace('\\', "/")
}

/// Moves a file or folder of the data folder there. It keeps its path below the time, so it can be put back by hand. `file` is where
/// it belongs, when it isn't there any more. What was wrong is said without what is in it: it can be a password. Gives
/// where it is now.
pub fn put(root: &Path, path: &Path, file: &Path, why: &str) -> io::Result<PathBuf> {
    let top = root.join(FOLDER);
    let folder = disk::new_folder(root, &top, &clock::stamp(clock::now()), "")?;
    let to = folder.join(within(root, file));
    let aside = Aside {
        file: within(root, file),
        why: why.to_string(),
        now: within(root, &to),
    };
    // Why comes first: a stop in between leaves a reason without a file, and never a file without a reason.
    let reason = folder.join(WHY);
    let moved = serde_json::to_vec(&aside)
        .map_err(io::Error::from)
        .and_then(|json| disk::write(root, &reason, &json))
        .and_then(|()| disk::take(root, path, &to));
    if let Err(e) = moved {
        let _ = disk::remove(root, &reason);
        disk::remove_empty(&top, to.parent().unwrap_or(&folder));
        return Err(e);
    }
    log::say(&format!("{} was put aside: {why}", aside.file));
    Ok(to)
}

/// What is there, the newest first.
pub fn all(root: &Path) -> Vec<Aside> {
    let folder = root.join(FOLDER);
    let names = disk::names(root, &folder).unwrap_or_default();
    let names = names.iter().rev().filter(|n| clock::is_stamp(n));
    let told = names.filter_map(|name| one(root, &folder.join(name)));
    told.take(MOST).collect()
}

fn one(root: &Path, folder: &Path) -> Option<Aside> {
    let why = disk::read(root, &folder.join(WHY)).ok().flatten();
    let why: Option<Aside> = why.and_then(|json| serde_json::from_slice(&json).ok());
    if let Some(aside) = why {
        return root.join(&aside.now).exists().then_some(aside);
    }
    let names = disk::names(root, folder).ok()?;
    let first = names.into_iter().find(|n| n != WHY)?;
    Some(Aside {
        now: within(root, &folder.join(&first)),
        file: first,
        why: "It doesn't say why.".to_string(),
    })
}

/// Takes away all but the last ones of this file.
pub fn keep_last(root: &Path, file: &Path, last: usize) {
    let folder = root.join(FOLDER);
    let names = disk::names(root, &folder).unwrap_or_default();
    let names = names.iter().rev().filter(|n| clock::is_stamp(n));
    let of_it = names
        .map(|n| folder.join(n))
        .filter(|folder| one(root, folder).is_some_and(|aside| aside.file == within(root, file)));
    for old in of_it.skip(last).collect::<Vec<_>>() {
        let _ = disk::remove(root, &old);
    }
}

/// The name of a folder for what a restore replaces.
pub fn before_restore(root: &Path) -> io::Result<PathBuf> {
    let stamp = clock::stamp(clock::now());
    disk::new_folder(root, &root.join(FOLDER), &stamp, BEFORE_RESTORE)
}

/// Whether this is the path of such a folder, from the data folder down.
pub fn is_before_restore(path: &str) -> bool {
    let name = path.strip_prefix(FOLDER).and_then(|p| p.strip_prefix('/'));
    let stamp = name.and_then(|n| n.strip_suffix(BEFORE_RESTORE));
    stamp.is_some_and(clock::is_stamp)
}

/// What restores replaced, which goes after its days.
pub fn restored(root: &Path) -> Vec<PathBuf> {
    let names = disk::names(root, &root.join(FOLDER)).unwrap_or_default();
    let paths = names.into_iter().map(|n| format!("{FOLDER}/{n}"));
    let ours = paths.filter(|p| is_before_restore(p));
    ours.map(|p| root.join(p)).collect()
}
