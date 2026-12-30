//! What there was before a try that nobody has answered yet. Whoever finds it after Sidegrid has ended in the middle of one has it go back.
use super::{One, Screens, go_back, is_same};
use crate::store::disk;
use crate::{clock, log};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

const FILE: &str = "monitors-before.json";
/// One that is older is only followed while the monitors still are what was tried: somebody can have arranged them since.
const FRESH: u64 = 600;

#[derive(Serialize, Deserialize)]
struct Mark {
    before: Vec<One>,
    tried: Vec<One>,
    /// Seconds since 1970.
    at: u64,
}

fn file(root: &Path) -> PathBuf {
    root.join("state").join(FILE)
}

pub fn write(root: &Path, before: &[One], tried: &[One]) -> io::Result<()> {
    let mark = Mark {
        before: before.to_vec(),
        tried: tried.to_vec(),
        at: clock::now(),
    };
    disk::write(root, &file(root), &serde_json::to_vec(&mark)?)
}

pub fn remove(root: &Path) {
    let _ = disk::remove(root, &file(root));
}

/// Has the monitors as they were before a try that was cut short. Without one nothing is asked of Windows. It waits for Windows.
pub fn follow(root: &Path, screens: &dyn Screens) {
    let Ok(Some(found)) = disk::read(root, &file(root)) else {
        return;
    };
    let Ok(mark) = serde_json::from_slice::<Mark>(&found) else {
        return remove(root);
    };
    let Ok(found) = screens.find() else {
        return;
    };
    let is_fresh = clock::now().saturating_sub(mark.at) < FRESH;
    let is_over = is_same(&found.on, &mark.before);
    if !is_over && (is_fresh || is_same(&found.on, &mark.tried)) {
        log::say("the monitors go back to how they were: nobody answered whether to keep them");
        if let Err(why) = go_back(screens, &mark.before) {
            return log::say(&why);
        }
    }
    remove(root);
}
