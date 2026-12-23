//! Themely's catalog for Sidegrid 2: which packages there are, the file of each version by its sum, and which versions were pulled.
//! A field that isn't known here is passed over. One that has to be acted on comes with another `schema`.
use super::{Keys, What, Wrong, read, sum, time, version};
use crate::access::Access;
use crate::names::is_package;
use crate::pack::hex;
use jiff::Timestamp;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const LABEL: &str = "sidegrid 2 catalog\n";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub sequence: u64,
    #[serde(deserialize_with = "time")]
    pub issued_at: Timestamp,
    #[serde(deserialize_with = "time")]
    pub expires_at: Timestamp,
    pub packages: Vec<Listed>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Listed {
    pub id: String,
    pub title: String,
    pub author: Author,
    /// What lies in it: `plugin`, `widgets`, `themes`, `screens`.
    pub kinds: Vec<String>,
    /// Empty when all of its versions were pulled.
    pub latest: String,
    /// The newest first. None that was pulled.
    pub versions: Vec<Version>,
    #[serde(default)]
    pub pulled: Vec<Pulled>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Author {
    pub login: String,
    #[serde(default)]
    pub verified: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    #[serde(deserialize_with = "version")]
    pub version: String,
    #[serde(default)]
    pub needs: Needs,
    #[serde(deserialize_with = "sum")]
    pub sha256: String,
    pub size: u64,
    /// Whether a theme in it has something that moves.
    pub moves: bool,
    /// What Themely found that it may do. It is shown and never compared: the app works its own list out, and asks about that.
    pub may: Vec<Access>,
    pub review_level: Reviewed,
    /// Where its file and its statement are, on Themely.
    pub download: String,
    pub statement: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Needs {
    pub sidegrid: Option<String>,
    pub packages: BTreeMap<String, String>,
}

/// Who looked at it: a program, or a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reviewed {
    Automated,
    Reviewed,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Pulled {
    #[serde(deserialize_with = "version")]
    pub version: String,
    pub reason: String,
    #[serde(deserialize_with = "time")]
    pub at: Timestamp,
}

/// Whether it leads to Themely's own addresses and nowhere else.
fn is_path(path: &str) -> bool {
    path.starts_with("/api/")
        && !path.contains("..")
        && !path.contains("//")
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'-' | b'_'))
}

impl Listed {
    /// What is wrong with it, in words that go behind "can't be read".
    fn wrong(&self) -> Option<&'static str> {
        let has = |version: &str| self.versions.iter().any(|own| own.version == version);
        let is_there = |own: &Version| is_path(&own.download) && is_path(&own.statement);
        if !is_package(&self.id) {
            Some("a package in it has a name that is none")
        } else if !self.versions.iter().all(is_there) {
            Some("a file in it is somewhere else")
        } else if self.pulled.iter().any(|own| has(&own.version)) {
            Some("a version in it is there and pulled")
        } else if self.versions.is_empty() != self.latest.is_empty()
            || !(self.latest.is_empty() || has(&self.latest))
        {
            Some("the latest version of a package isn't in it")
        } else {
            None
        }
    }

    pub fn version(&self, version: &str) -> Option<&Version> {
        self.versions.iter().find(|own| own.version == version)
    }

    pub fn pulled(&self, version: &str) -> Option<&Pulled> {
        self.pulled.iter().find(|own| own.version == version)
    }
}

impl Version {
    /// Whether these bytes are its file.
    pub fn check(&self, file: &[u8]) -> Result<(), Wrong> {
        if file.len() as u64 == self.size && hex(&Sha256::digest(file)) == self.sha256 {
            return Ok(());
        }
        Err(Wrong::File)
    }
}

impl Catalog {
    /// The catalog in these bytes, when one of the keys signed exactly them. `seen`: the highest number of one that was ever here.
    /// Whether it is past its date is for who uses it: what it pulls holds then too, and nothing is installed from it.
    pub fn read(bytes: &[u8], minisig: &str, keys: &Keys, seen: u64) -> Result<Self, Wrong> {
        let what = What::Catalog;
        keys.check(what, LABEL, bytes, minisig)?;
        let own: Self = read(what, bytes, Some(("schema", 2)))?;
        if own.sequence < seen {
            let sequence = own.sequence;
            return Err(Wrong::Older {
                what,
                sequence,
                seen,
            });
        }
        let mut ids: Vec<_> = own.packages.iter().map(|one| &one.id).collect();
        ids.sort();
        let is_twice = ids.windows(2).any(|two| two[0] == two[1]);
        let twice = is_twice.then_some("a package is in it twice");
        match twice.or_else(|| own.packages.iter().find_map(Listed::wrong)) {
            Some(why) => Err(Wrong::Damaged {
                what,
                why: why.into(),
            }),
            None => Ok(own),
        }
    }

    /// Whether something may still be installed from it.
    pub fn is_current(&self, now: Timestamp) -> bool {
        now < self.expires_at
    }

    pub fn package(&self, id: &str) -> Option<&Listed> {
        self.packages.iter().find(|own| own.id == id)
    }
}
