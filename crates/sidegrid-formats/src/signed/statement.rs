//! What Themely says of one version of one package: which file it looked at, and what came out of it.
use super::{Keys, Reviewed, What, Wrong, read, sum, time, whole};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

const LABEL: &str = "sidegrid 2 package review\n";

/// Which file it has to be about.
#[derive(Debug, Clone, Copy)]
pub struct About<'a> {
    pub id: &'a str,
    pub version: &'a str,
    /// The SHA-256 of the file.
    pub file: &'a str,
}

/// `themely.json`, which is not in the package but beside it. The key of a publisher is always null: nobody but Themely signs.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct File {
    statement: Signed,
    #[serde(rename = "publisherKey")]
    _publisher_key: (),
    minisign: String,
}

/// The statement as it is signed: its fields in the order of the alphabet, without a space. So they stand here in that order, and
/// all of them have to be there.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Signed {
    #[serde(deserialize_with = "whole")]
    checks_version: u64,
    grants_hash: String,
    issued_at: String,
    kind: String,
    #[serde(deserialize_with = "sum")]
    manifest_sha256: String,
    package_id: String,
    publisher_key_id: (),
    review_level: String,
    #[serde(deserialize_with = "sum")]
    source_hash: String,
    version: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    /// What the folder has to be once it is unpacked, as [`digest`](crate::digest()) gives it.
    pub folder: String,
    pub reviewed: Reviewed,
    pub issued_at: Timestamp,
}

impl Statement {
    /// What `themely.json` says, when one of the keys signed it and it is about this one.
    pub fn read(bytes: &[u8], keys: &Keys, about: &About<'_>) -> Result<Self, Wrong> {
        let what = What::Statement;
        let damaged = |why: &str| Wrong::Damaged {
            what,
            why: why.into(),
        };
        let File {
            statement: own,
            minisign,
            ..
        } = read(what, bytes, None)?;
        let signed = serde_json::to_string(&own).map_err(|e| damaged(&e.to_string()))?;
        keys.check(what, LABEL, signed.as_bytes(), &minisign)?;
        if own.kind != "package" {
            return Err(damaged("it is about something else than a package"));
        }
        if (own.package_id.as_str(), own.version.as_str()) != (about.id, about.version) {
            return Err(Wrong::Package {
                id: own.package_id,
                version: own.version,
            });
        }
        if own.source_hash != about.file {
            return Err(Wrong::File);
        }
        let reviewed = Reviewed::deserialize(Value::from(own.review_level));
        let issued_at = time(Value::from(own.issued_at));
        Ok(Self {
            folder: own.manifest_sha256,
            reviewed: reviewed.map_err(|_| damaged("nobody knows who looked at it"))?,
            issued_at: issued_at.map_err(|e| damaged(&e.to_string()))?,
        })
    }

    /// Whether this is what came out of the file that Themely looked at. `folder`: its number.
    pub fn check(&self, folder: &str) -> Result<(), Wrong> {
        if folder == self.folder {
            return Ok(());
        }
        Err(Wrong::Folder)
    }
}
