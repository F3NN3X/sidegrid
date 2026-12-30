//! Backups: what the user made and set in one zip in `backups/`. The number in front of the name says the order they were made in,
//! whatever the clock said, and the word at its end why. Of those that Sidegrid makes by itself the last ten stay, and of those on a
//! schedule as many as the user wants. Any other one only the user deletes.
use super::pace::Pace;
use super::{Doc, Kind, Refused, disk, secrets, text};
use crate::clock;
use crate::packages::{for_backup, sent};
use serde_json::{Value, json};
use sidegrid_formats::installed::INSTALLED;
use sidegrid_formats::{Limits, belongs, check_archive, name_problem};
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// The one folder in the zip. What is read back has one folder, as a package has.
pub const TOP: &str = "sidegrid-backup";
pub const ABOUT: &str = "backup.json";
pub const FORMAT: u64 = 1;
const FOLDER: &str = "backups";
const KEPT: usize = 10;
/// Held while one is given its name.
static NAMES: Mutex<()> = Mutex::new(());
/// This many names are said when something is refused.
pub const TOLD: usize = 20;

/// The files of `state/` that are in a backup. The rest there is this PC's own, and a restore leaves it as it is.
pub const STATE: [&str; 6] = [
    "state/settings.json",
    "state/displays.json",
    "state/connections.json",
    "state/alerts.json",
    "state/library.json",
    "state/scenes.json",
];
const CONNECTIONS: &str = STATE[2];
/// What the app writes in `state/` for itself: nobody misses it in a backup. So is what a source keeps, which goes with its connection.
const OWN: [&str; 29] = [
    "run.json",
    // What was sent to Themely. A backup says it of itself.
    "sent.json",
    // The first start is still to come.
    "first-start",
    // Everything here was the preview's, on this PC.
    "came.json",
    // Where the server was last, and which displays didn't come along.
    "ports.json",
    // What the plugins noted, for the next start.
    "plugins",
    // A key belongs to this PC, and what an alert said can be private.
    "remotes.json",
    "alert-history.json",
    // Which pages are locked on this PC's displays.
    "locks.json",
    // How this PC was before a scene.
    "back.json",
    "scenes-by-themselves.json",
    // What 2026.1230.3 kept of this PC's monitors. Nothing reads it any more.
    "monitors.json",
    "monitors-before.json",
    // Pictures that a scene of that version set as the wallpaper. Windows can still show them, so they stay.
    "wallpaper",
    // What was written into the settings of this PC's coding agents, their key, and what they were answered.
    "agents.json",
    "agents.key",
    "agent-answers.json",
    // What keys started on this PC.
    "program-starts.json",
    "program.json",
    // Since when the next backup on a schedule is counted.
    "backup-times.json",
    // The certificate for https belongs to this PC, and its key is in there.
    "https.json",
    "https-gone",
    "days.json",
    "trash",
    "set-aside",
    "replaced",
    "replacing",
    "last-good",
    // Which backup was put back last here.
    "restored",
];

/// How the file is called in which a source keeps something, with its id after it.
pub const KEPT_BY_SOURCE: &str = "source-";

/// Pictures and videos are in it, so it can be far larger than a package. It is still a plain zip, which ends below 4 GB and 65,535
/// files: the one reader there is takes no other.
pub const LIMITS: Limits = Limits {
    what: "backup",
    file: u32::MAX as u64 - 1,
    files: 60_000,
    folders: 60_000,
    // No name is long enough for more.
    deepest: 100,
    bytes: 4_000_000_000,
    // More than a zip can do, so whatever was packed comes out again.
    ratio: 1_100,
    top: Some(TOP),
    belongs: |parts| parts == [ABOUT] || is_known(&parts.join("/").to_lowercase()),
    // Only files are written in it.
    belongs_folder: |_| false,
};

/// Kept free for what is only written while a backup is made.
const ROOM: u64 = 16 * 1024 * 1024;

