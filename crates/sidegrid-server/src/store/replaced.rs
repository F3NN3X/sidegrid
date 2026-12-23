//! Putting a changed document in the place of the old one, which goes to `state/replaced/<document>/` in the same step. Whatever
//! another program wrote in the meantime is still there.
//!
//! Windows does that step in two, so a mark in `state/replacing/` names the files first. With a mark and no file, the document is
//! neither gone nor empty: it is put back, by the next that reads it or at the next start.
use super::{Doc, Kind, MadeFrom, Refused, disk, secrets};
use crate::{clock, log};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const FOLDER: &str = "state/replaced";
const MARKS: &str = "state/replacing";
/// The last ones of each document.
const KEPT: usize = 20;
/// The end of the name of one that was changed by hand while it was replaced. Those are not counted with the others.
const BY_HAND: &str = "-by-hand";
/// The same, once the user knows of it.
const SEEN: &str = "-by-hand-seen";
const AGAIN: Duration = Duration::from_millis(25);

/// What a mark says: the names of the files, and the version the change was made from.
#[derive(Serialize, Deserialize)]
struct Mark {
    new: String,
    old: String,
    from: String,
}

/// Where the replaced one is now.
#[derive(Debug, Default)]
pub struct Old {
    /// None when there was none, or nothing in it is worth keeping.
    pub path: Option<PathBuf>,
    /// It is another one than the change was made from.
    pub by_hand: bool,
}

/// One that was changed by hand while it was replaced.
pub struct Copy {
    /// Whose it is, from the data folder down.
    pub file: String,
    pub now: String,
}

fn folder(root: &Path, doc: &Doc) -> PathBuf {
    root.join(FOLDER).join(doc.kind.word()).join(doc.id())
}

fn mark_of(root: &Path, doc: &Doc) -> PathBuf {
    root.join(MARKS).join(format!("{}.json", doc.name()))
}

/// The number a name begins with. None for a name that is not given here.
fn number(name: &str) -> Option<u64> {
    let (number, rest) = name.strip_suffix(".json")?.split_once('-')?;
    let ends = [SEEN, BY_HAND];
    let rest = ends
        .iter()
        .find_map(|e| rest.strip_suffix(e))
        .unwrap_or(rest);
    let stamp = rest.split_once('.').map_or(rest, |(stamp, _)| stamp);
    clock::is_stamp(stamp)
        .then(|| number.parse().ok())
        .flatten()
}

/// The beginning of a version, as it is in the name of a copy.
fn tag(version: &str) -> &str {
    version.get(..8).unwrap_or(version)
}

/// Whether a copy is another text than its name says. A program that had the document open can write to it long after.
fn was_written(root: &Path, copy: &Path) -> bool {
    let name = copy.file_name().unwrap_or_default().to_string_lossy();
    let said = name.split('.').nth(1).filter(|_| !name.contains(BY_HAND));
    let now = version(root, copy).ok().flatten();
    matches!((said, now), (Some(said), Some(now)) if said != "json" && said != tag(&now))
}

/// What is there of this document, the oldest first.
fn all(root: &Path, folder: &Path) -> Vec<(u64, String)> {
    let names = disk::names(root, folder).unwrap_or_default().into_iter();
    let mut all: Vec<_> = names.filter_map(|n| Some((number(&n)?, n))).collect();
    all.sort();
    all
}

fn version(root: &Path, path: &Path) -> std::io::Result<Option<String>> {
    let bytes = disk::read(root, path)?;
    Ok(bytes.as_deref().map(disk::version))
}

/// Puts `new` in the place of the document, when it is still the one the change was made from. While another program holds one of the
/// files it waits, and when that takes too long everything is as it was.
pub fn put(root: &Path, doc: &Doc, new: &Path, from: &MadeFrom) -> Result<Old, Refused> {
    let drop_new = |why: Refused| {
        let _ = disk::remove(root, new);
        why
    };
    match from {
        MadeFrom::Nothing => first(root, doc, new).map_err(drop_new),
        MadeFrom::Version(from) => {
            let mark = begin(root, doc, new, from).map_err(drop_new)?;
            let done = exchange(root, doc, &mark);
            if done.is_err() && disk::is_missing(&doc.file(root)) {
                recover(root, doc)?;
            }
            let old = finish(root, doc, &mark);
            done.map(|()| old)
        }
    }
}

