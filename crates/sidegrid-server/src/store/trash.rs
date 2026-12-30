//! What the user threw away, in `state/trash/<time>/`, for 30 days.
use super::{Doc, Kind, disk};
use crate::clock;
use std::io;
use std::path::{Path, PathBuf};

pub const FOLDER: &str = "state/trash";

/// Moves it there, with everything in its folder. Gives the folder it is in now.
pub fn put(root: &Path, doc: &Doc) -> io::Result<PathBuf> {
    let top = root.join(FOLDER);
    let folder = disk::new_folder(root, &top, &clock::stamp(clock::now()), "")?;
    put_in(root, &folder, doc)?;
    Ok(folder)
}

/// The same into the folder of what went before it.
pub fn put_in(root: &Path, folder: &Path, doc: &Doc) -> io::Result<()> {
    let whole = doc.whole(root);
    let end = whole.extension().map_or("", |_| ".json");
    let to = folder.join(doc.kind.word());
    let to = to.join(format!("{}{end}", doc.id()));
    disk::take(root, &whole, &to).inspect_err(|_| {
        disk::remove_empty(&root.join(FOLDER), to.parent().unwrap_or(folder));
    })
}

/// What the user had changed in the theme that lies there.
pub fn changes_with(whole: &Path) -> Option<PathBuf> {
    let folder = whole.parent()?.parent()?.join(Kind::Changes.word());
    Some(folder.join(format!("mine/{}.json", whole.file_name()?.to_str()?)))
}

/// The one of this kind that was thrown away in this version: where it is, and its document. Several can have the same document and other
/// files beside it: `entry` is the one that is meant, as [`put`] called its folder. Without it one with this name comes first, and then the
/// newest. Its name can be another one's by now: then it is any of them.
pub fn find(
    root: &Path,
    asked: &Doc,
    version: &str,
    entry: Option<&str>,
) -> io::Result<Option<(PathBuf, Vec<u8>)>> {
    let mut found = Vec::new();
    let is_meant = |folder: &PathBuf| entry.is_none_or(|entry| folder.ends_with(entry));
    for folder in all(root).into_iter().rev().filter(is_meant) {
        let folder = folder.join(asked.kind.word());
        for name in disk::names(root, &folder)? {
            if let Ok(doc) = Doc::new(asked.kind, Some(&name)) {
                found.push((folder.join(name), doc));
            }
        }
    }
    // Those that are equal stay in their order.
    found.sort_by_key(|(_, doc)| doc.id() != asked.id());
    for (whole, doc) in found {
        let file = doc.file(root);
        let bytes = disk::read(root, &whole.join(file.file_name().unwrap_or_default()))?;
        if let Some(bytes) = bytes.filter(|bytes| disk::version(bytes) == version) {
            return Ok(Some((whole, bytes)));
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
