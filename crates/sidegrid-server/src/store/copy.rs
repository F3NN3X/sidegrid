//! A screen, a widget or a theme of the user's own, made from another one with all its files. It is put together where nobody looks for
//! one, and then moved to its place in one step: so it is whole, or not there at all.
use super::beside::{self, Beside};
use super::{Doc, Kind, Refused, Saved, Store, disk, lock, old_names, text, trash, tree};
use crate::themes;
use serde_json::Value;
use sidegrid_formats::installed::{self, Use};
use sidegrid_formats::screen::part_folder;
use sidegrid_formats::{Known, Level, check_document};
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// A stop in the middle leaves it here, and the next start takes it away.
const MADE: &str = "cache";

impl Store {
    /// `from` is a name as a screen has it, such as `sidegrid/cpu` or `mine/desk`. `change` is what the copy says otherwise, or why there is none.
    pub fn copy(
        &self,
        from: &str,
        to: &Doc,
        change: &dyn Fn(&Path, &mut Value) -> Result<(), Refused>,
    ) -> Result<Saved, Refused> {
        let _inside = self.enter_to_change()?;
        if !to.kind.is_item() {
            return Err(Refused::Missing);
        }
        self.is_free(to)?;
        self.change(|| {
            let root = &self.root;
            let made = disk::new_name(&root.join(MADE).join(to.id()));
            let done = self
                .fill(&made, from, to, change)
                .and_then(|doc| self.put_copy(&made, to, &doc));
            if done.is_err() && made.is_dir() {
                let _ = disk::remove(root, &made);
            }
            done
        })
    }

    /// The one that was thrown away in this version is there again as `doc`, with all that lay beside it. That is its old name, or another
    /// one when that is taken. `entry`: as [`Store::delete`] gave it.
    pub fn put_back(
        &self,
        doc: &Doc,
        version: &str,
        entry: Option<&str>,
    ) -> Result<Saved, Refused> {
        let _inside = self.enter_to_change()?;
        if !doc.kind.is_item() {
            return Err(Refused::Missing);
        }
        self.change(|| {
            let root = &self.root;
            let found = trash::find(root, doc, version, entry).map_err(|e| disk::refused(&e))?;
            let (whole, bytes) = found.ok_or(Refused::Missing)?;
            self.is_free(doc)?;
            // Before the theme: so nobody sees it without them, and nobody can save others for one that isn't there.
            let changes = self.put_changes_back(&whole, doc)?;
            let done = self.put_copy(&whole, doc, &bytes).inspect_err(|_| {
                if let Some((changes, ..)) = &changes {
                    let _ = disk::remove(root, &changes.file(root));
                }
            })?;
            if let Some((changes, version, old)) = changes {
                self.watch.saved_one(&changes, &version);
                let _ = disk::remove(root, &old);
                trash::leave(root, &old);
            }
            trash::leave(root, &whole);
            Ok(done)
        })
    }

    /// The document of the one that was thrown away in this version, as [`Self::put_back`] brings it back.
    pub fn thrown_away(
        &self,
        doc: &Doc,
        version: &str,
        entry: Option<&str>,
    ) -> Result<Vec<u8>, Refused> {
        let _inside = self.enter();
        let found = trash::find(&self.root, doc, version, entry).map_err(|e| disk::refused(&e))?;
        found.map(|(_, bytes)| bytes).ok_or(Refused::Missing)
    }

    /// What was changed in the theme that lies there, for the name it gets. Gives also its version, and where the old one is.
    fn put_changes_back(
        &self,
        whole: &Path,
        theme: &Doc,
    ) -> Result<Option<(Doc, String, PathBuf)>, Refused> {
        let failed = |e: io::Error| disk::refused(&e);
        let root = &self.root;
        let Some((changes, old)) = theme.changes().zip(trash::changes_with(whole)) else {
            return Ok(None);
        };
        let Some(mut bytes) = disk::read(root, &old).map_err(failed)? else {
            return Ok(None);
        };
        if let Ok(mut doc) = serde_json::from_slice::<Value>(&bytes)
            && doc["theme"] != changes.id()
            && doc.is_object()
        {
            doc["theme"] = changes.id().into();
            bytes = tree::saved(doc.to_string().as_bytes());
        }
        let file = changes.file(root);
        let new = disk::make_new(root, &file, &bytes).map_err(failed)?;
        disk::take(root, &new, &file).map_err(|e| {
            let _ = disk::remove(root, &new);
            match e.kind() {
                io::ErrorKind::AlreadyExists => Refused::Stale(None),
                _ => failed(e),
            }
        })?;
        Ok(Some((changes, disk::version(&bytes), old)))
    }

    /// Nothing may be where it goes, also no folder without a document.
    fn is_free(&self, to: &Doc) -> Result<(), Refused> {
        if disk::is_missing(&to.whole(&self.root)) {
            return Ok(());
        }
        let own = self.own(to);
        let _own = lock(&own);
        let now = self.bytes(to)?;
        Err(Refused::Stale(now.as_deref().map(disk::version)))
    }

