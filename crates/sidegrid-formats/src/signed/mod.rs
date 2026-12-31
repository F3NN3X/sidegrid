//! What Themely signed: its list of keys, its catalog, and what it says of one version of one package. Read and held against its keys
//! here. Nothing in here asks anybody or looks at a clock: whoever calls gives the bytes, and says what was seen before.
//!
//! Each kind of thing has its own label in front of what is signed, so a signature of one is never one of another, and none of
//! InfoPanel Studio's is one here. `tools/themely/README.md` has all of it as it goes over the wire.
mod catalog;
mod keys;
mod market;
mod statement;

pub use catalog::{Author, Catalog, Listed, Needs, Pulled, Reviewed, Version};
pub use keys::Keys;
#[cfg(feature = "stand-in")]
pub use keys::stand_in;
pub use market::{MARKET, Market, Off, SIGNED, State, off};
pub use statement::{About, Statement};

pub use jiff::Timestamp;
use serde::de::{Deserialize, DeserializeOwned, Deserializer, Error};
use serde_json::Value;
use std::fmt;

/// Which of the three it is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Keys,
    Catalog,
    Statement,
}

impl fmt::Display for What {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Keys => "The list of Themely's keys",
            Self::Catalog => "Themely's catalog",
            Self::Statement => "Themely's statement about this package",
        })
    }
}

/// Why it is not believed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wrong {
    /// The list of keys is of another root than the one Sidegrid knows.
    Root,
    Signature(What),
    /// The key isn't on the list. A newer list may have it.
    UnknownKey {
        what: What,
        key: String,
    },
    TakenBack {
        what: What,
        key: String,
        reason: String,
    },
    Older {
        what: What,
        sequence: u64,
        seen: u64,
    },
    /// It has another shape, which a newer Sidegrid knows.
    Newer(What),
    Damaged {
        what: What,
        why: String,
    },
    /// The statement is about another package, or another version of it: which.
    Package {
        id: String,
        version: String,
    },
    /// The file is not the one that was signed for.
    File,
    /// What came out of the file is not.
    Folder,
}

impl fmt::Display for Wrong {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Root => write!(
                f,
                "{} uses an unrecognised root signing key. Check the package source.",
                What::Keys
            ),
            Self::Signature(what) => write!(f, "{what} isn't signed by Themely."),
            Self::UnknownKey { what, key } => write!(
                f,
                "{what} is signed with the key {key}, which isn't on Themely's list."
            ),
            Self::TakenBack { what, key, reason } => write!(
                f,
                "Themely revoked the key {key} used to sign {what}. Reason: {}.",
                reason.trim_end_matches('.')
            ),
            Self::Older {
                what,
                sequence,
                seen,
            } => write!(
                f,
                "{what} is outdated. Received revision {sequence} after revision {seen}."
            ),
            Self::Newer(what) => write!(f, "{what} is for a newer Sidegrid. Update Sidegrid."),
            Self::Damaged { what, why } => write!(f, "{what} can't be read: {why}."),
            Self::Package { id, version } => write!(
                f,
                "{} refers to a different package version ({id} {version}).",
                What::Statement
            ),
            Self::File => f.write_str("File does not match Themely's signed record."),
            Self::Folder => f.write_str("File contents do not match Themely's signed record."),
        }
    }
}

impl std::error::Error for Wrong {}

/// Reads what a signature was found to be right for. `known`: the field that says which shape it has, and the one that is known here.
fn read<T: DeserializeOwned>(
    what: What,
    bytes: &[u8],
    known: Option<(&str, u64)>,
) -> Result<T, Wrong> {
    let damaged = |why: String| Wrong::Damaged { what, why };
    let text = std::str::from_utf8(bytes).map_err(|_| damaged("it is no text".into()))?;
    if let Some((_, key)) = crate::dups::first(text) {
        return Err(damaged(format!("{key} is written twice in it")));
    }
    let doc: Value = serde_json::from_str(text).map_err(|_| damaged("it is no JSON".into()))?;
    if let Some((field, known)) = known {
        match doc[field].as_u64() {
            Some(own) if own == known => {}
            Some(own) if own > known => return Err(Wrong::Newer(what)),
            _ => return Err(damaged(format!("its {field} is not {known}"))),
        }
    }
    serde_json::from_value(doc).map_err(|e| {
        let why = e.to_string();
        let short = why.split(", expected").next().unwrap_or_default();
        damaged(short.to_string())
    })
}

fn is_hex(text: &str, length: usize) -> bool {
    text.len() == length
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A SHA-256 as everything here writes it.
fn sum<'de, D: Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    let text = String::deserialize(from)?;
    if is_hex(&text, 64) {
        return Ok(text);
    }
    Err(D::Error::custom("invalid SHA-256 checksum"))
}

/// The highest whole number that everybody who reads JSON has exactly: 2^53 - 1.
const HIGHEST: u64 = (1 << 53) - 1;

fn whole<'de, D: Deserializer<'de>>(from: D) -> Result<u64, D::Error> {
    let number = u64::deserialize(from)?;
    if number <= HIGHEST {
        return Ok(number);
    }
    Err(D::Error::custom("number exceeds the allowed maximum"))
}

fn time<'de, D: Deserializer<'de>>(from: D) -> Result<Timestamp, D::Error> {
    let text = String::deserialize(from)?;
    text.parse()
        .map_err(|_| D::Error::custom("invalid timestamp"))
}

/// Three numbers, and perhaps a word after a dash: `Package.version` in the schema.
pub fn is_version(text: &str) -> bool {
    let (numbers, word) = match text.split_once('-') {
        Some((numbers, word)) => (numbers, Some(word)),
        None => (text, None),
    };
    let is_number = |part: &str| {
        !part.is_empty()
            && part.bytes().all(|b| b.is_ascii_digit())
            && (part == "0" || !part.starts_with('0'))
    };
    let is_word = |word: &str| {
        !word.is_empty()
            && word
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
    };
    text.len() <= 40
        && numbers.split('.').count() == 3
        && numbers.split('.').all(is_number)
        && word.is_none_or(is_word)
}

fn version<'de, D: Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    let text = String::deserialize(from)?;
    if is_version(&text) {
        return Ok(text);
    }
    Err(D::Error::custom("invalid version"))
}
