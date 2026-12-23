//! What Themely said of the packages that came from it: the `themely.json` of each, beside the list of what is installed. One that is about
//! another file than the one that is installed says nothing.
use crate::store::disk;
use serde_json::Value;
use sidegrid_formats::installed::Record;
use sidegrid_formats::signed::SIGNED;
use std::io;
use std::path::{Path, PathBuf};

/// One from a backup is somebody else's file.
const LONGEST: usize = 64 * 1024;

/// What Themely signed: the file of a package, what it said of that, and what has to come out of it. The signature was found to be right.
pub struct Signed {
    pub id: String,
    pub version: String,
    /// Whose it is on Themely. What the package says of that is only its own word.
    pub publisher: String,
    pub bytes: Vec<u8>,
    /// Its `themely.json`.
    pub word: Value,
    /// The number of its folder.
    pub folder: String,
}

fn file(root: &Path, id: &str) -> PathBuf {
    root.join(SIGNED).join(format!("{id}.json"))
}

/// What Themely said of what is installed under this name.
pub fn word(root: &Path, id: &str, own: &Record) -> Option<Value> {
    match whose(root, id, own) {
        Word::Theirs(word) => Some(word),
        _ => None,
    }
}

/// Whose word there is for what is installed.
pub enum Word {
    Theirs(Value),
    /// It isn't from Themely: from a folder, a file that nobody signed, or changed by the user, who said yes to that.
    Nobodys,
    /// It was read, and is damaged or about another file. So nobody knows what was said of this one.
    Damaged,
    /// It can't be read now.
    Unread,
}

pub fn whose(root: &Path, id: &str, own: &Record) -> Word {
    match disk::read(root, &file(root, id)) {
        Ok(None) => Word::Nobodys,
        Ok(Some(bytes)) => match serde_json::from_slice::<Value>(&bytes) {
            Ok(word) if own.was_here() && word["statement"]["sourceHash"] == own.file.as_str() => {
                Word::Theirs(word)
            }
            _ => Word::Damaged,
        },
        Err(_) => Word::Unread,
    }
}

/// Keeps it. None: nobody signed what is installed now, and what was said of the one before goes.
pub fn keep(root: &Path, id: &str, word: Option<&Value>) -> io::Result<()> {
    let file = file(root, id);
    match word {
        Some(word) => disk::write(root, &file, word.to_string().as_bytes()),
        None if disk::is_missing(&file) => Ok(()),
        None => disk::remove(root, &file),
    }
}

/// What a backup has of it, when it is about the version it names there.
pub fn from_backup(own: &Value) -> Option<&Value> {
    let word = own.get("word")?;
    let is_its = |ours: &str, theirs: &str| own[ours] == word["statement"][theirs];
    let fits = is_its("id", "packageId") && is_its("version", "version");
    (fits && word.to_string().len() <= LONGEST).then_some(word)
}