/// Why there is a backup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The user wanted one.
    You,
    /// Another version of the program came.
    Update,
    /// Another one was put back.
    Restore,
    /// Everything began anew.
    Reset,
    /// Its time came.
    Schedule,
    /// It was brought here from a file.
    File,
    /// Its name doesn't say.
    Unknown,
}

const WHYS: [(Why, &str); 6] = [
    (Why::You, "you"),
    (Why::Update, "update"),
    (Why::Restore, "restore"),
    (Why::Reset, "reset"),
    (Why::Schedule, "schedule"),
    (Why::File, "file"),
];

impl Why {
    /// Of these the last ten stay. Those on a schedule have a number of their own.
    pub fn is_automatic(self) -> bool {
        matches!(self, Self::Update | Self::Restore)
    }
}

pub struct Made {
    pub name: String,
    /// What is on this PC and not in it.
    pub left: Vec<String>,
    /// What of the user's isn't in it, or is of no use in it.
    pub lacks: Vec<Lack>,
}

impl Made {
    /// Whether everything could be read. What couldn't be, the older ones can have, so none of those goes.
    pub fn has_all_read(&self) -> bool {
        self.lacks
            .iter()
            .all(|(why, _)| *why != LackWhy::Unreadable)
    }
}

/// Why something is lacking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LackWhy {
    Link,
    /// Too long, or not allowed in a zip.
    Name,
    /// A document that can't be read, or is damaged.
    Unreadable,
}

pub type Lack = (LackWhy, String);

/// What the name of a backup says: its number, when it was made here, and why. None for a name that is not given here.
fn read(name: &str) -> Option<(u64, &str, Why)> {
    let (number, rest) = name.split_once('-')?;
    let end = |(why, word): &(Why, &str)| {
        let stamp = rest.strip_suffix(word)?.strip_suffix('-')?;
        Some((stamp, *why))
    };
    let (stamp, why) = WHYS.iter().find_map(end).unwrap_or((rest, Why::Unknown));
    let digits = number.len() >= 6 && number.bytes().all(|b| b.is_ascii_digit());
    (digits && clock::is_stamp(stamp)).then_some((number.parse().ok()?, stamp, why))
}

fn number(name: &str) -> Option<u64> {
    read(name).map(|(number, ..)| number)
}

pub fn why(name: &str) -> Why {
    read(name).map_or(Why::Unknown, |(.., why)| why)
}

/// When it was made or brought here, as its name has it.
pub fn since(name: &str) -> &str {
    read(name).map_or("", |(_, stamp, _)| stamp)
}

fn file(root: &Path, name: &str) -> PathBuf {
    root.join(FOLDER).join(format!("{name}.zip"))
}

/// The name of the next one.
fn next(root: &Path, why: Why) -> Result<String, Refused> {
    let last = all(root).map_err(|e| disk::refused(&e))?;
    let last = last.first().and_then(|(name, _)| number(name));
    let word = WHYS.iter().find(|(one, _)| *one == why);
    let word = word.map(|(_, word)| *word).unwrap_or_default();
    let stamp = clock::stamp_here(clock::now());
    let number = last.unwrap_or(0).saturating_add(1);
    Ok(format!("{number:06}-{stamp}-{word}"))
}

pub fn delete(root: &Path, name: &str) -> Result<(), Refused> {
    let file = find(root, name)?;
    disk::remove(root, &file).map_err(|e| disk::refused(&e))
}

/// Makes a backup of what `write` writes in a new file. It has a name, and counts, only when that had nothing against it.
pub fn put<T>(
    root: &Path,
    why: Why,
    write: impl FnOnce(File, &Path) -> Result<T, Refused>,
) -> Result<(String, T), Refused> {
    let refused = |e: io::Error| disk::refused(&e);
    let new = disk::make_new(root, &file(root, "backup"), b"").map_err(refused)?;
    let made = File::create(&new).map_err(refused).and_then(|out| {
        let made = write(out, &new)?;
        // One that is brought here can come while another one is made.
        let _one = super::lock(&NAMES);
        let name = next(root, why)?;
        disk::take(root, &new, &file(root, &name)).map_err(refused)?;
        Ok((name, made))
    });
    made.inspect_err(|_| {
        let _ = disk::remove(root, &new);
    })
}

