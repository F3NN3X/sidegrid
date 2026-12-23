//! Which documents a folder has once a start is over, without changing anything there: that goes on with a save or a restore that was cut
//! off, and until then a document can be somewhere else than in its place.
use super::{Doc, Kind, disk, kind, replaced, restore, text};
use std::collections::BTreeMap;
use std::io;
use std::path::Path;

/// Whether a save or a restore that was cut off still waits for its end.
pub fn is_cut_off(root: &Path) -> bool {
    restore::has_begun(root) || !replaced::marked(root).is_empty()
}

/// Every document by its path from the data folder down, with its version. None for one that can't be used: a start puts it aside.
pub fn documents(root: &Path) -> io::Result<BTreeMap<String, Option<String>>> {
    let marked = replaced::marked(root);
    let mut found = BTreeMap::new();
    for kind in Kind::ALL {
        let own = Doc::new(kind, None).ok();
        let place = own.as_ref().map_or("mine".into(), |doc| doc.place().file());
        let Some(base) = restore::leaves(root, &place)? else {
            continue;
        };
        let mut docs = match own {
            Some(own) => vec![own],
            None => {
                let end = if kind.is_item() { "" } else { ".json" };
                kind::listed(root, &base.join("mine").join(kind.word()), kind, end)?
            }
        };
        let others = marked.iter().filter(|doc| doc.kind == kind);
        docs.extend(others.cloned());
        for doc in docs {
            let file = doc.file(&base);
            // What is behind a link was never one of them.
            if disk::has_link(root, &file) {
                continue;
            }
            let bytes = match disk::read(root, &file)? {
                None => replaced::comes_back(root, &doc, &file)?,
                there => there,
            };
            if let Some(bytes) = bytes {
                let is_usable = text::usable(&bytes, doc.format()).is_ok();
                let version = is_usable.then(|| disk::version(&bytes));
                found.insert(doc.place().file(), version);
            }
        }
    }
    Ok(found)
}
