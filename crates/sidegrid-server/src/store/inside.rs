//! What is in a backup, looked at without unpacking it, and what there is now to be replaced by it.
use super::backup::{self, ABOUT, DAMAGED, FORMAT, LIMITS, STATE, TOP, Why};
use super::{Doc, Kind, Refused, SECRETS, disk, text};
use crate::clock;
use serde_json::Value;
use sidegrid_formats::check_archive;
use sidegrid_formats::names::is_package;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use zip::ZipArchive;

/// No document is ever this large. A larger one would be read whole at each start.
pub const LARGEST_DOCUMENT: u64 = 16 * 1024 * 1024;
/// A text of a backup is told up to here: one from elsewhere can have anything in it.
const LONGEST: usize = 300;
const BUSY: &str = "Can't read this backup. Check file access or choose another.";
const PACKAGES: &str = "packages";
/// So many packages of it are told.
const MOST_PACKAGES: usize = 500;

/// How many there are of each.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Counts {
    pub screens: u64,
    pub widgets: u64,
    /// The shared parts in them.
    pub pieces: u64,
    pub themes: u64,
    /// What was changed about a theme.
    pub changes: u64,
    /// Pictures and the like, in the library.
    pub files: u64,
    pub displays: u64,
    pub connections: u64,
    pub alerts: u64,
    pub scenes: u64,
    pub settings: bool,
    /// By its settings other devices can connect.
    pub others: bool,
}

/// A package that was installed, by its title, and whether it is on this PC now.
pub struct Package {
    pub id: String,
    pub title: String,
    pub is_here: bool,
}

pub struct Inside {
    pub counts: Counts,
    pub made: Option<String>,
    pub program: String,
    pub packages: Vec<Package>,
    /// What wasn't put in it. The keys never are, so nothing is said of them here.
    pub left: Vec<String>,
}

/// One of the backups there are.
pub struct Backup {
    pub name: String,
    pub bytes: u64,
    /// By its name, for one that can't say it itself.
    pub made: String,
    pub why: Why,
    /// Or why it can't be used.
    pub inside: Result<Inside, String>,
}

/// Null when it can't be read.
fn document(json: Option<Vec<u8>>) -> Value {
    let doc = json.and_then(|json| serde_json::from_slice(text::without_mark(&json)).ok());
    doc.unwrap_or_default()
}

/// So many are in the list of a document.
fn length(json: Option<Vec<u8>>, list: &str) -> u64 {
    let doc = document(json);
    doc[list].as_array().map_or(0, |all| all.len() as u64)
}

/// By the names of the files, from the data folder down.
fn counted<'a>(
    names: impl Iterator<Item = &'a str>,
    mut read: impl FnMut(&str) -> Option<Vec<u8>>,
) -> Counts {
    let mut counts = Counts::default();
    for name in names {
        let small = name.to_lowercase();
        match Doc::at(&small).map(|doc| doc.kind) {
            Some(Kind::Screens) => counts.screens += 1,
            Some(Kind::Widgets) => counts.widgets += 1,
            Some(Kind::Pieces) => counts.pieces += 1,
            Some(Kind::Themes) => counts.themes += 1,
            Some(Kind::Changes) => counts.changes += 1,
            Some(Kind::Alerts) => counts.alerts = length(read(name), "alerts"),
            Some(Kind::Scenes) => counts.scenes = length(read(name), "scenes"),
            Some(Kind::Displays) => counts.displays = length(read(name), "displays"),
            Some(Kind::Connections) => counts.connections = length(read(name), "connections"),
            Some(Kind::Settings) => {
                counts.settings = true;
                counts.others = document(read(name))["network"]["others"] == true;
            }
            None if small.starts_with("mine/files/") => counts.files += 1,
            _ => {}
        }
    }
    counts
}

/// What there is now. None when it is more than a backup can hold, or can't be read.
pub fn now(root: &Path) -> Option<Counts> {
    let files = backup::listed(root).ok()?.files;
    let read = |name: &str| disk::read(root, &root.join(name)).ok().flatten();
    Some(counted(files.iter().map(String::as_str), read))
}

type Zip = ZipArchive<BufReader<File>>;

/// An entry, when it is no larger than a document can be, whatever it says of itself.
fn read(zip: &mut Zip, name: &str) -> Option<Vec<u8>> {
    let entry = zip.by_name(name).ok()?;
    let mut bytes = Vec::new();
    let most = LARGEST_DOCUMENT + 1;
    entry.take(most).read_to_end(&mut bytes).ok()?;
    ((bytes.len() as u64) < most).then_some(bytes)
}