fn first(root: &Path, doc: &Doc, new: &Path) -> Result<Old, Refused> {
    let file = doc.file(root);
    match disk::patiently(|| disk::take(root, new, &file)) {
        Ok(()) => Ok(Old::default()),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            let now = version(root, &file).map_err(|e| disk::refused(&e))?;
            Err(Refused::Stale(now))
        }
        Err(e) => Err(disk::refused(&e)),
    }
}

/// Writes the mark.
fn begin(root: &Path, doc: &Doc, new: &Path, from: &str) -> Result<Mark, Refused> {
    let last = all(root, &folder(root, doc)).pop();
    if let Some((_, name)) = &last {
        look_again(root, &folder(root, doc).join(name));
    }
    let last = last.map_or(0, |(n, _)| n);
    let new = new.file_name().unwrap_or_default().to_string_lossy();
    let mark = Mark {
        new: new.to_string(),
        old: format!(
            "{:06}-{}.{}.json",
            last + 1,
            clock::stamp(clock::now()),
            tag(from)
        ),
        from: from.to_string(),
    };
    let json = serde_json::to_vec(&mark).map_err(|e| Refused::Failed(e.to_string()))?;
    disk::write(root, &mark_of(root, doc), &json).map_err(|e| disk::refused(&e))?;
    Ok(mark)
}

/// The new file and the place for the old one.
fn paths(root: &Path, doc: &Doc, mark: &Mark) -> (PathBuf, PathBuf) {
    let new = doc.file(root).with_file_name(&mark.new);
    (new, folder(root, doc).join(&mark.old))
}

fn exchange(root: &Path, doc: &Doc, mark: &Mark) -> Result<(), Refused> {
    let file = doc.file(root);
    let (new, old) = paths(root, doc, mark);
    let began = Instant::now();
    loop {
        // What is there is looked at before every attempt: it can be another one since the last.
        let done = match version(root, &file) {
            Ok(None) if disk::is_missing(&old) => return Err(Refused::Stale(None)),
            // The old one has gone to its place, and the new one could not follow.
            Ok(None) => disk::take(root, &new, &file),
            Ok(now) if now.as_ref() != Some(&mark.from) => return Err(Refused::Stale(now)),
            Ok(_) => disk::exchange(root, &file, &new, &old),
            Err(e) => Err(e),
        };
        let Err(e) = done else {
            return Ok(());
        };
        let changed = matches!(e.kind(), ErrorKind::NotFound | ErrorKind::AlreadyExists);
        if !(disk::passing(&e) || changed) || began.elapsed() >= disk::PATIENCE {
            return Err(disk::refused(&e));
        }
        std::thread::sleep(AGAIN);
    }
}

/// With a file in place: looks at the one that was replaced, and takes the mark away.
fn finish(root: &Path, doc: &Doc, mark: &Mark) -> Old {
    let (new, path) = paths(root, doc, mark);
    let mut old = Old::default();
    if !disk::is_missing(&path) {
        // A program that had it open can have written to it until now.
        old.by_hand = version(root, &path).is_ok_and(|now| now.as_ref() != Some(&mark.from));
        old.path = Some(if old.by_hand {
            by_hand(root, &path)
        } else {
            path
        });
    }
    if doc.kind == Kind::Connections {
        old.path = old.path.and_then(|path| {
            let Some((copy, path)) = blank(root, &path) else {
                return Some(path);
            };
            let now = disk::read(root, &doc.file(root)).ok().flatten();
            let now = now.and_then(|json| secrets::blanked(root, &json));
            // Nothing but a secret is another one now.
            let same = !old.by_hand && now.is_some_and(|(now, _)| now == copy);
            (!same || disk::remove(root, &path).is_err()).then_some(path)
        });
    }
    let _ = disk::remove(root, &new);
    if let Err(e) = disk::remove(root, &mark_of(root, doc))
        && e.kind() != ErrorKind::NotFound
    {
        log::say(&format!("the mark of {} stays: {e}", doc.name()));
    }
    clear(root, &folder(root, doc));
    old
}

