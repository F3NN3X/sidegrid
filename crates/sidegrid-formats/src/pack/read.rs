//! Reading a `.sidegrid` file back: safely, into a folder of its own, and then as any package is read.
//!
//! Only what is a known part of a package, spelled exactly, comes in. Everything about an entry that the archive says is held
//! to what is found when it is unpacked, or is not believed at all.
use super::entry::{folded, problem};
use super::{Limits, PACKAGE};
use crate::finding::{Level, Report, Rule, Sink};
use crate::known::Known;
use crate::package::{Folder, Setup, check_with, is_link};
use std::collections::{BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use zip::{System, ZipArchive};

const PREFIX: &str = "sidegrid-unpack-";
const LOCK: &str = ".lock";
/// A folder with no lock in it is one that is just being made, until it is this old.
const YOUNG: Duration = Duration::from_secs(3600);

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
    let lock = dir.join(LOCK);
    if lock.is_file() {
        // Nobody else can open it while its owner holds it.
        return exclusive(fs::OpenOptions::new().read(true))
            .open(&lock)
            .is_err();
    }
    fs::metadata(dir)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_none_or(|age| age < YOUNG)
}

/// Removes the folders that earlier runs left behind: those whose program is gone. A link is never followed or removed.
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

fn clear_old() {
    if !cfg!(windows) {
        return;
    }
    let Ok(all) = fs::read_dir(std::env::temp_dir()) else {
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
        clear_old();
        Self::in_folder(&std::env::temp_dir())
    }

    /// In a folder of the caller's: the package is then unpacked where it is going to be, and moving it there is one rename.
    fn in_folder(parent: &Path) -> Result<Self, String> {
        static MADE: AtomicUsize = AtomicUsize::new(0);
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

/// A package unpacked and checked, as it is on disk: what was checked is what is installed. The folder is removed when this is
/// dropped, unless it is moved to where it belongs.
pub struct Unpacked {
    root: PathBuf,
    _scratch: Scratch,
}

impl Unpacked {
    /// The package's folder, named by its id.
    pub fn path(&self) -> &Path {
        &self.root
    }

    /// Moves the package's folder to `target`, which must not be there (not as a file, a folder or a link). What is left of the
    /// unpacking is removed. When it cannot be moved, it is given back with what went wrong.
    pub fn move_to(self, target: &Path) -> Result<(), (Self, std::io::Error)> {
        if fs::symlink_metadata(target).is_ok() {
            let wrong = std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "the target is there already",
            );
            return Err((self, wrong));
        }
        match fs::rename(&self.root, target) {
            Ok(()) => Ok(()),
            Err(wrong) => Err((self, wrong)),
        }
    }
}

/// What is wrong with an archive, with what to do about it.
type Why = (String, String);

fn why(problem: impl Into<String>, fix: impl Into<String>) -> Why {
    (problem.into(), fix.into())
}

/// Everything wrong with the package in this file, found by unpacking it into a folder of its own that is removed afterwards.
/// The archive is not checked further when it cannot be unpacked.
pub fn check_file(file: &Path, given: &[Known], setup: &Setup) -> Report {
    check_unpacked(file, given, setup).0
}

/// The same, and the package as it was unpacked when nothing in the archive was refused, for whoever installs it.
pub fn check_unpacked(file: &Path, given: &[Known], setup: &Setup) -> (Report, Option<Unpacked>) {
    checked(file, given, setup, None)
}

/// The same, unpacked in a folder of the caller's, which is on the drive the package is going to: so that `move_to` is a rename.
pub fn check_unpacked_in(
    file: &Path,
    given: &[Known],
    setup: &Setup,
    folder: &Path,
) -> (Report, Option<Unpacked>) {
    checked(file, given, setup, Some(folder))
}

fn checked(
    file: &Path,
    given: &[Known],
    setup: &Setup,
    folder: Option<&Path>,
) -> (Report, Option<Unpacked>) {
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let stem = name.strip_suffix(".sidegrid").unwrap_or(&name).to_string();
    let refused = |problems: Vec<Why>| {
        let mut sink = Sink::new(&name);
        for (problem, fix) in problems {
            sink.error(Rule::Inside, "", problem, fix);
        }
        (
            Report {
                package: stem.clone(),
                findings: sink.findings,
                access: Vec::new(),
            },
            None,
        )
    };
    let made = match folder {
        Some(folder) => Scratch::in_folder(folder),
        None => Scratch::new(),
    };
    let scratch = match made {
        Ok(scratch) => scratch,
        Err(why) => return refused(vec![(why, String::new())]),
    };
    let root = match unpack(file, &scratch.path, &PACKAGE) {
        Ok(root) => root,
        Err(problems) => return refused(problems),
    };
    let setup = setup.clone().folder(Folder::Package);
    let mut report = check_with(&root, &[], given, &setup);
    // A packed package has no dev/ to say that an answer file is missing from.
    report
        .findings
        .retain(|f| !(f.level == Level::Note && f.file == "dev/answer.json"));
    // What is said is about the file the user has.
    for finding in &mut report.findings {
        finding.file = format!("{name}/{}", finding.file);
    }
    // What has errors in it is not given to anyone to install.
    let unpacked = (report.errors() == 0).then_some(Unpacked {
        root,
        _scratch: scratch,
    });
    (report, unpacked)
}

/// The one folder of the archive, unpacked under `into`. When it cannot be, or should not be, each reason comes with what to do
/// about it, and what was unpacked so far is still there.
pub fn unpack(file: &Path, into: &Path, limits: &Limits) -> Result<PathBuf, Vec<Why>> {
    let (file, size) = opened(file, limits)?;
    unpack_from(file, size, into, limits)
}

/// Whether the archive could be unpacked, by everything that is looked at before that is begun.
pub fn check_archive(file: &Path, limits: &Limits) -> Result<(), Vec<Why>> {
    let (file, size) = opened(file, limits)?;
    looked_at(file, size, limits).map(|_| ())
}

/// The file, opened only when it is no larger than it may be.
fn opened(file: &Path, limits: &Limits) -> Result<(File, u64), Vec<Why>> {
    let size = fs::metadata(file)
        .map_err(|e| {
            vec![why(
                format!("the file cannot be read: {e}"),
                "check that it exists",
            )]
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
        )]);
    }
    let opened =
        File::open(file).map_err(|e| vec![why(format!("the file cannot be opened: {e}"), "")])?;
    Ok((opened, size))
}

