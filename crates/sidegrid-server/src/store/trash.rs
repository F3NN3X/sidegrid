//! What the user threw away, in `state/trash/<time>/`, for 30 days.
use super::{Doc, disk};
use crate::clock;
use std::io;
use std::path::{Path, PathBuf};

const FOLDER: &str = "state/trash";

/// Moves it there, with everything in its folder.
pub fn put(root: &Path, doc: &Doc) -> io::Result<()> {
    let top = root.join(FOLDER);
    let folder = disk::new_folder(root, &top, &clock::stamp(clock::now()), "")?;
    let to = folder.join(doc.kind.word()).join(doc.id());
    disk::take(root, &doc.whole(root), &to).inspect_err(|_| {
        disk::remove_empty(&top, to.parent().unwrap_or(&folder));
    })
}

/// What is there. What has another name than the app gives is not the app's to take away.
pub fn all(root: &Path) -> Vec<PathBuf> {
    let folder = root.join(FOLDER);
    let names = disk::names(root, &folder).unwrap_or_default().into_iter();
    let ours = names.filter(|n| clock::is_stamp(n));
    ours.map(|n| folder.join(n)).collect()
}