    /// Puts it together in this folder, all the way on the disk. Gives its document.
    fn fill(
        &self,
        made: &Path,
        from: &str,
        to: &Doc,
        change: &dyn Fn(&Path, &mut Value) -> Result<(), Refused>,
    ) -> Result<Vec<u8>, Refused> {
        let (package, id) = from.split_once('/').ok_or(Refused::Name)?;
        let root = &self.root;
        let failed = |e: io::Error| disk::refused(&e);
        let write = |name: &str, bytes: &mut dyn io::Read| {
            let file = made.join(name);
            std::fs::create_dir_all(file.parent().unwrap_or(made))?;
            io::copy(bytes, &mut File::create_new(file)?).map(drop)
        };
        let copied = |all: Vec<Beside>| {
            let mut all = all.into_iter();
            all.try_for_each(|one| write(&one.name, &mut disk::retry(|| File::open(&one.path))?))
        };
        let document = |folder: &Path| {
            let name = to.file(root);
            let name = name.file_name().unwrap_or_default();
            let read = disk::read(root, &folder.join(name)).map_err(failed)?;
            read.ok_or(Refused::Missing)
        };
        disk::make_folder(root, made).map_err(failed)?;
        let bytes = match package {
            "sidegrid" => {
                for (name, mut bytes) in built_in_files(to.kind, id) {
                    write(name, &mut bytes).map_err(failed)?;
                }
                let doc = built_in(to.kind, id).ok_or(Refused::Missing)?;
                doc.to_string().into_bytes()
            }
            "mine" => {
                let from = Doc::new(to.kind, Some(id))?;
                let own = self.own(&from);
                let _own = lock(&own);
                let bytes = self.bytes(&from)?.ok_or(Refused::Missing)?;
                let all = beside::all(root, &from.whole(root), to.kind);
                all.and_then(copied).map_err(failed)?;
                bytes
            }
            _ => {
                let folder = part_folder(root, from, to.kind.word()).ok_or(Refused::Name)?;
                if installed::state(root, package) != Use::Yes {
                    return Err(Refused::Missing);
                }
                let bytes = document(&folder)?;
                // A package keeps the names it was signed with. The copy is the user's own.
                let bytes = old_names::renamed(root, to.kind, &bytes).unwrap_or(bytes);
                let all = beside::all(root, &folder, to.kind);
                all.and_then(copied).map_err(failed)?;
                bytes
            }
        };
        let old = text::usable(&bytes, to.format())
            .map_err(|why| Refused::Broken(why, disk::version(&bytes)))?;
        let mut new = old.clone();
        change(root, &mut new)?;
        // As it is written there, when nothing in it is another one.
        let same = new == old;
        let bytes = tree::saved(&if same {
            bytes
        } else {
            new.to_string().into_bytes()
        });
        let file = to.file(root);
        let name = file.file_name().unwrap_or_default();
        File::create_new(made.join(name))
            .and_then(|mut file| file.write_all(&bytes))
            .and_then(|()| disk::flush(made))
            .map_err(failed)?;
        Ok(bytes)
    }

    fn put_copy(&self, made: &Path, to: &Doc, bytes: &[u8]) -> Result<Saved, Refused> {
        let root = &self.root;
        self.is_free(to)?;
        let own = self.own(to);
        let _own = lock(&own);
        let whole = to.whole(root);
        disk::take(root, made, &whole).map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => Refused::Stale(None),
            _ => disk::refused(&e),
        })?;
        let version = disk::version(bytes);
        self.watch.saved_whole(root, to, &version);
        let doc: Value = serde_json::from_slice(bytes).unwrap_or_default();
        let mut findings = check_document(root, to.place(), &doc);
        // What was wrong with what it is made from is told, and stops nothing.
        let errors = findings.iter_mut().filter(|f| f.level == Level::Error);
        errors.for_each(|f| f.level = Level::Warning);
        Ok(Saved {
            version,
            findings,
            copy: None,
            renamed: None,
        })
    }
}

/// One of those that come with Sidegrid.
fn built_in(kind: Kind, id: &str) -> Option<&'static Value> {
    let known = Known::builtin();
    match kind {
        Kind::Screens => known.screens.get(id),
        Kind::Widgets => known.widgets.get(id),
        Kind::Themes => known.themes.get(id),
        _ => None,
    }
}

/// What lies beside it. Only a theme that comes with Sidegrid has anything there.
pub fn built_in_files(kind: Kind, id: &str) -> impl Iterator<Item = (&'static str, &'static [u8])> {
    let all = themes::built_in(id).filter(move |_| kind == Kind::Themes);
    all.filter(|(name, _)| *name != "theme.json")
}
