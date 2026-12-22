//! Backups: what the user made and set in one zip in `backups/`, the last ten. The number in front of the name says the order they were
//! made in, whatever the clock said.
use super::{Doc, Kind, Refused, disk, secrets, text};
use crate::clock;
use crate::packages::for_backup;
use serde_json::json;
use sidegrid_formats::{Limits, belongs, check_archive, name_problem};
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

/// The one folder in the zip. What is read back has one folder, as a package has.
pub const TOP: &str = "sidegrid-backup";
pub const ABOUT: &str = "backup.json";
pub const FORMAT: u64 = 1;
const FOLDER: &str = "backups";
const KEPT: usize = 10;
/// This many names are said when something is refused.
pub const TOLD: usize = 20;

/// The files of `state/` that are in a backup. The rest there is this PC's own, and a restore leaves it as it is.
pub const STATE: [&str; 5] = [
    "state/settings.json",
    "state/displays.json",
    "state/connections.json",
    "state/alerts.json",
    "state/library.json",
];
const CONNECTIONS: &str = STATE[2];
/// What the app writes in `state/` for itself: nobody misses it in a backup. So is what a source keeps, which goes with its connection.
const OWN: [&str; 15] = [
    "run.json",
    // Where the server was last, and which displays didn't come along.
    "ports.json",
    // What the plugins noted, for the next start.
    "plugins",
    // A key belongs to this PC, and what an alert said can be private.
    "remotes.json",
    "alert-history.json",
    // What was written into the settings of this PC's coding agents, their key, and what they were answered.
    "agents.json",
    "agents.key",
    "agent-answers.json",
    "program.json",
    "days.json",
    "trash",
    "set-aside",
    "replaced",
    "replacing",
    "last-good",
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

pub struct Made {
    pub name: String,
    /// What is on this PC and not in it.
    pub left: Vec<String>,
}

/// The number a name begins with. None for a name that is not given here.
fn number(name: &str) -> Option<u64> {
    let (number, stamp) = name.split_once('-')?;
    let digits = number.len() >= 6 && number.bytes().all(|b| b.is_ascii_digit());
    (digits && clock::is_stamp(stamp)).then(|| number.parse().ok())?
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
    let file = root.join(FOLDER).join(format!("{name}.zip"));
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
        ["mine", "changes", ..] | ["state", ..] => Doc::at(name).is_some(),
        _ => false,
    }
}

/// Every known file below this folder, by its name from the data folder down, and the names of the others.
fn gather(
    root: &Path,
    name: &str,
    left: &mut Vec<String>,
    files: &mut Vec<String>,
) -> io::Result<()> {
    for entry in disk::names(root, &root.join(name))? {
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
        if unfit || disk::has_link(root, &path) {
            left.push(inner);
        } else if path.is_dir() {
            gather(root, &inner, left, files)?;
        } else if is_known(&inner.to_lowercase()) {
            files.push(inner);
        } else {
            left.push(inner);
        }
    }
    Ok(())
}

/// Everything there is to put in a backup, and the names of what is not. None when it is too much.
fn listed(root: &Path) -> Result<(Vec<String>, Vec<String>), Refused> {
    let (mut files, mut left) = (Vec::new(), Vec::new());
    for folder in ["mine", "state"] {
        gather(root, folder, &mut left, &mut files).map_err(|e| disk::refused(&e))?;
    }
    let size = |name: &String| std::fs::metadata(root.join(name)).map_or(0, |m| m.len());
    let whole = ROOM + files.iter().map(size).sum::<u64>();
    if files.len() >= LIMITS.files || whole > LIMITS.bytes {
        let why = "There is more than one backup can hold: 4 GB, or 60,000 files.";
        return Err(Refused::Failed(why.into()));
    }
    Ok((files, left))
}

/// How a document is read: as it is at one moment, while others are saved.
pub type ReadDoc<'a> = &'a dyn Fn(&Doc) -> Result<Option<Vec<u8>>, Refused>;