/// The backups there are, the newest first, with their sizes.
pub fn all(root: &Path) -> io::Result<Vec<(String, u64)>> {
    let folder = root.join(FOLDER);
    let mut all = Vec::new();
    for file in disk::names(root, &folder)? {
        let name = file.strip_suffix(".zip").unwrap_or_default();
        let size = std::fs::symlink_metadata(folder.join(&file)).ok();
        if let (Some(number), Some(size)) = (number(name), size.filter(|m| m.is_file())) {
            all.push((number, name.to_string(), size.len()));
        }
    }
    all.sort();
    let newest = all.into_iter().rev();
    Ok(newest.map(|(_, name, size)| (name, size)).collect())
}

pub fn find(root: &Path, name: &str) -> Result<PathBuf, Refused> {
    let file = file(root, name);
    if number(name).is_none() || !file.is_file() {
        return Err(Refused::Missing);
    }
    if disk::has_link(root, &file) {
        return Err(Refused::Link);
    }
    Ok(file)
}

/// Whether this app knows the file: what it is and what to do with it. The name is in small letters.
fn is_known(name: &str) -> bool {
    let parts: Vec<&str> = name.split('/').collect();
    match parts.as_slice() {
        ["mine", "files", inside @ ..] => !inside.iter().any(|p| p.starts_with('.')),
        // What lies beside a theme that is made with an agent.
        ["mine", "themes", _, "agents.md"] => true,
        ["mine", "screens" | "widgets" | "themes", ..] => belongs(&parts[1..]),
        ["mine", "changes" | "pieces", ..] | ["state", ..] => Doc::at(name).is_some(),
        _ => false,
    }
}

/// Why a file can't be put back, for the user: nobody can do anything with what is wrong in it.
pub const DAMAGED: &str = "Invalid or damaged backup. Choose another backup.";

/// What there is for a backup, by its name from the data folder down.
#[derive(Default)]
pub struct Listed {
    pub files: Vec<String>,
    /// What isn't put in it.
    left: Vec<String>,
    /// Which of that isn't just a file this app doesn't know.
    lacks: Vec<Lack>,
}

fn gather(root: &Path, name: &str, all: &mut Listed) -> io::Result<()> {
    for entry in disk::whole_names(root, &root.join(name))? {
        let small = entry.to_lowercase();
        let own = OWN.contains(&small.as_str())
            || small.starts_with("history.db")
            || small.starts_with(KEPT_BY_SOURCE);
        // A save that goes on meanwhile has its new file there.
        if (name == "state" && own) || disk::is_new(&entry) {
            continue;
        }
        let inner = format!("{name}/{entry}");
        let path = root.join(&inner);
        let unfit = name_problem(format!("{TOP}/{inner}").as_bytes()).is_some();
        let is_link = disk::has_link(root, &path);
        let is_folder = !is_link && path.is_dir();
        let is_known = is_known(&inner.to_lowercase());
        if is_folder && !unfit {
            gather(root, &inner, all)?;
        } else if is_known && !is_link && !unfit {
            all.files.push(inner);
        } else {
            if is_link {
                all.lacks.push((LackWhy::Link, inner.clone()));
            } else if is_folder || is_known {
                all.lacks.push((LackWhy::Name, inner.clone()));
            }
            all.left.push(inner);
        }
    }
    Ok(())
}

/// So many bytes a backup of these takes at most.
fn size(root: &Path, files: &[String]) -> u64 {
    let size = |name: &String| std::fs::metadata(root.join(name)).map_or(0, |m| m.len());
    ROOM + files.iter().map(size).sum::<u64>()
}

/// The same of everything there is now.
pub fn most(root: &Path) -> Result<u64, Refused> {
    listed(root).map(|all| size(root, &all.files))
}

