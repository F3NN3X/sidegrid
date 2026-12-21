//! Packing a folder: the same files give the same bytes on every PC.
use super::{EXTENSION, LARGEST_FILE, MOST_BYTES, MOST_FILES, read};
use crate::drawing;
use crate::finding::{Report, Sink};
use crate::package::{
    Folder, MOST_FOLDERS, Setup, belongs, belongs_folder, check_package, entries, folder_name,
    read_json,
};
use serde_json::Value;
use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter, result::ZipError};

/// The one level every package is compressed at.
const LEVEL: i64 = 6;
/// What every entry says about itself, so nothing about the PC it was packed on is in the file.
const MODE: u32 = 0o644;
/// What lies in a package's folder for whoever writes it: not packed, and not worth naming.
const WRITER_FILES: [&str; 1] = ["AGENTS.md"];

/// What was written.
#[derive(Debug)]
pub struct Packed {
    pub file: PathBuf,
    pub files: usize,
    /// What the files come to unpacked.
    pub bytes: u64,
    /// What was not taken in, by its place in the package.
    pub left_out: Vec<String>,
}

/// Why nothing was written.
#[derive(Debug)]
pub enum Refused {
    /// The package has errors in it: what the check says.
    Mistakes(Report),
    /// Something else is in the way.
    Cannot(String),
}

impl From<String> for Refused {
    fn from(why: String) -> Self {
        Self::Cannot(why)
    }
}

/// What is found in the folder: what goes in, and what is left out and why it can be named.
struct Found {
    files: Vec<(String, PathBuf)>,
    left_out: Vec<String>,
    /// Hidden or system files and folders that a package needs: never left out without a word.
    hidden: Vec<String>,
    folders: usize,
}

/// Packs the folder into `<id>-<version>.sidegrid` in `out` (a file that ends in `.sidegrid`, or a folder; the current folder when
/// not given). It refuses a package that the check finds errors in. `dev/` is left out. So is everything else that is not a known
/// part of a package, and each of those is named. A file that is there is replaced only when it is a `.sidegrid` file, and only
/// by a finished one.
pub fn pack(folder: &Path, out: Option<&Path>, setup: &Setup) -> Result<Packed, Refused> {
    let (bytes, found, total) = checked(folder, setup)?;
    let id = folder_name(folder);
    let version = read_json(&folder.join("sidegrid.json"), &mut Sink::new(""))
        .and_then(|m| m.get("version").and_then(Value::as_str).map(str::to_string))
        .ok_or_else(|| "sidegrid.json has no version".to_string())?;
    let target = match out {
        Some(out) if out.is_dir() => out.join(format!("{id}-{version}.{EXTENSION}")),
        Some(out) => out.to_path_buf(),
        None => PathBuf::from(format!("{id}-{version}.{EXTENSION}")),
    };
    if target.extension().is_none_or(|e| e != EXTENSION) {
        return Err(format!(
            "{} does not end in .{EXTENSION}: only such a file is written",
            target.display()
        )
        .into());
    }
    replace(&target, &bytes)?;
    Ok(Packed {
        file: target,
        files: found.files.len(),
        bytes: total,
        left_out: found.left_out,
    })
}

/// The bytes of the folder as a package, and nothing is written: for whoever installs it from there, just as from a file.
pub fn packed(folder: &Path, setup: &Setup) -> Result<Vec<u8>, Refused> {
    checked(folder, setup).map(|(bytes, ..)| bytes)
}

/// The bytes of the package, what went in, and what that comes to unpacked. They have been read back.
fn checked(folder: &Path, setup: &Setup) -> Result<(Vec<u8>, Found, u64), Refused> {
    let setup = setup.clone().folder(Folder::Package);
    let report = check_package(folder, &setup);
    if report.errors() > 0 {
        return Err(Refused::Mistakes(report));
    }
    let id = folder_name(folder);
    let mut found = Found {
        files: Vec::new(),
        left_out: Vec::new(),
        hidden: Vec::new(),
        folders: 0,
    };
    gather(folder, &mut Vec::new(), &mut found)?;
    // The order is the names', byte by byte, and nothing else's: not the disk's, not the PC's.
    if !found.hidden.is_empty() {
        return Err(format!(
            "these are hidden or system files that the package needs, and they are not packed without a word: {}. Make them plain files",
            found.hidden.join(", ")
        )
        .into());
    }
    found.files.sort_by(|a, b| a.0.cmp(&b.0));
    found.left_out.sort();
    if found.files.len() > MOST_FILES {
        return Err(format!(
            "the package has {} files, and {MOST_FILES} is the most",
            found.files.len()
        )
        .into());
    }
    if found.folders > MOST_FOLDERS {
        return Err(format!(
            "the package has {} folders, and {MOST_FOLDERS} is the most",
            found.folders
        )
        .into());
    }
    let (bytes, total) = write_all(&id, &found.files)?;
    if bytes.len() as u64 > LARGEST_FILE {
        return Err(format!(
            "the package file would be larger than {} MB, which is the most a package is",
            LARGEST_FILE / (1024 * 1024)
        )
        .into());
    }
    // The finished bytes are read as anyone who gets the file reads them, before they are written anywhere.
    read::verify(&bytes, &setup).map_err(|problems| {
        let said: Vec<String> = problems.into_iter().map(|(p, _)| p).collect();
        Refused::Cannot(format!(
            "the package would not read back: {}",
            said.join("; ")
        ))
    })?;
    Ok((bytes, found, total))
}