/// The documents come first, each read whole at one moment, and what lies beside them after: a picture is there before a document
/// names it. `have_documents` is called in between. Gives the names of what is not in it.
fn pack(
    root: &Path,
    out: File,
    read: ReadDoc<'_>,
    have_documents: impl FnOnce(),
) -> Result<Vec<String>, Refused> {
    let refused = |e: io::Error| disk::refused(&e);
    let zipped = |e: zip::result::ZipError| disk::refused(&e.into());
    let mut zip = ZipWriter::new(out);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut hidden = Vec::new();
    for name in listed(root)?.0 {
        let small = name.to_lowercase();
        let Some(doc) = Doc::at(&small) else {
            continue;
        };
        // Thrown away since.
        let Some(mut json) = read(&doc)? else {
            continue;
        };
        if doc.kind == Kind::Connections {
            // In a file that can't be used it can't be told what a secret is, so it isn't in the backup.
            let Some((blank, at)) = secrets::blanked(root, &json) else {
                hidden.push(CONNECTIONS.to_string());
                continue;
            };
            hidden.extend(at.into_iter().map(|at| format!("{CONNECTIONS}: {at}")));
            json = blank;
        }
        // Written by hand while the server runs, it can have a password in an address, and that isn't in the backup.
        if doc.kind == Kind::Settings
            && text::usable(&json, "Settings").is_err()
            && let Some(rest) = super::settings::without_address(&json)
        {
            json = rest;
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
    let (files, mut left) = listed(root)?;
    left.append(&mut hidden);
    for name in files {
        if Doc::at(&name.to_lowercase()).is_some() {
            continue;
        }
        let mut file = match disk::retry(|| File::open(root.join(&name))) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            opened => opened.map_err(refused)?,
        };
        zip.start_file(format!("{TOP}/{name}"), options)
            .map_err(zipped)?;
        io::copy(&mut file, &mut zip).map_err(refused)?;
    }
    let about = json!({
        "format": FORMAT,
        "program": env!("CARGO_PKG_VERSION"),
        "made": clock::iso(clock::now()),
        "left": left,
        "packages": for_backup(root),
    });
    zip.start_file(format!("{TOP}/{ABOUT}"), options)
        .map_err(zipped)?;
    zip.write_all(about.to_string().as_bytes())
        .map_err(refused)?;
    let out = zip.finish().map_err(zipped)?;
    out.sync_all().map_err(refused)?;
    Ok(left)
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

/// Makes a backup, and takes away the oldest when there are more than ten. `keep` is one that stays whatever its age. One is made at
/// a time.
pub fn make(
    root: &Path,
    keep: Option<&str>,
    read: ReadDoc<'_>,
    have_documents: impl FnOnce(),
) -> Result<Made, Refused> {
    let refused = |e: io::Error| disk::refused(&e);
    let before = all(root).map_err(refused)?;
    let last = before.first().and_then(|(name, _)| number(name));
    let number = last.unwrap_or(0) + 1;
    let name = format!("{number:06}-{}", clock::stamp(clock::now()));
    let file = |name: &str| root.join(FOLDER).join(format!("{name}.zip"));
    let new = disk::make_new(root, &file(&name), b"").map_err(refused)?;
    let made = File::create(&new)
        .map_err(refused)
        .and_then(|out| pack(root, out, read, have_documents))
        .and_then(|left| {
            // Whether it can be put back, looked at as it is then, before it counts as a backup.
            check_archive(&new, &LIMITS).map_err(|why| Refused::Failed(told(why)))?;
            disk::take(root, &new, &file(&name)).map_err(refused)?;
            Ok(left)
        });
    let left = made.inspect_err(|_| {
        let _ = disk::remove(root, &new);
    })?;
    // The one just made is not among them.
    for (old, _) in before.into_iter().skip(KEPT - 1) {
        if Some(old.as_str()) != keep {
            let _ = disk::remove(root, &file(&old));
        }
    }
    Ok(Made { name, left })
}
