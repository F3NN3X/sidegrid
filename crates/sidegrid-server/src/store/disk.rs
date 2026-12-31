//! Reading and writing one file so that a stop at any moment leaves the old one or the new one, whole.
use super::Refused;
use crate::pc::file::{move_new, replace};
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{PoisonError, RwLock};
use std::time::{Duration, Instant};

/// How the name of a file ends that is not in its place yet.
pub const NEW: &str = ".new";

const TRIES: u32 = 10;
const FIRST_WAIT: Duration = Duration::from_millis(5);
const LONGEST_WAIT: Duration = Duration::from_millis(50);
/// A folder is only opened with this.
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
/// How long a save waits for a file that another program holds.
pub const PATIENCE: Duration = Duration::from_secs(2);

/// Whether Windows says no for now: denied (5), in use (32) or locked (33). An indexer or a virus scanner often holds a file for a moment that was just written.
pub fn passing(e: &io::Error) -> bool {
    matches!(e.raw_os_error(), Some(5 | 32 | 33))
}

/// Tries again, for less than half a second in all, while Windows says no for now.
pub fn retry<T>(mut attempt: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut wait = FIRST_WAIT;
    for _ in 1..TRIES {
        match attempt() {
            Err(e) if passing(&e) => {
                std::thread::sleep(wait);
                wait = (wait * 2).min(LONGEST_WAIT);
            }
            done => return done,
        }
    }
    attempt()
}

/// Tries again until [`PATIENCE`] is over.
pub fn patiently<T>(mut attempt: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let began = Instant::now();
    loop {
        match attempt() {
            Err(e) if passing(&e) && began.elapsed() < PATIENCE => std::thread::sleep(LONGEST_WAIT),
            done => return done,
        }
    }
}

/// What a failed read or write comes down to for whoever asked for it.
pub fn refused(e: &io::Error) -> Refused {
    match e.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Refused::Full,
        ErrorKind::ReadOnlyFilesystem => Refused::ReadOnly,
        _ if is_link(e) => Refused::Link,
        _ if passing(e) => Refused::Busy,
        _ => Refused::Failed(e.to_string()),
    }
}

/// Something on the way to a file is a link.
#[derive(Debug)]
struct Link;

impl std::fmt::Display for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a link leads there")
    }
}

impl std::error::Error for Link {}

fn is_link(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|inner| inner.is::<Link>())
}

/// Whether anything from the data folder down to this file is a link or a junction. What lies behind one is not ours to read,
/// write or take away.
pub fn has_link(root: &Path, file: &Path) -> bool {
    file.ancestors()
        .take_while(|p| *p != root)
        .any(|p| fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink()))
}

fn no_link(root: &Path, file: &Path) -> io::Result<()> {
    if !file.starts_with(root) || has_link(root, file) {
        return Err(io::Error::other(Link));
    }
    Ok(())
}

