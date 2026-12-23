//! Themely's keys. The root signs one thing, the list of the others, and Sidegrid knows only the root: when Themely changes the key it
//! signs with, or takes one back, the list says so, and Sidegrid needs no update for it.
use super::{What, Wrong, read, time, whole};
use jiff::Timestamp;
use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;
use std::collections::BTreeMap;
#[cfg(feature = "stand-in")]
use std::sync::OnceLock;

/// Themely's root key, CE574864C4FFE2D0.
const ROOT: &str = "RWTQ4v/EZEhXzvqxQJpQ3577pEygaMwe69yRvcNEwodKMd+gP9nJYfXf";
const LABEL: &str = "themely signing keys 1\n";

#[cfg(feature = "stand-in")]
static STAND_IN: OnceLock<String> = OnceLock::new();

/// From here on this is the root, and Themely's own is none. For tests, before any list is read.
#[cfg(feature = "stand-in")]
pub fn stand_in(root: &str) {
    assert!(Key::parse(root).is_some(), "a key");
    assert!(STAND_IN.set(root.into()).is_ok(), "nothing was read before");
}

fn root() -> Option<Key> {
    #[cfg(feature = "stand-in")]
    if let Some(root) = STAND_IN.get() {
        return Key::parse(root);
    }
    Key::parse(ROOT)
}

/// The first twelve bytes of a line of minisign's: which kind it is, and the id of the key.
fn head(line: &str) -> Option<[u8; 12]> {
    let letters = line.as_bytes().get(..16)?;
    let mut bytes = [0; 12];
    for (four, three) in letters.chunks(4).zip(bytes.chunks_mut(3)) {
        let mut all = 0u32;
        for letter in four {
            let value = match letter {
                b'A'..=b'Z' => letter - b'A',
                b'a'..=b'z' => letter - b'a' + 26,
                b'0'..=b'9' => letter - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            };
            all = all << 6 | u32::from(value);
        }
        three.copy_from_slice(&all.to_be_bytes()[1..]);
    }
    Some(bytes)
}

/// The id as minisign writes it: the eight bytes as one number, the last one first.
fn id(head: &[u8; 12]) -> String {
    head[2..10]
        .iter()
        .rev()
        .map(|b| format!("{b:02X}"))
        .collect()
}

/// The key a signature says it was made with.
fn signer(minisig: &str) -> Option<String> {
    minisig.lines().nth(1).and_then(head).map(|head| id(&head))
}

#[derive(Clone)]
struct Key {
    id: String,
    key: PublicKey,
}

impl Key {
    /// From minisign's line. Only one for Ed25519, which is what everybody here signs with.
    fn parse(line: &str) -> Option<Self> {
        let head = head(line).filter(|head| head.starts_with(b"Ed"))?;
        let key = PublicKey::from_base64(line).ok()?;
        Some(Self { id: id(&head), key })
    }

    /// Whether it signed the label and these bytes, in minisign's pre-hashed way and no older one.
    fn signed(&self, label: &str, bytes: &[u8], minisig: &str) -> bool {
        let all = [label.as_bytes(), bytes].concat();
        Signature::decode(minisig).is_ok_and(|by| self.key.verify(&all, &by, false).is_ok())
    }
}

/// The file. A field that isn't known makes it another format, and that has another number.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct File {
    #[serde(rename = "format")]
    _format: u64,
    #[serde(deserialize_with = "whole")]
    sequence: u64,
    #[serde(deserialize_with = "time")]
    issued_at: Timestamp,
    root: String,
    keys: Vec<OfFile>,
    revoked: Vec<Revoked>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct OfFile {
    key_id: String,
    key: String,
    #[serde(rename = "status")]
    _status: Status,
}

/// One that is retired signs nothing new, and what it signed goes on.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Status {
    Active,
    Next,
    Retired,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Revoked {
    key_id: String,
    reason: String,
    #[serde(rename = "at", deserialize_with = "time")]
    _at: Timestamp,
}

/// The keys that Themely signs with, as its root says.
#[derive(Clone)]
pub struct Keys {
    pub sequence: u64,
    pub issued_at: Timestamp,
    keys: BTreeMap<String, Key>,
    /// By id: why it was taken back. One of these is never believed, wherever else it is named.
    taken_back: BTreeMap<String, String>,
}

impl Keys {
    /// The list in these bytes, when the root signed exactly them. `seen`: the highest number of a list that was ever here.
    pub fn read(bytes: &[u8], minisig: &str, seen: u64) -> Result<Self, Wrong> {
        let what = What::Keys;
        let root = root().ok_or(Wrong::Root)?;
        if signer(minisig).ok_or(Wrong::Signature(what))? != root.id {
            return Err(Wrong::Root);
        }
        if !root.signed(LABEL, bytes, minisig) {
            return Err(Wrong::Signature(what));
        }
        let file: File = read(what, bytes, Some(("format", 1)))?;
        if file.root != root.id {
            return Err(Wrong::Root);
        }
        if file.sequence < seen {
            let sequence = file.sequence;
            return Err(Wrong::Older {
                what,
                sequence,
                seen,
            });
        }
        let mut taken_back = BTreeMap::new();
        for own in file.revoked {
            // One that is written otherwise would never be found, and its key would go on.
            let is_id = own.key_id.len() == 16
                && own
                    .key_id
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b));
            if !is_id {
                let why = "a key that was taken back has no id".into();
                return Err(Wrong::Damaged { what, why });
            }
            taken_back.insert(own.key_id, own.reason);
        }
        let mut keys = BTreeMap::new();
        for own in file.keys {
            // A key under another one's id would stay when that one is taken back.
            let key = Key::parse(&own.key).filter(|key| key.id == own.key_id);
            let key = key.ok_or_else(|| Wrong::Damaged {
                what,
                why: format!("{} is not the key it says", own.key_id),
            })?;
            keys.insert(own.key_id, key);
        }
        Ok(Self {
            sequence: file.sequence,
            issued_at: file.issued_at,
            keys,
            taken_back,
        })
    }

    /// The id of the one that signed the label and these bytes.
    pub(super) fn check(
        &self,
        what: What,
        label: &str,
        bytes: &[u8],
        minisig: &str,
    ) -> Result<String, Wrong> {
        let key = signer(minisig).ok_or(Wrong::Signature(what))?;
        if let Some(reason) = self.taken_back.get(&key) {
            let reason = reason.clone();
            return Err(Wrong::TakenBack { what, key, reason });
        }
        match self.keys.get(&key) {
            None => Err(Wrong::UnknownKey { what, key }),
            Some(own) if own.signed(label, bytes, minisig) => Ok(key),
            Some(_) => Err(Wrong::Signature(what)),
        }
    }

    /// The highest of these numbers, each by the key that signed it. One of a key that was taken back says nothing: whoever stole it
    /// could have signed the highest there is, and no real one would ever be new again.
    pub(super) fn highest(&self, numbers: &BTreeMap<String, u64>) -> u64 {
        let good = numbers
            .iter()
            .filter(|(key, _)| !self.taken_back.contains_key(*key));
        good.map(|(_, number)| *number).max().unwrap_or(0)
    }
}

#[test]
fn the_root_is_themelys() {
    assert_eq!(Key::parse(ROOT).expect("a key").id, "CE574864C4FFE2D0");
}
