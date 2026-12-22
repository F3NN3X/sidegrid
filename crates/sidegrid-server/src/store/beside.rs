//! What lies beside a document in the folder of a screen, a widget or a theme: pictures, fonts, a script.
use super::{Kind, disk};
use sidegrid_formats::belongs;
use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Folders nested deeper than this hold nothing of it, as in a package.
const DEEPEST: usize = 8;

pub struct Beside {
    /// From its folder down, such as `files/desk.webp`.
    pub name: String,
    pub path: PathBuf,
    /// Another one when it was written again. It isn't read for that: it can be large.
    /// Other content with the same size and time isn't told.
    pub version: String,
}

/// When a file was written and how large it is. None when it isn't there.
pub fn stamp(file: &Path) -> Option<String> {
    stamp_of(&std::fs::metadata(file).ok()?)
}

fn stamp_of(about: &Metadata) -> Option<String> {
    if !about.is_file() {
        return None;
    }
    let since = about
        .modified()
        .ok()?
        .duration_since(SystemTime::UNIX_EPOCH);
    Some(format!("{}-{}", since.ok()?.as_nanos(), about.len()))
}

/// Everything in this folder that is part of the one in it. A link is not, and nothing behind one.
pub fn all(root: &Path, folder: &Path, kind: Kind) -> std::io::Result<Vec<Beside>> {
    let mut found = Vec::new();
    gather(root, folder, kind, &mut Vec::new(), &mut found)?;
    Ok(found)
}

fn gather(
    root: &Path,
    folder: &Path,
    kind: Kind,
    inside: &mut Vec<String>,
    found: &mut Vec<Beside>,
) -> std::io::Result<()> {
    for (entry, about) in disk::listed(root, folder)? {
        if entry.starts_with('.') || about.file_type().is_symlink() {
            continue;
        }
        let path = folder.join(&entry);
        inside.push(entry);
        if about.is_dir() {
            if inside.len() < DEEPEST {
                gather(root, &path, kind, inside, found)?;
            }
        } else if is_part(kind, inside)
            && let Some(stamp) = stamp_of(&about)
        {
            found.push(Beside {
                name: inside.join("/"),
                version: disk::version(stamp.as_bytes()),
                path,
            });
        }
        inside.pop();
    }
    Ok(())
}

/// Whether a file with this name is part of it, and not the document itself.
fn is_part(kind: Kind, inside: &[String]) -> bool {
    let mut names = vec![kind.word(), "one"];
    names.extend(inside.iter().map(String::as_str));
    let is_document = matches!(inside, [file] if file.ends_with(".json"));
    !is_document && belongs(&names)
}