/// None when it isn't there. Anything else that keeps it from being read is an error, never taken for "not there".
pub fn read(root: &Path, file: &Path) -> io::Result<Option<Vec<u8>>> {
    no_link(root, file)?;
    match retry(|| fs::read(file)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// What the server keeps for itself in this file, and the default when it can't be read, whatever the reason. Not for a document of the
/// user: there a failed read is told.
pub fn cached<T: DeserializeOwned + Default>(root: &Path, file: &str) -> T {
    let bytes = read(root, &root.join(file)).ok().flatten();
    let kept = bytes.and_then(|bytes| serde_json::from_slice(&bytes).ok());
    kept.unwrap_or_default()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// None when it isn't that.
pub fn from_hex(hex: &str) -> Option<Vec<u8>> {
    let digits = hex.chars().map(|c| Some(c.to_digit(16)? as u8));
    let digits = digits.collect::<Option<Vec<u8>>>();
    let digits = digits.filter(|d| d.len().is_multiple_of(2))?;
    let (pairs, _) = digits.as_chunks::<2>();
    Some(pairs.iter().map(|[high, low]| high << 4 | low).collect())
}

/// The version of a document: it changes with every byte, whoever wrote it.
pub fn version(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes)[..16])
}

/// A name beside this one that was never given before. What has it isn't in its place yet, and goes at the next start.
pub fn new_name(file: &Path) -> PathBuf {
    static MADE: AtomicU32 = AtomicU32::new(0);
    let made = MADE.fetch_add(1, Ordering::Relaxed);
    file.with_file_name(format!("{}{}-{made}{NEW}", front(file), std::process::id()))
}

/// Makes a folder with those above it, when no link leads there.
pub fn make_folder(root: &Path, folder: &Path) -> io::Result<()> {
    no_link(root, folder)?;
    fs::create_dir_all(folder)
}

/// The bytes in a new file beside the one they are for, all the way on the disk.
pub fn make_new(root: &Path, file: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    no_link(root, file)?;
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = new_name(file);
    let written = File::create_new(&new).and_then(|mut out| {
        #[cfg(test)]
        full::check(&mut out, bytes)?;
        out.write_all(bytes)?;
        out.sync_all()
    });
    written.map(|()| new.clone()).inspect_err(|_| {
        let _ = fs::remove_file(&new);
    })
}

/// How the name of a new file for this one begins.
fn front(file: &Path) -> String {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    format!(".{name}.")
}

/// Whether this is a name [`new_name`] gives: a dot, the file's name, two numbers and the end.
pub fn is_new(name: &str) -> bool {
    let number = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    name.strip_suffix(NEW)
        .and_then(|n| n.strip_prefix('.')?.rsplit_once('.'))
        .and_then(|(_, numbers)| numbers.split_once('-'))
        .is_some_and(|(process, made)| number(process) && number(made))
}

/// Writes one of the app's own files: what was in it is of no use to anyone. A document goes through `replaced`.
pub fn write(root: &Path, file: &Path, bytes: &[u8]) -> io::Result<()> {
    let new = make_new(root, file, bytes)?;
    retry(|| fs::rename(&new, file)).inspect_err(|_| {
        let _ = fs::remove_file(&new);
    })
}

/// Makes the folder a file is going to, when no link leads to either.
fn make_way(root: &Path, from: &Path, to: &Path) -> io::Result<()> {
    no_link(root, from)?;
    no_link(root, to)?;
    to.parent().map_or(Ok(()), fs::create_dir_all)
}

/// Moves a file or a folder to a place where nothing is yet.
pub fn take(root: &Path, from: &Path, to: &Path) -> io::Result<()> {
    make_way(root, from, to)?;
    retry(|| move_new(from, to))
}

/// Whether this is a link or a junction itself, wherever it leads.
pub fn is_link_itself(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

/// The same as [`take`] for something that can be a link itself: then the link is moved, and what it leads to stays where it is.
pub fn take_itself(root: &Path, from: &Path, to: &Path) -> io::Result<()> {
    make_way(root, from.parent().unwrap_or(root), to)?;
    retry(|| move_new(from, to))
}

/// The same as [`remove`] for something that can be a link itself: then only the link goes.
pub fn remove_itself(root: &Path, path: &Path) -> io::Result<()> {
    if !is_link_itself(path) {
        return remove(root, path);
    }
    no_link(root, path.parent().unwrap_or(root))?;
    // One to a folder goes as an empty folder does.
    retry(|| fs::remove_dir(path).or_else(|_| fs::remove_file(path)))
}

/// A network drive or a stick can be without what was asked for: not a function (1, 120), not supported (50), not right there (87).
fn is_without(e: &io::Error) -> bool {
    matches!(e.raw_os_error(), Some(1 | 50 | 87 | 120))
}

/// Held while a document is between its two moves, and by who may miss none of them for one look into a folder.
pub static MOVES: RwLock<()> = RwLock::new(());

/// The names in a folder, with those of the documents that are replaced at this moment.
pub fn whole_names(root: &Path, folder: &Path) -> io::Result<Vec<String>> {
    let _still = MOVES.write().unwrap_or_else(PoisonError::into_inner);
    names(root, folder)
}

/// Puts `new` in the place of `file`, which goes to `old`. One attempt: whoever asks looks at what is there before the next.
pub fn exchange(root: &Path, file: &Path, new: &Path, old: &Path) -> io::Result<()> {
    make_way(root, file, old)?;
    let _moves = MOVES.read().unwrap_or_else(PoisonError::into_inner);
    match replace(file, new, old) {
        Err(e) if is_without(&e) => {
            move_new(file, old)?;
            move_new(new, file)
        }
        done => done,
    }
}

/// Everything in a folder, all the way on the disk.
pub fn flush(folder: &Path) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            flush(&path)?;
        } else {
            retry(|| File::options().write(true).open(&path))?.sync_all()?;
        }
    }
    let mut open = File::options();
    open.write(true).custom_flags(FILE_FLAG_BACKUP_SEMANTICS);
    // The files are on the disk by now. That a folder is too can't be had everywhere, and is no reason to do nothing.
    match retry(|| open.open(folder))?.sync_all() {
        Err(e) if is_without(&e) => Ok(()),
        done => done,
    }
}

