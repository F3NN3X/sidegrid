//! Which version of the program last had the data folder. Another one makes a backup before it changes anything.
use super::{Made, Refused, disk};
use crate::log;
use serde_json::{Value, json};
use std::path::Path;

const FILE: &str = "state/program.json";

/// The version that had the folder before this one. None when it is the same one, or there was none.
pub fn before(root: &Path, program: &str) -> Option<String> {
    let last = disk::read(root, &root.join(FILE)).ok().flatten()?;
    let last: Value = serde_json::from_slice(&last).ok()?;
    let last = last.get("version")?.as_str()?;
    (last != program).then(|| last.to_string())
}

/// Makes the backup when there was another version. When it can't be made the program goes on all the same, and tries again at
/// the next start.
pub fn settle(root: &Path, program: &str, make: impl FnOnce() -> Result<Made, Refused>) {
    if let Some(last) = before(root, program) {
        match make() {
            Ok(made) => {
                let name = made.name;
                log::say(&format!(
                    "{program} comes after {last}: the backup {name} was made"
                ));
            }
            Err(why) => {
                log::say(&format!("no backup between {last} and {program}: {why:?}"));
                return;
            }
        }
    }
    let now = json!({ "version": program }).to_string();
    if let Err(e) = disk::write(root, &root.join(FILE), now.as_bytes()) {
        log::say(&format!("the version can't be written down: {e}"));
    }
}