/// The bytes of a finished package, read as they would be read from a file, and checked as the package is checked: nothing is
/// written but a folder that is removed. What is wrong with it, if anything.
pub(super) fn verify(bytes: &[u8], setup: &Setup) -> Result<(), Vec<Why>> {
    if bytes.len() as u64 > PACKAGE.file {
        return Err(vec![why(
            format!(
                "the package is larger than {} MB, which is the most a package is",
                PACKAGE.file / (1024 * 1024)
            ),
            "leave out what is not needed",
        )]);
    }
    let scratch = Scratch::new().map_err(|e| vec![why(e, "")])?;
    let root = unpack_from(
        Cursor::new(bytes),
        bytes.len() as u64,
        &scratch.path,
        &PACKAGE,
    )?;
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
) -> Result<PathBuf, Vec<Why>> {
    let (mut archive, top) = looked_at(reader, size, limits)?;
    let limit = limits.bytes.min(size.max(1).saturating_mul(limits.ratio));
    let mut total = 0u64;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|e| vec![why(format!("an entry cannot be read: {e}"), "")])?;
        let name = String::from_utf8_lossy(entry.name_raw()).to_string();
        let target = into.join(&name);
        if entry.is_dir() {
            fs::create_dir_all(&target)
                .map_err(|e| vec![why(format!("cannot unpack {name}: {e}"), "")])?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| vec![why(format!("cannot unpack {name}: {e}"), "")])?;
        }
        // Made new: a name that is already a file is two entries with the same name.
        let mut out = File::create_new(&target)
            .map_err(|e| vec![why(format!("cannot unpack {name}: {e}"), "")])?;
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
                return Err(vec![too_much(size, limits)]);
            }
            out.write_all(&buffer[..read])
                .map_err(|e| vec![why(format!("cannot unpack {name}: {e}"), "")])?;
        }
    }
    Ok(into.join(top))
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
            format!("its folder is called \"{found}\", and it has to be \"{wanted}\""),
            "",
        ));
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    top.ok_or_else(|| vec![why("the file holds nothing", "")])
}