/// Writes a new file beside the target and moves it over the target, so a target is never half written.
fn replace(target: &Path, bytes: &[u8]) -> Result<(), String> {
    if target.is_dir() {
        return Err(format!("{} is a folder", target.display()));
    }
    let mut part = target.as_os_str().to_os_string();
    part.push(format!(".part-{}", std::process::id()));
    let part = PathBuf::from(part);
    let wrong = |e: std::io::Error| format!("cannot write {}: {e}", target.display());
    let _ = fs::remove_file(&part);
    fs::File::create_new(&part)
        .and_then(|mut f| f.write_all(bytes))
        .map_err(wrong)?;
    fs::rename(&part, target).map_err(|e| {
        let _ = fs::remove_file(&part);
        wrong(e)
    })
}

/// The files that belong to a package: their names from the folder down, joined with /, and where they are. The rest is named.
fn gather(dir: &Path, parts: &mut Vec<String>, found: &mut Found) -> Result<(), String> {
    for entry in entries(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))? {
        parts.push(entry.name.clone());
        let rel = parts.join("/");
        let names: Vec<&str> = parts.iter().map(String::as_str).collect();
        if parts.len() == 1 && entry.name == "dev" {
            // Made to stay behind.
        } else if entry.hidden
            && !entry.link
            && !entry.name.starts_with('.')
            && if entry.folder {
                belongs_folder(&names)
            } else {
                belongs(&names)
            }
        {
            found.hidden.push(rel);
        } else if entry.link || entry.hidden {
            found.left_out.push(rel);
        } else if entry.folder {
            found.folders += 1;
            gather(&entry.path, parts, found)?;
        } else if belongs(&names) {
            found.files.push((rel, entry.path));
        } else if !(parts.len() == 1 && WRITER_FILES.contains(&entry.name.as_str())) {
            found.left_out.push(rel);
        }
        parts.pop();
    }
    Ok(())
}

/// The archive, and what the files come to.
fn write_all(id: &str, files: &[(String, PathBuf)]) -> Result<(Vec<u8>, u64), String> {
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(LEVEL))
        .last_modified_time(DateTime::default())
        .unix_permissions(MODE)
        .system(zip::System::Unix);
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let mut total = 0u64;
    let wrong = |e: ZipError| format!("cannot write the archive: {e}");
    for (name, path) in files {
        let mut bytes =
            fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        if let Some(kind) = svg_kind(name, path) {
            bytes = clean_svg(name, &bytes, kind)?;
        }
        total += bytes.len() as u64;
        if total > MOST_BYTES {
            return Err(format!(
                "the package is more than {} MB unpacked, which is the most",
                MOST_BYTES / (1024 * 1024)
            ));
        }
        writer
            .start_file(format!("{id}/{name}"), options)
            .map_err(wrong)?;
        writer
            .write_all(&bytes)
            .map_err(|e| format!("cannot write the archive: {e}"))?;
    }
    let done = writer.finish().map_err(wrong)?;
    Ok((done.into_inner(), total))
}

/// What kind of picture a file of the package is, when it is an SVG: those are packed as `drawing::clean` writes them.
fn svg_kind(name: &str, path: &Path) -> Option<drawing::Kind> {
    if !name.ends_with(".svg") {
        return None;
    }
    let parts: Vec<&str> = name.split('/').collect();
    match parts.as_slice() {
        ["themes", _, "drawings", file] => {
            let stem = file.strip_suffix(".svg").unwrap_or(file);
            let theme = path.parent()?.parent()?.join("theme.json");
            let gauges = fs::read_to_string(theme)
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                .map(|doc| crate::theme::drawings_named(&doc).1)
                .unwrap_or_default();
            Some(drawing::Kind::of(stem, &gauges))
        }
        ["themes", _, "icons", _] | ["icons", _] => Some(drawing::Kind::Icon),
        _ => Some(drawing::Kind::Picture),
    }
}

/// The clean copy of a drawing, an icon or an SVG picture.
fn clean_svg(name: &str, bytes: &[u8], kind: drawing::Kind) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| format!("{name} is not UTF-8"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    drawing::clean(text, kind)
        .map(String::into_bytes)
        .map_err(|found| {
            let said: Vec<String> = found.iter().map(|f| f.problem.clone()).collect();
            format!("{name} cannot be written clean: {}", said.join("; "))
        })
}
