//! Which version of the program last had the data folder. Another one makes a backup before it changes anything.
use super::{Made, Refused, Why, backup, disk};
use crate::log;
use serde_json::{Value, json};
use std::path::Path;

const FILE: &str = "state/program.json";

/// The version that had the folder before this one. None when it is the same one, or there was none.
pub fn before(root: &Path, program: &str) -> Option<String> {
    let last = said(root, "version")?;
    (last != program).then_some(last)
}

fn said(root: &Path, what: &str) -> Option<String> {
    let last = disk::read(root, &root.join(FILE)).ok().flatten()?;
    let last: Value = serde_json::from_slice(&last).ok()?;
    Some(last.get(what)?.as_str()?.to_string())
}

fn write(root: &Path, now: &Value) {
    if let Err(e) = disk::write(root, &root.join(FILE), now.to_string().as_bytes()) {
        log::say(&format!("the version can't be written down: {e}"));
    }
}

/// This version made a backup because another one is to come. It counts until this one starts once more.
pub fn is_leaving(root: &Path, program: &str, backup: &str) {
    write(root, &json!({ "version": program, "backup": backup }));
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
                // What the one before made for this is in the new one too, and older.
                let old = said(root, "backup").filter(|old| backup::why(old) == Why::Update);
                if let Some(old) = old.filter(|old| *old != name) {
                    let _ = backup::delete(root, &old);
                }
            }
            Err(why) => {
                log::say(&format!("no backup between {last} and {program}: {why:?}"));
                return;
            }
        }
    }
    write(root, &json!({ "version": program }));
}