/// Whether there is no such file. One that can't be looked at is there.
pub fn is_missing(file: &Path) -> bool {
    fs::symlink_metadata(file).is_err_and(|e| e.kind() == ErrorKind::NotFound)
}

/// Takes away a file or a folder with all that is in it. A link in it goes, and what it leads to stays.
pub fn remove(root: &Path, path: &Path) -> io::Result<()> {
    no_link(root, path)?;
    if path.is_dir() {
        retry(|| fs::remove_dir_all(path))
    } else {
        retry(|| fs::remove_file(path))
    }
}

/// Takes away a folder and those above it, up to `within`, as long as there is nothing in them.
pub fn remove_empty(within: &Path, folder: &Path) {
    for folder in folder.ancestors().take_while(|p| *p != within) {
        if fs::remove_dir(folder).is_err() {
            return;
        }
    }
}

/// A folder that is new, named by the time, with a number when there is one already.
pub fn new_folder(root: &Path, within: &Path, stamp: &str, end: &str) -> io::Result<PathBuf> {
    no_link(root, within)?;
    fs::create_dir_all(within)?;
    let mut number = 1;
    loop {
        // Two digits, so the names stay in order.
        let name = match number {
            1 => format!("{stamp}{end}"),
            n => format!("{stamp}-{n:02}{end}"),
        };
        match fs::create_dir(within.join(&name)) {
            Ok(()) => return Ok(within.join(name)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => number += 1,
            Err(e) => return Err(e),
        }
    }
}

/// The names in a folder, in order. None are given when it is not there.
pub fn names(root: &Path, folder: &Path) -> io::Result<Vec<String>> {
    Ok(listed(root, folder)?.into_iter().map(|one| one.0).collect())
}

/// The same with what the listing itself says of each: Windows gives kind, size and time with the name, and nothing is asked twice.
pub fn listed(root: &Path, folder: &Path) -> io::Result<Vec<(String, fs::Metadata)>> {
    if folder != root {
        no_link(root, folder)?;
    }
    let listed = match fs::read_dir(folder) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        listed => listed?,
    };
    let mut all = listed
        .map(|e| {
            let e = e?;
            Ok((e.file_name().to_string_lossy().to_string(), e.metadata()?))
        })
        .collect::<io::Result<Vec<_>>>()?;
    all.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(all)
}

/// Takes away what a stop halfway left behind: new files that never came in their place. Nobody was told they were saved.
pub fn sweep(root: &Path, folder: &Path, deep: usize) {
    for name in names(root, folder).unwrap_or_default() {
        let path = folder.join(&name);
        if is_new(&name) {
            let _ = remove(root, &path);
        } else if deep > 0 && path.is_dir() {
            sweep(root, &path, deep - 1);
        }
    }
}

/// For the tests: a disk that takes a part of a file and is full then, as long as that is wanted in this thread.
#[cfg(test)]
pub mod full {
    use std::cell::Cell;
    use std::io::{self, ErrorKind, Write};

    thread_local!(static IS_FULL: Cell<bool> = const { Cell::new(false) });

    pub fn now(is_full: bool) {
        IS_FULL.set(is_full);
    }

    pub fn check(out: &mut impl Write, bytes: &[u8]) -> io::Result<()> {
        if IS_FULL.get() {
            out.write_all(&bytes[..bytes.len() / 2])?;
            return Err(ErrorKind::StorageFull.into());
        }
        Ok(())
    }
}
