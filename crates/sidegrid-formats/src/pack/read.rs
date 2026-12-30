//! Reading a `.sidegrid` file back: safely, into a folder of its own, and then as any package is read.
//!
//! Only what is a known part of a package, spelled exactly, comes in. Everything about an entry that the archive says is held
//! to what is found when it is unpacked, or is not believed at all.
use super::digest::digest;
use super::entry::{folded, problem};
use super::{EXTENSION, Limits, PACKAGE};
use crate::finding::{Level, Report, Rule, Sink};
use crate::known::Known;
use crate::package::{Folder, Setup, check_with, is_link};
use std::collections::{BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{self, BufReader, Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use zip::{CompressionMethod, System, ZipArchive};

const PREFIX: &str = "sidegrid-unpack-";
const LOCK: &str = ".lock";
/// The list of its files that a zip has at its end is read whole. No package and no backup has a longer one.
const LONGEST_LIST: u32 = 32 * 1024 * 1024;
/// A folder with no lock in it is one that is just being made, until it is this old.
const YOUNG: Duration = Duration::from_secs(3600);
/// A lock is held by then, where making it and holding it are two steps.
const LOCKED: Duration = Duration::from_secs(60);

/// A folder made new for one unpacking. It holds a lock that only the program that made it can hold, so a later program can tell
/// a folder that is in use from one that was left behind. It is removed when it is dropped, whatever happened in between.
struct Scratch {
    path: PathBuf,
    lock: Option<File>,
}

#[cfg(windows)]
fn exclusive(options: &mut fs::OpenOptions) -> &mut fs::OpenOptions {
    use std::os::windows::fs::OpenOptionsExt;
    options.share_mode(0)
}

#[cfg(not(windows))]
fn exclusive(options: &mut fs::OpenOptions) -> &mut fs::OpenOptions {
    options
}

/// Whether the program that made this folder may still be using it.
fn in_use(dir: &Path) -> bool {
    let age = fs::metadata(dir)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok());
    let lock = dir.join(LOCK);
    if lock.is_file() {
        // Elsewhere than on Windows it is locked a moment after it is made.
        if !cfg!(windows) && age.is_none_or(|age| age < LOCKED) {
            return true;
        }
        // Nobody else can open it while its owner holds it, or lock it.
        let is_free = exclusive(fs::OpenOptions::new().read(true))
            .open(&lock)
            .is_ok_and(|lock| cfg!(windows) || lock.try_lock().is_ok());
        return !is_free;
    }
    age.is_none_or(|age| age < YOUNG)
}

/// Whether the name is exactly one this program gives: `sidegrid-unpack-<pid>-<nanos>-<n>`, and nothing else.
fn ours(name: &str) -> bool {
    name.strip_prefix(PREFIX).is_some_and(|rest| {
        let parts: Vec<&str> = rest.split('-').collect();
        parts.len() == 3
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    })
}

/// Removes the folders that earlier runs left behind in `parent`: those whose program is gone. A link is never followed or removed.
/// Every unpacking does this first.
pub fn clear_unpacked(parent: &Path) {
    let Ok(all) = fs::read_dir(parent) else {
        return;
    };
    for found in all.flatten() {
        if !ours(&found.file_name().to_string_lossy()) {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(found.path()) else {
            continue;
        };
        if is_link(&meta) || !meta.is_dir() || in_use(&found.path()) {
            continue;
        }
        let _ = fs::remove_dir_all(found.path());
    }
}

impl Scratch {
    fn new() -> Result<Self, String> {
        Self::in_folder(&std::env::temp_dir())
    }

    /// In a folder of the caller's: the package is then unpacked where it is going to be, and moving it there is one rename.
    fn in_folder(parent: &Path) -> Result<Self, String> {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        clear_unpacked(parent);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        for _ in 0..16 {
            let made = MADE.fetch_add(1, Ordering::Relaxed);
            let path = parent.join(format!("{PREFIX}{}-{nanos}-{made}", std::process::id()));
            // Made only when it is not there yet: a folder that exists was not made by us.
            if fs::create_dir(&path).is_err() {
                continue;
            }
            let lock = exclusive(fs::OpenOptions::new().write(true).create_new(true))
                .open(path.join(LOCK))
                .ok();
            if !cfg!(windows)
                && let Some(lock) = &lock
            {
                let _ = lock.try_lock();
            }
            return Ok(Self { path, lock });
        }
        Err("cannot make a folder to unpack into".to_string())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        drop(self.lock.take());
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// A package unpacked, as it is on disk: what is checked is what is installed. The folder is removed when this is dropped, unless it
/// was moved to where it belongs.
pub struct Unpacked {
    /// What the file is called, for what is said about it.
    name: String,
    root: PathBuf,
    digest: String,
    _scratch: Scratch,
}

impl Unpacked {
    /// The package's folder, named by its id.
    pub fn path(&self) -> &Path {
        &self.root
    }

    /// What it was when it was unpacked, as [`digest`](super::digest()) gives it.
    pub fn digest(&self) -> &str {
        &self.digest
    }

    /// Whether it still is what was checked. Whoever keeps one while the user thinks asks this before it is moved.
    pub fn is_unchanged(&self) -> bool {
        digest(&self.root).is_ok_and(|now| now == self.digest)
    }

    /// Moves the package's folder to `target`, which must not be there (not as a file, a folder or a link). It can come back from there
    /// as long as this is not dropped.
    pub fn move_to(&self, target: &Path) -> io::Result<()> {
        move_new(&self.root, target)
    }

    /// Takes the package's folder back from where it was moved to.
    pub fn move_back(&self, from: &Path) -> io::Result<()> {
        move_new(from, &self.root)
    }

    /// Everything wrong with it, and what it may do. `given` are the packages that are here: what this one uses of them is checked too.
    pub fn check(&self, given: &[Known], setup: &Setup) -> Report {
        let mut report = check_with(
            &self.root,
            &[],
            given,
            &setup.clone().folder(Folder::Package),
        );
        // A packed package has no dev/ to say that an answer file is missing from.
        report
            .findings
            .retain(|f| !(f.level == Level::Note && f.file == "dev/answer.json"));
        // What is said is about the file the user has.
        for finding in &mut report.findings {
            finding.file = format!("{}/{}", self.name, finding.file);
        }
        report
    }
}

fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    if fs::symlink_metadata(to).is_ok() {
        let wrong = "destination already exists";
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, wrong));
    }
    fs::rename(from, to)
}

/// What is wrong with an archive, with what to do about it.
type Why = (String, String);

fn why(problem: impl Into<String>, fix: impl Into<String>) -> Why {
    (problem.into(), fix.into())
}

/// Why there is no unpacked package.
pub(crate) enum Stopped {
    /// The archive is not one to unpack.
    Refused(Vec<Why>),
    /// This PC couldn't: a full drive, a folder that isn't there. It says nothing of the archive.
    Machine(Why, Option<io::Error>),
}

impl From<Vec<Why>> for Stopped {
    fn from(all: Vec<Why>) -> Self {
        Self::Refused(all)
    }
}

impl Stopped {
    fn machine(problem: impl Into<String>) -> Self {
        Self::Machine(why(problem, ""), None)
    }

    fn by(problem: impl Into<String>, error: io::Error) -> Self {
        Self::Machine(why(problem, ""), Some(error))
    }

    /// For who tells a person, who can see which of the two it is.
    fn all(self) -> Vec<Why> {
        match self {
            Self::Refused(all) => all,
            Self::Machine(one, _) => vec![one],
        }
    }
}

/// Everything wrong with the package in this file, found by unpacking it into a folder of its own that is removed afterwards.
/// The archive is not checked further when it cannot be unpacked.
pub fn check_file(file: &Path, given: &[Known], setup: &Setup) -> Report {
    let name = named(file);
    let unpack = |into: &Path| {
        let (file, size) = opened(file, &PACKAGE)?;
        unpack_from(file, size, into, &PACKAGE)
    };
    match unpacked(name.clone(), Scratch::new, unpack) {
        Ok(package) => package.check(given, setup),
        Err(stopped) => refused(&name, stopped.all()),
    }
}

fn named(file: &Path) -> String {
    file.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// The package in this file, unpacked into a folder of its own. When there is none, the report says what is wrong with the file. When
/// it is this PC that couldn't, there is no report but what went wrong.
pub(crate) fn unpack_file(file: &Path) -> Result<Unpacked, Result<Report, String>> {
    let name = named(file);
    let unpack = |into: &Path| {
        let (file, size) = opened(file, &PACKAGE)?;
        // Read whole first: what can't be read after that is the archive's own fault. No more of it than is opened, if it grows.
        let mut bytes = Vec::new();
        file.take(size)
            .read_to_end(&mut bytes)
            .map_err(|e| Stopped::machine(format!("the file cannot be read: {e}")))?;
        unpack_bytes(&bytes, into)
    };
    unpacked(name.clone(), Scratch::new, unpack).map_err(|stopped| match stopped {
        Stopped::Refused(all) => Ok(refused(&name, all)),
        Stopped::Machine((problem, _), _) => Err(problem),
    })
}

/// The package in these bytes, unpacked in a folder of the caller's, which is on the drive it is going to: so that `move_to` is a
/// rename. Nothing is checked yet but the archive. When that is refused, it says why.
pub fn unpack_in(bytes: &[u8], folder: &Path) -> Result<Unpacked, Report> {
    let unpack = |into: &Path| unpack_bytes(bytes, into);
    let scratch = || Scratch::in_folder(folder);
    let name = format!("package.{EXTENSION}");
    unpacked(name.clone(), scratch, unpack).map_err(|stopped| refused(&name, stopped.all()))
}

fn refused(name: &str, problems: Vec<Why>) -> Report {
    let mut sink = Sink::new(name);
    for (problem, fix) in problems {
        sink.error(Rule::Inside, "", problem, fix);
    }
    let package = name.strip_suffix(".sidegrid").unwrap_or(name);
    Report {
        package: package.to_string(),
        findings: sink.findings,
        access: Vec::new(),
        moves: false,
    }
}

fn unpacked(
    name: String,
    scratch: impl FnOnce() -> Result<Scratch, String>,
    unpack: impl FnOnce(&Path) -> Result<PathBuf, Stopped>,
) -> Result<Unpacked, Stopped> {
    let scratch = scratch().map_err(Stopped::machine)?;
    let root = unpack(&scratch.path)?;
    // Before it is checked: what is changed while that goes on is seen when it is moved.
    let digest = digest(&root).map_err(|e| Stopped::machine(e.why))?;
    Ok(Unpacked {
        name,
        root,
        digest,
        _scratch: scratch,
    })
}

/// Why an archive isn't unpacked.
#[derive(Debug)]
pub struct NotUnpacked {
    /// Each reason with what to do about it.
    pub why: Vec<Why>,
    /// Of this PC, such as a full drive: nothing is wrong with the archive then.
    pub error: Option<io::Error>,
}

impl From<Stopped> for NotUnpacked {
    fn from(stopped: Stopped) -> Self {
        match stopped {
            Stopped::Machine(one, error) => Self {
                why: vec![one],
                error: Some(error.unwrap_or_else(|| io::ErrorKind::Other.into())),
            },
            Stopped::Refused(why) => Self { why, error: None },
        }
    }
}

/// The one folder of the archive, unpacked under `into`. When it cannot be, or should not be, what was unpacked so far is still there.
pub fn unpack(file: &Path, into: &Path, limits: &Limits) -> Result<PathBuf, NotUnpacked> {
    let (file, size) = opened(file, limits)?;
    Ok(unpack_from(file, size, into, limits)?)
}

/// Whether the archive could be unpacked, by everything that is looked at before that is begun.
pub fn check_archive(file: &Path, limits: &Limits) -> Result<(), Vec<Why>> {
    let (file, size) = opened(file, limits).map_err(Stopped::all)?;
    looked_at(file, size, limits).map(|_| ())
}

/// The file, opened only when it is no larger than it may be.
fn opened(file: &Path, limits: &Limits) -> Result<(File, u64), Stopped> {
    let size = fs::metadata(file)
        .map_err(|e| {
            let problem = format!("the file cannot be read: {e}");
            Stopped::Machine(why(problem, "check that it exists"), Some(e))
        })?
        .len();
    if size > limits.file {
        return Err(vec![why(
            format!(
                "the file is larger than {} MB, which is the most a {} is",
                limits.file / (1024 * 1024),
                limits.what
            ),
            format!("a {} is not this large", limits.what),
        )]
        .into());
    }
    let opened =
        File::open(file).map_err(|e| Stopped::by(format!("the file cannot be opened: {e}"), e))?;
    Ok((opened, size))
}

/// The bytes of a finished package, read as they would be read from a file, and checked as the package is checked: nothing is
/// written but a folder that is removed. What is wrong with it, if anything.
pub(super) fn verify(bytes: &[u8], setup: &Setup) -> Result<(), Vec<Why>> {
    let scratch = Scratch::new().map_err(|e| vec![why(e, "")])?;
    let root = unpack_bytes(bytes, &scratch.path).map_err(Stopped::all)?;
    let setup = setup.clone().folder(Folder::Package);
    let report = check_with(&root, &[], &[], &setup);
    let errors: Vec<Why> = report
        .findings
        .iter()
        .filter(|f| f.level == Level::Error)
        .map(|f| (format!("{}: {}", f.file, f.problem), f.fix.clone()))
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// The one folder of a package that is in memory, unpacked under `into`.
fn unpack_bytes(bytes: &[u8], into: &Path) -> Result<PathBuf, Stopped> {
    let size = bytes.len() as u64;
    if size > PACKAGE.file {
        return Err(vec![why(
            format!(
                "the package is larger than {} MB, which is the most a package is",
                PACKAGE.file / (1024 * 1024)
            ),
            "leave out what is not needed",
        )]
        .into());
    }
    unpack_from(Cursor::new(bytes), size, into, &PACKAGE)
}

/// What the end record says, and where it is.
struct Record {
    entries: usize,
    directory: u64,
    directory_size: u64,
    at: u64,
}

/// The end record, read from the end of the file before anything else: how many entries it says there are, and that nothing
/// lies after it.
fn end_record<R: Read + Seek>(
    reader: &mut R,
    size: u64,
    limits: &Limits,
) -> Result<Record, Vec<Why>> {
    const SIGNATURE: [u8; 4] = [b'P', b'K', 5, 6];
    let wrong = |e: std::io::Error| vec![why(format!("the file cannot be read: {e}"), "")];
    let take = size.min(22 + 65_535);
    reader.seek(SeekFrom::Start(size - take)).map_err(wrong)?;
    let mut tail = vec![0u8; take as usize];
    reader.read_exact(&mut tail).map_err(wrong)?;
    reader.seek(SeekFrom::Start(0)).map_err(wrong)?;
    let found = tail
        .windows(4)
        .enumerate()
        .rev()
        .find(|(i, w)| *w == SIGNATURE && i + 22 <= tail.len())
        .map(|(i, _)| i);
    let Some(at) = found else {
        return Err(vec![why(
            "this is not a zip file: it has no end record",
            "pack the package again with sidegrid pack",
        )]);
    };
    let comment = u16::from_le_bytes([tail[at + 20], tail[at + 21]]) as usize;
    if at + 22 + comment != tail.len() {
        return Err(vec![why(
            "the file has something after its end record",
            "pack the package again with sidegrid pack",
        )]);
    }
    let entries = u16::from_le_bytes([tail[at + 10], tail[at + 11]]) as usize;
    if entries > limits.files {
        return Err(vec![why(
            format!(
                "the file holds {entries} entries, and {} is the most",
                limits.files
            ),
            "a package is not made of this many files",
        )]);
    }
    let long = |from: usize| {
        u32::from_le_bytes([tail[from], tail[from + 1], tail[from + 2], tail[from + 3]])
    };
    let (directory, directory_size) = (long(at + 16), long(at + 12));
    if directory == u32::MAX || directory_size == u32::MAX || entries == usize::from(u16::MAX) {
        return Err(vec![why(
            format!("the file is a zip64 file, which a {} never is", limits.what),
            "pack the package again with sidegrid pack",
        )]);
    }
    if directory_size > LONGEST_LIST {
        return Err(vec![why(
            "archive contains too many entries",
            "pack the package again with sidegrid pack",
        )]);
    }
    Ok(Record {
        entries,
        directory: u64::from(directory),
        directory_size: u64::from(directory_size),
        at: size - take + at as u64,
    })
}

/// That the entries lie one after the other from the first byte to the central directory, and the directory right up to the end
/// record: nothing is hidden between them, where one reader would not look and another would.
fn layout<R: Read + Seek>(reader: &mut R, record: &Record) -> Result<(), Vec<Why>> {
    let wrong = |what: &str| {
        vec![why(
            format!("the file's entries do not lie one after the other: {what}"),
            "pack the package again with sidegrid pack",
        )]
    };
    let io = |e: std::io::Error| vec![why(format!("the file cannot be read: {e}"), "")];
    if record.directory + record.directory_size != record.at {
        return Err(wrong(
            "there is something between the central directory and the end record",
        ));
    }
    reader.seek(SeekFrom::Start(record.directory)).map_err(io)?;
    let mut directory = vec![0u8; record.directory_size as usize];
    reader.read_exact(&mut directory).map_err(io)?;
    let (mut found, mut at) = (Vec::new(), 0usize);
    for _ in 0..record.entries {
        if directory
            .get(at..at + 46)
            .is_none_or(|h| h[..4] != [b'P', b'K', 1, 2])
        {
            return Err(wrong("the central directory is not what it says"));
        }
        let word = |from: usize| {
            u16::from_le_bytes([directory[at + from], directory[at + from + 1]]) as usize
        };
        let long = |from: usize| {
            u32::from_le_bytes([
                directory[at + from],
                directory[at + from + 1],
                directory[at + from + 2],
                directory[at + from + 3],
            ])
        };
        if long(20) == u32::MAX || long(42) == u32::MAX {
            return Err(wrong("an entry is a zip64 entry"));
        }
        found.push((u64::from(long(42)), word(8), u64::from(long(20))));
        at += 46 + word(28) + word(30) + word(32);
    }
    if at != directory.len() {
        return Err(wrong("the central directory holds more than its entries"));
    }
    found.sort_by_key(|f| f.0);
    let mut expected = 0u64;
    for (start, flags, compressed) in found {
        if start != expected {
            return Err(wrong(
                "there is something before an entry that is not an entry",
            ));
        }
        reader.seek(SeekFrom::Start(start)).map_err(io)?;
        let mut header = [0u8; 30];
        reader.read_exact(&mut header).map_err(io)?;
        if header[..4] != [b'P', b'K', 3, 4] {
            return Err(wrong("an entry does not start where it should"));
        }
        let lengths = u64::from(u16::from_le_bytes([header[26], header[27]]))
            + u64::from(u16::from_le_bytes([header[28], header[29]]));
        let mut end = start + 30 + lengths + compressed;
        // Sizes that come after the data, in a data descriptor with or without its mark.
        if flags & 8 != 0 {
            reader.seek(SeekFrom::Start(end)).map_err(io)?;
            let mut mark = [0u8; 4];
            reader.read_exact(&mut mark).map_err(io)?;
            end += if mark == [b'P', b'K', 7, 8] { 16 } else { 12 };
        }
        expected = end;
    }
    if expected != record.directory {
        return Err(wrong(
            "there is something between the last entry and the central directory",
        ));
    }
    reader.seek(SeekFrom::Start(0)).map_err(io)?;
    Ok(())
}

/// The archive once nothing that can be told before it is unpacked is wrong with it, and the one folder it holds.
fn looked_at<R: Read + Seek>(
    mut reader: R,
    size: u64,
    limits: &Limits,
) -> Result<(ZipArchive<R>, String), Vec<Why>> {
    let record = end_record(&mut reader, size, limits)?;
    layout(&mut reader, &record)?;
    let mut archive = ZipArchive::new(reader).map_err(|e| {
        vec![why(
            format!("this is not a zip file that can be read: {e}"),
            "pack the package again with sidegrid pack",
        )]
    })?;
    if archive.offset() != 0 {
        return Err(vec![why(
            "the file has something before its first entry",
            "pack the package again with sidegrid pack",
        )]);
    }
    if archive.has_duplicate_names() {
        return Err(vec![why(
            "two entries have the same name",
            "a name is in a package once",
        )]);
    }
    if archive.len() > limits.files || archive.len() != record.entries {
        return Err(vec![why(
            format!(
                "the file says it holds {} entries, and has {}: {} is the most",
                record.entries,
                archive.len(),
                limits.files
            ),
            "pack the package again with sidegrid pack",
        )]);
    }
    let top = names(&mut archive, limits)?;
    archive.validate_header_consistency().map_err(|e| {
        vec![why(
            format!("what the entries say about themselves does not fit: {e}"),
            "pack the package again with sidegrid pack",
        )]
    })?;
    Ok((archive, top))
}

/// The one folder of the archive, unpacked under `into`.
fn unpack_from<R: Read + Seek>(
    reader: R,
    size: u64,
    into: &Path,
    limits: &Limits,
) -> Result<PathBuf, Stopped> {
    let (mut archive, top) = looked_at(reader, size, limits)?;
    let limit = limits.bytes.min(size.max(1).saturating_mul(limits.ratio));
    let mut total = 0u64;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|e| vec![why(format!("an entry cannot be read: {e}"), "")])?;
        let name = String::from_utf8_lossy(entry.name_raw()).to_string();
        let target = into.join(&name);
        let cannot = |e: io::Error| Stopped::by(format!("cannot unpack {name}: {e}"), e);
        if entry.is_dir() {
            fs::create_dir_all(&target).map_err(cannot)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(cannot)?;
        }
        // Made new: a name that is already a file is two entries with the same name, which was looked for before.
        let mut out = File::create_new(&target).map_err(cannot)?;
        // What an entry holds is counted as it is written, and never taken from what it says about itself.
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let read = entry
                .read(&mut buffer)
                .map_err(|e| vec![why(format!("{name} cannot be unpacked: {e}"), "")])?;
            if read == 0 {
                break;
            }
            total += read as u64;
            if total > limit {
                return Err(vec![too_much(size, limits)].into());
            }
            out.write_all(&buffer[..read]).map_err(cannot)?;
        }
        drop(entry);
        if !uses_all(&mut archive, index).unwrap_or(false) {
            return Err(vec![why(
                format!("{name} has something behind its data that is not a part of it"),
                "pack the package again with sidegrid pack",
            )]
            .into());
        }
    }
    Ok(into.join(top))
}

