//! Work that is not saved yet, in `drafts/<kind>/<id>.json`. It is kept as it is, with mistakes and all, for 30 days.
use super::{Doc, Kind, Refused, disk, kind};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub fn file(root: &Path, doc: &Doc) -> PathBuf {
    root.join("drafts")
        .join(doc.kind.word())
        .join(format!("{}.json", doc.id()))
}

pub fn read(root: &Path, doc: &Doc) -> Result<Vec<u8>, Refused> {
    let found = disk::read(root, &file(root, doc)).map_err(|e| disk::refused(&e))?;
    found.ok_or(Refused::Missing)
}

/// The last one counts: a draft is one window's own.
pub fn write(root: &Path, doc: &Doc, json: &[u8]) -> Result<(), Refused> {
    disk::write(root, &file(root, doc), json).map_err(|e| disk::refused(&e))
}

pub fn remove(root: &Path, doc: &Doc) -> Result<(), Refused> {
    match disk::remove(root, &file(root, doc)) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(disk::refused(&e)),
        _ => Ok(()),
    }
}

/// What is there. What has another name than the app gives is not the app's to take away.
pub fn docs(root: &Path) -> Vec<Doc> {
    let many = Kind::ALL.into_iter().filter(|k| k.many());
    many.flat_map(|kind| {
        let folder = root.join("drafts").join(kind.word());
        kind::listed(root, &folder, kind, ".json").unwrap_or_default()
    })
    .collect()
}

pub fn all(root: &Path) -> Vec<PathBuf> {
    let docs = docs(root).into_iter();
    docs.map(|doc| file(root, &doc)).collect()
}