/// Everything there is to put in a backup, and the names of what is not. Refused when it is too much.
pub fn listed(root: &Path) -> Result<Listed, Refused> {
    let mut all = Listed::default();
    for folder in ["mine", "state"] {
        gather(root, folder, &mut all).map_err(|e| disk::refused(&e))?;
    }
    if all.files.len() >= LIMITS.files || size(root, &all.files) > LIMITS.bytes {
        let why = "Backup exceeds 4 GB or 60,000 files. Reduce the file count or size.";
        return Err(Refused::Failed(why.into()));
    }
    Ok(all)
}

/// What is small already: packing it again takes long and makes it no smaller.
const PACKED: [&str; 19] = [
    "aac", "avif", "flac", "gif", "jpeg", "jpg", "m4a", "m4v", "mkv", "mov", "mp3", "mp4", "ogg",
    "opus", "png", "webm", "webp", "woff", "woff2",
];

fn is_packed(name: &str) -> bool {
    let end = Path::new(name).extension().and_then(|end| end.to_str());
    end.is_some_and(|end| PACKED.contains(&end.to_lowercase().as_str()))
}

/// How a document is read: as it is at one moment, while others are saved.
pub type ReadDoc<'a> = &'a dyn Fn(&Doc) -> Result<Option<Vec<u8>>, Refused>;

/// Settings that can't be read, for a backup of everything before it goes: these are in it instead, and it says which ones aren't.
pub struct Instead {
    pub good: Option<Vec<u8>>,
    pub lost: Vec<String>,
}

/// Whether nobody can use it, whichever version it is of: it is put back as it is.
fn is_damaged(root: &Path, kind: Kind, json: &[u8]) -> bool {
    let renamed = super::old_names::renamed(root, kind, json);
    let json = renamed.as_deref().unwrap_or(json);
    text::usable(json, kind.format()).is_err() && !text::is_later(json, kind.format())
}

/// The documents come first, each read whole at one moment, and what lies beside them after: a picture is there before a document
/// names it. `have_documents` is called in between. Gives the names of what is not in it, and of those the ones it lacks.
fn pack(
    root: &Path,
    out: File,
    instead: Option<Instead>,
    read: ReadDoc<'_>,
    have_documents: impl FnOnce(),
    pace: &Pace<'_>,
) -> Result<(Vec<String>, Vec<Lack>), Refused> {
    let refused = |e: io::Error| disk::refused(&e);
    let zipped = |e: zip::result::ZipError| disk::refused(&e.into());
    let mut zip = ZipWriter::new(out);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let Instead { good, lost } = instead.unwrap_or(Instead {
        good: None,
        lost: Vec::new(),
    });
    let mut hidden = lost;
    let mut unread = Vec::new();
    if let Some(json) = &good {
        zip.start_file(format!("{TOP}/{}", STATE[0]), options)
            .map_err(zipped)?;
        zip.write_all(json).map_err(refused)?;
    }
    for name in listed(root)?.files {
        let small = name.to_lowercase();
        let Some(doc) = Doc::at(&small) else {
            continue;
        };
        if doc.kind == Kind::Settings && good.is_some() {
            continue;
        }
        // Thrown away since.
        let Some(mut json) = read(&doc)? else {
            continue;
        };
        if doc.kind == Kind::Connections {
            // In a file that can't be used it can't be told what a secret is, so it isn't in the backup.
            let Some((blank, at)) = secrets::blanked(root, &json) else {
                hidden.push(CONNECTIONS.to_string());
                unread.push((LackWhy::Unreadable, CONNECTIONS.to_string()));
                continue;
            };
            hidden.extend(at.into_iter().map(|at| format!("{CONNECTIONS}: {at}")));
            json = blank;
        }
        // Written by hand while the server runs, it can have a password in an address, and that isn't in the backup.
        if doc.kind == Kind::Settings
            && text::usable(&super::settings::now(&json), "Settings").is_err()
            && let Some(rest) = super::settings::without_address(&json)
        {
            json = rest;
        }
        if is_damaged(root, doc.kind, &json) {
            unread.push((LackWhy::Unreadable, name.clone()));
        }
        let name = if small.starts_with("state/") {
            &small
        } else {
            &name
        };
        zip.start_file(format!("{TOP}/{name}"), options)
            .map_err(zipped)?;
        zip.write_all(&json).map_err(refused)?;
    }
    have_documents();
    pace.slow();
    let Listed {
        files,
        mut left,
        mut lacks,
    } = listed(root)?;
    left.append(&mut hidden);
    lacks.extend(unread);
    for name in files {
        if Doc::at(&name.to_lowercase()).is_some() {
            continue;
        }
        let file = match disk::retry(|| File::open(root.join(&name))) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            opened => opened.map_err(refused)?,
        };
        let options = if is_packed(&name) {
            options.compression_method(CompressionMethod::Stored)
        } else {
            options
        };
        zip.start_file(format!("{TOP}/{name}"), options)
            .map_err(zipped)?;
        io::copy(&mut pace.of(file), &mut zip).map_err(refused)?;
    }
    pace.over();
    let mut lacks_list = |name: &str| {
        left.push(name.to_string());
        lacks.push((LackWhy::Unreadable, name.to_string()));
    };
    let packages = for_backup(root).unwrap_or_else(|_| {
        lacks_list(INSTALLED);
        Vec::new()
    });
    let sent = sent::for_backup(root).unwrap_or_else(|_| {
        lacks_list(sent::FILE);
        Value::Null
    });
    let about = json!({
        "format": FORMAT,
        "program": env!("CARGO_PKG_VERSION"),
        "made": clock::iso(clock::now()),
        "left": left,
        "packages": packages,
        "sent": sent,
    });
    zip.start_file(format!("{TOP}/{ABOUT}"), options)
        .map_err(zipped)?;
    zip.write_all(about.to_string().as_bytes())
        .map_err(refused)?;
    let out = zip.finish().map_err(zipped)?;
    out.sync_all().map_err(refused)?;
    Ok((left, lacks))
}

