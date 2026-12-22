//! What the user threw away, in `state/trash/<time>/`, for 30 days.
use super::{Doc, Kind, disk};
use crate::clock;
use std::io;
use std::path::{Path, PathBuf};

pub const FOLDER: &str = "state/trash";

/// Moves it there, with everything in its folder.
pub fn put(root: &Path, doc: &Doc) -> io::Result<()> {
    let top = root.join(FOLDER);
    let folder = disk::new_folder(root, &top, &clock::stamp(clock::now()), "")?;
    let whole = doc.whole(root);
    let end = whole.extension().map_or("", |_| ".json");
    let to = folder.join(doc.kind.word());
    let to = to.join(format!("{}{end}", doc.id()));
    disk::take(root, &whole, &to).inspect_err(|_| {
        disk::remove_empty(&top, to.parent().unwrap_or(&folder));
    })
}

/// The one of this kind that was thrown away in this version: where it is, and its document. Its name can be another one's by now, so
/// that isn't asked for.
pub fn find(root: &Path, kind: Kind, version: &str) -> io::Result<Option<(PathBuf, Vec<u8>)>> {
    for folder in all(root).into_iter().rev() {
        let folder = folder.join(kind.word());
        for name in disk::names(root, &folder)? {
            let Ok(file) = Doc::new(kind, Some(&name)).map(|doc| doc.file(root)) else {
                continue;
            };
            let whole = folder.join(name);
            let bytes = disk::read(root, &whole.join(file.file_name().unwrap_or_default()))?;
            if let Some(bytes) = bytes.filter(|bytes| disk::version(bytes) == version) {
                return Ok(Some((whole, bytes)));
            }
        }
    }
    Ok(None)
}

/// Takes the folders away that something was in, now that it is somewhere else.
pub fn leave(root: &Path, whole: &Path) {
    disk::remove_empty(&root.join(FOLDER), whole.parent().unwrap_or(whole));
}

/// What is there. What has another name than the app gives is not the app's to take away.
pub fn all(root: &Path) -> Vec<PathBuf> {
    let folder = root.join(FOLDER);
    let names = disk::names(root, &folder).unwrap_or_default().into_iter();
    let ours = names.filter(|n| clock::is_stamp(n));
    ours.map(|n| folder.join(n)).collect()
}
