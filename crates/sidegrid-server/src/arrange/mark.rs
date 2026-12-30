//! What there was before a try that nobody has answered yet. Whoever finds it after Sidegrid has ended in the middle of one has it go back.
use super::{One, Screens, go_back, is_same};
use crate::store::disk;
use crate::{clock, log};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

const FILE: &str = "monitors-before.json";
/// One that is older, in milliseconds, and that nobody looked after meanwhile is only followed while the monitors still are what was tried:
/// somebody can have arranged them since.
const FRESH: u64 = 600_000;

#[derive(Serialize, Deserialize)]
struct Mark {
    before: Vec<One>,
    tried: Vec<One>,
    /// Milliseconds since 1970, so no two are the same.
    at: u64,
}

fn file(root: &Path) -> PathBuf {
    root.join("state").join(FILE)
}

pub fn write(root: &Path, before: &[One], tried: &[One]) -> io::Result<()> {
    let mark = Mark {
        before: before.to_vec(),
        tried: tried.to_vec(),
        at: clock::millis(),
    };
    disk::write(root, &file(root), &serde_json::to_vec(&mark)?)
}

pub fn read(root: &Path) -> io::Result<Option<Vec<u8>>> {
    disk::read(root, &file(root))
}

pub fn remove(root: &Path) {
    if let Err(e) = disk::remove(root, &file(root))
        && e.kind() != io::ErrorKind::NotFound
    {
        log::say(&format!("the mark of the monitors stays: {e}"));
    }
}

/// Who follows it.
#[derive(Clone, Copy)]
pub enum By<'a> {
    /// Whoever finds it. Nobody knows what happened since.
    Finder,
    /// The server that had them go back in vain, and has tried since.
    Server,
    /// The second process, only for the mark it was started for. As long as the server is there the mark stays: it can still be about to show
    /// what it tries.
    Guard { mark: &'a [u8], has_server: bool },
}

/// Has the monitors as they were before a try that was cut short. Without one nothing is asked of Windows. Whether nothing is left to do:
/// while the session is locked, or somebody is there over Remote Desktop, Windows lets nobody arrange them. It waits for Windows.
pub fn follow(root: &Path, screens: &dyn Screens, by: By<'_>) -> bool {
    let bytes = match read(root) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return true,
        Err(_) => return false,
    };
    if matches!(by, By::Guard { mark, .. } if *mark != bytes) {
        return true;
    }
    let Ok(mark) = serde_json::from_slice::<Mark>(&bytes) else {
        remove(root);
        return true;
    };
    let Some(found) = screens.find().ok().filter(|found| !found.is_remote) else {
        return false;
    };
    let is_fresh = !matches!(by, By::Finder) || clock::millis().saturating_sub(mark.at) < FRESH;
    let is_over = is_same(&found.on, &mark.before);
    if !is_over && (is_fresh || is_same(&found.on, &mark.tried)) {
        if go_back(screens, &mark.before).is_err() {
            return false;
        }
        log::say("the monitors are as they were: nobody answered whether to keep them");
    }
    if let By::Guard {
        has_server: true, ..
    } = by
    {
        return false;
    }
    // Another try can have begun by now.
    if read(root).is_ok_and(|now| now.as_ref() == Some(&bytes)) {
        remove(root);
    }
    true
}
