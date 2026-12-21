//! The files in an agent's folder. No link is followed, so nothing is read that isn't in the user's folder.
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub struct File {
    pub path: PathBuf,
    pub size: u64,
    pub changed: Option<SystemTime>,
}

fn is_plain_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

/// All files in a folder and so many levels of folders below it.
pub fn within(home: &Path, folder: &Path, deep: usize) -> Vec<File> {
    let mut all = Vec::new();
    let above = folder.ancestors().take_while(|p| *p != home);
    if folder.starts_with(home) && above.into_iter().all(is_plain_folder) {
        add(&mut all, folder, deep);
    }
    all
}

fn add(all: &mut Vec<File>, folder: &Path, deep: usize) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        // Of the entry itself, never of what a link leads to.
        let Ok(about) = entry.metadata() else {
            continue;
        };
        if about.is_dir() && deep > 0 {
            add(all, &entry.path(), deep - 1);
        } else if about.is_file() {
            all.push(File {
                path: entry.path(),
                size: about.len(),
                changed: about.modified().ok(),
            });
        }
    }
}