/// The first of what is wrong, in a sentence, and how many more there are.
pub fn told(why: Vec<(String, String)>) -> String {
    let more = why.len().saturating_sub(TOLD);
    let mut told: Vec<String> = why.into_iter().take(TOLD).map(|(why, _)| why).collect();
    if more > 0 {
        told.push(format!("and {more} more"));
    }
    told.join("; ")
}

/// Makes a backup. One is made at a time.
pub fn make(
    root: &Path,
    why: Why,
    instead: Option<Instead>,
    read: ReadDoc<'_>,
    have_documents: impl FnOnce(),
    pace: &Pace<'_>,
) -> Result<Made, Refused> {
    let (name, (left, lacks)) = put(root, why, |out, new| {
        let not_in_it = pack(root, out, instead, read, have_documents, pace)?;
        // Whether it can be put back, looked at as it is then, before it counts as a backup.
        check_archive(new, &LIMITS).map_err(|why| Refused::Failed(told(why)))?;
        Ok(not_in_it)
    })?;
    Ok(Made { name, left, lacks })
}

/// Of those that Sidegrid makes by itself, takes the oldest away when there are more than ten. `keep` is one that stays whatever its age.
pub fn prune(root: &Path, keep: Option<&str>) {
    drop_old(root, Why::is_automatic, KEPT, keep);
}

/// The same of those on a schedule, and of no other.
pub fn prune_scheduled(root: &Path, kept: usize) {
    drop_old(root, |why| why == Why::Schedule, kept, None);
}

fn drop_old(root: &Path, is_one: impl Fn(Why) -> bool, kept: usize, keep: Option<&str>) {
    let all = all(root).unwrap_or_default();
    let old = all.iter().map(|(name, _)| name.as_str());
    let old = old.filter(|name| is_one(why(name)));
    for old in old.skip(kept).filter(|old| Some(*old) != keep) {
        let _ = disk::remove(root, &file(root, old));
    }
}
