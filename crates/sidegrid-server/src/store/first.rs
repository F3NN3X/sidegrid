//! Whether the first start is still to come: `state/first-start` is there from when the server finds an empty data folder until the user has
//! been through it, or left it. A folder that had anything in it never gets one, so nothing is asked after an update.
use super::disk;
use crate::log;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

const FILE: &str = "state/first-start";

/// Whether no file is anywhere in it. One that can't be looked at isn't empty.
fn is_empty(folder: &Path) -> bool {
    match fs::read_dir(folder) {
        Ok(mut all) => all.all(|entry| {
            entry.is_ok_and(|e| e.file_type().is_ok_and(|t| t.is_dir()) && is_empty(&e.path()))
        }),
        Err(e) => e.kind() == ErrorKind::NotFound,
    }
}

/// Before anything else is written there.
pub fn look(root: &Path) {
    let all = ["mine", "state", "backups"];
    if all.iter().all(|folder| is_empty(&root.join(folder)))
        && let Err(e) = disk::write(root, &root.join(FILE), b"")
    {
        log::say(&format!(
            "the first start can't be written down, so it doesn't come: {e}"
        ));
    }
}

pub fn is_to_come(root: &Path) -> bool {
    root.join(FILE).is_file()
}

pub fn is_over(root: &Path) -> std::io::Result<()> {
    if is_to_come(root) {
        disk::remove(root, &root.join(FILE))?;
    }
    Ok(())
}