/// Gives one its name that says it was changed by hand.
fn by_hand(root: &Path, path: &Path) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let name = name.strip_suffix(".json").unwrap_or(&name);
    let kept = path.with_file_name(format!("{name}{BY_HAND}.json"));
    match disk::take(root, path, &kept) {
        Ok(()) => {
            log::say(&format!("a change by hand is kept as {}", kept.display()));
            kept
        }
        Err(_) => path.to_path_buf(),
    }
}

/// Takes the secrets out of a copy of the connections, and gives what is in it then and where it is. It is written over in place: a
/// program that still has it open writes to the same file.
fn blank(root: &Path, copy: &Path) -> Option<(Vec<u8>, PathBuf)> {
    let json = disk::read(root, copy).ok()??;
    let (blank, _) = secrets::blanked(root, &json)?;
    if blank != json
        && let Err(e) = disk::retry(|| fs::write(copy, &blank))
    {
        log::say(&format!("{} still has secrets in it: {e}", copy.display()));
    }
    let name = copy.file_name().unwrap_or_default().to_string_lossy();
    let version = disk::version(&blank);
    if name.contains(BY_HAND) || name.split('.').nth(1) == Some(tag(&version)) {
        return Some((blank, copy.to_path_buf()));
    }
    let stamp = name.split('.').next().unwrap_or_default();
    let named = copy.with_file_name(format!("{stamp}.{}.json", tag(&version)));
    let moved = disk::take(root, copy, &named);
    Some((
        blank,
        if moved.is_ok() {
            named
        } else {
            copy.to_path_buf()
        },
    ))
}

/// At the start: the copies of the connections that a stop left with their secrets. With a mark one of them can be the only file there
/// is, and it is blanked when that write is finished.
pub fn blank_all(root: &Path) {
    let Some(doc) = Doc::named(Kind::Connections.word()) else {
        return;
    };
    if !disk::is_missing(&mark_of(root, &doc)) {
        return;
    }
    let folder = folder(root, &doc);
    for (_, name) in all(root, &folder) {
        blank(root, &folder.join(name));
    }
}

/// Keeps a copy that was written to since as one that was changed by hand. Whether it was.
fn look_again(root: &Path, copy: &Path) -> bool {
    let written = was_written(root, copy);
    if written {
        by_hand(root, copy);
    }
    written
}

/// Takes away all but the last ones. They have each been replaced twenty times since.
fn clear(root: &Path, folder: &Path) {
    let mut all = all(root, folder);
    all.retain(|(_, name)| !name.contains(BY_HAND));
    let many = all.len().saturating_sub(KEPT);
    for (_, name) in all.into_iter().take(many) {
        let copy = folder.join(name);
        if !look_again(root, &copy) {
            let _ = disk::remove(root, &copy);
        }
    }
}

/// Keeps the script of a widget as it was before it is written over, with the last ones before it.
pub fn keep_script(root: &Path, widget: &Doc, script: &[u8]) -> std::io::Result<()> {
    keep_of(root, widget, "script", "js", script)
}

/// The same for work that isn't saved yet.
pub fn keep_draft(root: &Path, doc: &Doc, draft: &[u8]) -> std::io::Result<()> {
    keep_of(root, doc, "draft", "json", draft)
}

fn keep_of(root: &Path, doc: &Doc, what: &str, end: &str, bytes: &[u8]) -> std::io::Result<()> {
    let folder = folder(root, doc).join(what);
    let names = disk::names(root, &folder)?;
    let number = |name: &String| name.split_once('-')?.0.parse::<u64>().ok();
    let next = names.iter().filter_map(number).max().unwrap_or(0) + 1;
    let name = format!("{next:06}-{}.{end}", clock::stamp(clock::now()));
    disk::write(root, &folder.join(name), bytes)?;
    for old in names.iter().take((names.len() + 1).saturating_sub(KEPT)) {
        let _ = disk::remove(root, &folder.join(old));
    }
    Ok(())
}

/// What a mark says. None for one that nobody here wrote like this: the names in it are given here, and are no paths.
fn read_mark(json: &[u8]) -> Option<Mark> {
    let is_name = |name: &str| !name.contains(['/', '\\', ':']);
    let mark: Mark = serde_json::from_slice(json).ok()?;
    let is_ours = disk::is_new(&mark.new) && number(&mark.old).is_some();
    (is_ours && is_name(&mark.new) && is_name(&mark.old)).then_some(mark)
}

