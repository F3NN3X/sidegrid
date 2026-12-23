//! Whether a folder is still what it was: one number for all the names in it and all that is in its files.
use crate::package::{entries, is_link};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io;
use std::path::Path;

/// Why there is no such number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    pub why: String,
    /// Something in it is a link, and will be until somebody takes it away. Anything else can be over in a moment.
    pub link: bool,
}

impl Unread {
    fn link(name: &str) -> Self {
        Self {
            why: format!("{name} is a link"),
            link: true,
        }
    }

    fn now(why: String) -> Self {
        Self { why, link: false }
    }
}

/// What Windows puts in a folder that somebody looks at. It is no part of a package, and nothing reads it there.
const OF_WINDOWS: [&str; 2] = ["thumbs.db", "desktop.ini"];

/// It is another one when a file or a folder came, went, has another name or something else in it. A link is an error: what lies
/// behind it can change without this. That is so for the folder itself too. What Windows puts there by itself doesn't count.
pub fn digest(folder: &Path) -> Result<String, Unread> {
    digest_with(folder, &mut BTreeMap::new())
}

/// The same, and what is in the files that `kept` names is put there. It is what was summed up, and not read a second time: a file can
/// be another one by then.
pub fn digest_with(
    folder: &Path,
    kept: &mut BTreeMap<&'static str, Option<Vec<u8>>>,
) -> Result<String, Unread> {
    let about = fs::symlink_metadata(folder);
    let about = about.map_err(|e| Unread::now(format!("the folder cannot be read: {e}")))?;
    if is_link(&about) {
        return Err(Unread::link("the folder"));
    }
    let mut sum = Sha256::new();
    add(folder, "", &mut sum, kept)?;
    Ok(hex(&sum.finalize()))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn add(
    folder: &Path,
    within: &str,
    sum: &mut Sha256,
    kept: &mut BTreeMap<&'static str, Option<Vec<u8>>>,
) -> Result<(), Unread> {
    for entry in entries(folder).map_err(Unread::now)? {
        let name = format!("{within}{}", entry.name);
        if entry.link {
            return Err(Unread::link(&name));
        }
        if entry.folder {
            sum.update(format!("folder {name}\n"));
            add(&entry.path, &format!("{name}/"), sum, kept)?;
            continue;
        }
        if OF_WINDOWS.contains(&entry.name.to_ascii_lowercase().as_str()) {
            continue;
        }
        // What is in it goes in as a sum of its own, so no file can look like the next one's name.
        let mut own = Sum {
            sum: Sha256::new(),
            bytes: kept.contains_key(name.as_str()).then(Vec::new),
        };
        File::open(&entry.path)
            .and_then(|mut file| io::copy(&mut file, &mut own))
            .map_err(|e| Unread::now(format!("{name} cannot be read: {e}")))?;
        if let Some(kept) = kept.get_mut(name.as_str()) {
            *kept = own.bytes;
        }
        sum.update(format!("file {name}\n{}\n", hex(&own.sum.finalize())));
    }
    Ok(())
}

struct Sum {
    sum: Sha256,
    bytes: Option<Vec<u8>>,
}

impl io::Write for Sum {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.sum.update(bytes);
        if let Some(kept) = &mut self.bytes {
            kept.extend_from_slice(bytes);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