/// Whether the data of an entry is as long as the entry says: what lies behind the end of it is read by nobody. It is an entry that was
/// unpacked, so it is no longer than it may be.
fn uses_all<R: Read + Seek>(archive: &mut ZipArchive<R>, index: usize) -> io::Result<bool> {
    let entry = archive.by_index_raw(index)?;
    let (stated, size) = (entry.compressed_size(), entry.size());
    if entry.compression() == CompressionMethod::Stored {
        return Ok(stated == size);
    }
    let mut data = flate2::bufread::DeflateDecoder::new(BufReader::new(entry));
    io::copy(&mut data, &mut io::sink())?;
    Ok(data.total_in() == stated)
}

fn too_much(size: u64, limits: &Limits) -> Why {
    why(
        format!(
            "the {} unpacks to more than {} MB, or to more than {} times the size of this file ({size} bytes)",
            limits.what,
            limits.bytes / (1024 * 1024),
            limits.ratio
        ),
        "a package this much bigger than its file is not one that can be trusted",
    )
}

/// What an entry is: a regular file or an empty folder, and nothing a drive or a device could make of it.
fn kind_problem(entry: &zip::read::ZipFile<'_, impl Read>, folder: bool) -> Option<&'static str> {
    if entry.encrypted() {
        return Some("is locked with a password");
    }
    if entry.is_symlink() {
        return Some("is a link, and a package holds real files only");
    }
    let attributes = entry.external_attributes();
    let odd = match entry.system() {
        System::Unix => entry.unix_mode().is_some_and(|mode| {
            let kind = mode & 0o170_000;
            kind != 0 && kind != if folder { 0o040_000 } else { 0o100_000 }
        }),
        // A reparse point, or a device.
        _ => attributes & (0x400 | 0x40) != 0,
    };
    if odd {
        return Some("is not a regular file or a folder");
    }
    if folder && (entry.size() != 0 || entry.compressed_size() != 0) {
        return Some("is a folder with something in it");
    }
    None
}

/// The names of the entries, all of them, before anything is unpacked. Gives the one folder they are all in.
fn names<R: Read + Seek>(archive: &mut ZipArchive<R>, limits: &Limits) -> Result<String, Vec<Why>> {
    let (mut problems, mut spelled) = (Vec::new(), HashMap::<String, (String, bool)>::new());
    let mut folders = BTreeSet::new();
    let mut top: Option<String> = None;
    let pack_again = "pack the package again with sidegrid pack";
    for index in 0..archive.len() {
        let entry = match archive.by_index_raw(index) {
            Ok(entry) => entry,
            Err(e) => {
                problems.push(why(format!("entry {index} cannot be read: {e}"), ""));
                continue;
            }
        };
        let raw = entry.name_raw().to_vec();
        let shown = String::from_utf8_lossy(&raw).to_string();
        if let Some(wrong) = problem(&raw) {
            problems.push(why(format!("\"{shown}\": {wrong}"), pack_again));
            continue;
        }
        let folder = shown.ends_with('/');
        if entry.is_dir() != folder {
            problems.push(why(
                format!("\"{shown}\" is a folder and a file at once"),
                pack_again,
            ));
            continue;
        }
        if let Some(wrong) = kind_problem(&entry, folder) {
            problems.push(why(format!("\"{shown}\" {wrong}"), pack_again));
        }
        let path = shown.trim_end_matches('/');
        let parts: Vec<&str> = path.split('/').collect();
        let id = parts[0];
        if parts.len() == 1 && !folder {
            problems.push(why(
                format!("\"{shown}\" is not in the package's folder"),
                "put every file in the folder named by the id",
            ));
            continue;
        }
        // It would be in the way of what is ours where it is unpacked. That isn't a fault of this PC.
        if id.starts_with('.') {
            problems.push(why(
                format!("\"{shown}\" is in a folder whose name begins with a dot"),
                "put every file in the folder named by the id",
            ));
            continue;
        }
        match &top {
            Some(top) if top != id => {
                problems.push(why(
                    format!("\"{shown}\" is not in the folder \"{top}\": a package has one folder"),
                    "put every file in the folder named by the id",
                ));
                continue;
            }
            None => top = Some(id.to_string()),
            _ => {}
        }
        let rest = &parts[1..];
        let known = if folder {
            (limits.belongs_folder)(rest)
        } else {
            (limits.belongs)(rest)
        };
        if !known {
            problems.push(why(
                format!(
                    "\"{shown}\" is not a part of a {}, spelled as the format spells it",
                    limits.what
                ),
                "pack the package again with sidegrid pack: it leaves out what does not belong",
            ));
        }
        let below = rest.len() - usize::from(!folder);
        if below > limits.deepest {
            problems.push(why(
                format!("\"{shown}\" is in folders deeper than {}", limits.deepest),
                pack_again,
            ));
        }
        // Every folder above it, and the name itself, by how Windows would tell them apart.
        for end in 1..=parts.len() {
            let here = parts[..end].join("/");
            let is_folder = end < parts.len() || folder;
            if is_folder {
                folders.insert(here.clone());
            }
            match spelled.get(&folded(&here)) {
                Some((first, was_folder)) if *first != here || *was_folder != is_folder => {
                    problems.push(why(
                        format!("\"{here}\" and \"{first}\" are one name to Windows, apart from capital letters"),
                        "rename one, so no two names differ only in capital letters",
                    ));
                }
                Some(_) => {}
                None => {
                    spelled.insert(folded(&here), (here, is_folder));
                }
            }
        }
    }
    if folders.len() > limits.folders {
        problems.push(why(
            format!(
                "the file holds {} folders, and {} is the most",
                folders.len(),
                limits.folders
            ),
            "a package is not made of this many folders",
        ));
    }
    if let (Some(wanted), Some(found)) = (limits.top, &top)
        && wanted != found
    {
        problems.push(why(
            format!("rename folder \"{found}\" to \"{wanted}\""),
            "",
        ));
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    top.ok_or_else(|| vec![why("empty file", "")])
}