/// What [`recover`] puts in the place of a document that has no file, without doing it. `file` is where that is missing.
pub fn comes_back(root: &Path, doc: &Doc, file: &Path) -> std::io::Result<Option<Vec<u8>>> {
    let mark = disk::read(root, &mark_of(root, doc))?;
    let Some(mark) = mark.and_then(|json| read_mark(&json)) else {
        return Ok(None);
    };
    if disk::is_missing(&file.with_file_name(&mark.new)) {
        return Ok(None);
    }
    disk::read(root, &folder(root, doc).join(&mark.old))
}

/// The documents that have a mark.
pub fn marked(root: &Path) -> Vec<Doc> {
    let names = disk::names(root, &root.join(MARKS)).unwrap_or_default();
    let names = names.iter().filter_map(|n| n.strip_suffix(".json"));
    names.filter_map(Doc::named).collect()
}

/// Goes on with a write that was cut off: a document that lost its file gets the old one back, or the new one when the old one is held.
/// An error is a document that has no file for now.
pub fn recover(root: &Path, doc: &Doc) -> Result<(), Refused> {
    let file = doc.file(root);
    let refused = |e: std::io::Error| disk::refused(&e);
    let Some(json) = disk::read(root, &mark_of(root, doc)).map_err(refused)? else {
        return Ok(());
    };
    let Some(mark) = read_mark(&json) else {
        let _ = disk::remove(root, &mark_of(root, doc));
        return Ok(());
    };
    let (new, old) = paths(root, doc, &mark);
    // Once the new one is in place it isn't here any more: then the document was thrown away since. And without an old one it was
    // never moved from here.
    if disk::is_missing(&file) && !disk::is_missing(&new) && !disk::is_missing(&old) {
        let back = disk::take(root, &old, &file).or_else(|e| {
            let same = version(root, &old).is_ok_and(|v| v.as_ref() == Some(&mark.from));
            if same {
                disk::take(root, &new, &file)
            } else {
                Err(e)
            }
        });
        match back {
            Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(refused(e)),
            _ => log::say(&format!("{} is brought back", file.display())),
        }
    }
    finish(root, doc, &mark);
    Ok(())
}

/// Every copy that was changed by hand, by its path, with whose it is.
fn every_by_hand(root: &Path) -> Vec<(PathBuf, Doc)> {
    let mut found = Vec::new();
    for kind in Kind::ALL {
        let folder = root.join(FOLDER).join(kind.word());
        let docs = if kind.many() {
            super::kind::listed(root, &folder, kind, "").unwrap_or_default()
        } else {
            Doc::new(kind, None).into_iter().collect()
        };
        for doc in docs {
            let folder = self::folder(root, &doc);
            let names = all(root, &folder).into_iter().map(|(_, name)| name);
            let by_hand = names.filter(|n| n.contains(BY_HAND));
            found.extend(by_hand.map(|n| (folder.join(n), doc.clone())));
        }
    }
    found
}

/// Those that were changed by hand, which go after their days.
pub fn all_by_hand(root: &Path) -> Vec<PathBuf> {
    let all = every_by_hand(root).into_iter();
    all.map(|(path, _)| path).collect()
}

/// Those the user doesn't know of yet.
pub fn copies(root: &Path) -> Vec<Copy> {
    let all = every_by_hand(root).into_iter();
    let end = format!("{BY_HAND}.json");
    let new = all.filter(|(path, _)| path.to_string_lossy().ends_with(&end));
    new.map(|(path, doc)| Copy {
        file: doc.place().file(),
        now: super::aside::within(root, &path),
    })
    .collect()
}

/// The user knows of this one now. It stays where it is for its days.
pub fn seen(root: &Path, now: &str) -> Result<(), Refused> {
    let copy = copies(root).into_iter().find(|c| c.now == now);
    let path = root.join(copy.ok_or(Refused::Missing)?.now);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let name = name
        .strip_suffix(&format!("{BY_HAND}.json"))
        .unwrap_or(&name);
    let to = path.with_file_name(format!("{name}{SEEN}.json"));
    disk::take(root, &path, &to).map_err(|e| disk::refused(&e))
}