fn short(text: &str) -> String {
    let text = text.chars().filter(|c| !c.is_control());
    text.take(LONGEST).collect()
}

/// What a backup says of itself, when it is one that this version can read.
pub fn about(json: Option<Vec<u8>>) -> Result<Value, String> {
    let about: Option<Value> = json.and_then(|json| serde_json::from_slice(&json).ok());
    let about = about.unwrap_or_default();
    match about.get("format").and_then(Value::as_u64) {
        Some(FORMAT) => Ok(about),
        Some(_) => Err("Update Sidegrid before restoring this newer backup.".into()),
        None => Err("Choose a Sidegrid backup file.".into()),
    }
}

fn opened(file: &Path) -> Result<Zip, String> {
    let zip = File::open(file).map_err(|_| BUSY)?;
    check_archive(file, &LIMITS).map_err(|_| DAMAGED)?;
    ZipArchive::new(BufReader::new(zip)).map_err(|_| DAMAGED.into())
}

fn inside(root: &Path, file: &Path) -> Result<Inside, String> {
    let mut zip = opened(file)?;
    let top = format!("{TOP}/");
    let about = about(read(&mut zip, &format!("{top}{ABOUT}")))?;
    let names: Vec<String> = zip
        .file_names()
        .flatten()
        .map(|name| name.to_string())
        .collect();
    let names = names.iter().filter_map(|name| name.strip_prefix(&top));
    let counts = counted(names, |name| read(&mut zip, &format!("{top}{name}")));
    let list = |key: &str| about[key].as_array().into_iter().flatten();
    let package = |own: &Value| {
        let id = own["id"].as_str().filter(|id| is_package(id))?;
        let title = short(own["title"].as_str().unwrap_or(id));
        Some(Package {
            is_here: root.join(PACKAGES).join(id).is_dir(),
            title: if title.trim().is_empty() {
                id.into()
            } else {
                title
            },
            id: id.into(),
        })
    };
    let made = about["made"].as_str().map(short);
    Ok(Inside {
        counts,
        made: made.filter(|made| clock::is_iso(made)),
        program: short(about["program"].as_str().unwrap_or_default()),
        packages: list("packages")
            .filter_map(package)
            .take(MOST_PACKAGES)
            .collect(),
        left: list("left")
            .filter_map(Value::as_str)
            .filter(|left| *left != SECRETS)
            .map(short)
            .collect(),
    })
}

/// Every backup there is, the newest first.
pub fn all(root: &Path) -> Result<Vec<Backup>, Refused> {
    let all = backup::all(root).map_err(|e| disk::refused(&e))?;
    let one = |(name, bytes): (String, u64)| {
        let file = backup::find(root, &name);
        let written = file.as_ref().map_or(0, |file| super::days::written(file));
        Backup {
            bytes,
            made: clock::iso_of_file(backup::since(&name), written),
            why: backup::why(&name),
            inside: match file {
                Ok(file) => inside(root, &file),
                Err(_) => Err(BUSY.into()),
            },
            name,
        }
    };
    Ok(all.into_iter().map(one).collect())
}

/// Reads all of one that comes from elsewhere, and keeps nothing of it: whether it is whole, is one of Sidegrid's, and doesn't unpack to
/// more than a backup or a document can be.
pub fn check(file: &Path) -> Result<(), String> {
    let mut zip = opened(file)?;
    about(read(&mut zip, &format!("{TOP}/{ABOUT}")))?;
    let mut room = LIMITS.bytes;
    for index in 0..zip.len() {
        let entry = zip.by_index(index).map_err(|_| DAMAGED)?;
        let name = entry.name().map_err(|_| DAMAGED)?;
        let name = name.to_lowercase();
        let own = name.split_once('/').map_or("", |(_, own)| own);
        let is_document = own == ABOUT || STATE.contains(&own) || Doc::at(own).is_some();
        let most = if is_document {
            LARGEST_DOCUMENT.min(room)
        } else {
            room
        };
        let mut entry = entry.take(most + 1);
        let read = std::io::copy(&mut entry, &mut std::io::sink());
        let read = read.map_err(|_| DAMAGED)?;
        if read > most {
            return Err("Backup exceeds the extracted size limit. Choose a smaller backup.".into());
        }
        room -= read;
    }
    Ok(())
}
