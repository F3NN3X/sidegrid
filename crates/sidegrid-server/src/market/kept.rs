//! What was heard from Themely last, as it came, in `cache/`. It is believed again each time it is read: its signatures are held against the
//! keys, and its numbers against the highest that were ever seen here, which are in `market.json`.
use super::ask::Signed;
use super::shelf::{self, Shelf};
use crate::clock;
use crate::log;
use crate::store::disk;
use serde::{Deserialize, Serialize};
use sidegrid_formats::signed::{Catalog, Keys, MARKET, Market, Wrong};
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

const FILE: &str = "cache/market/themely.json";
const BOUGHT: &str = "cache/market/bought.json";

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Kept {
    pub keys: Signed,
    pub catalog: Signed,
    pub shelf: String,
    /// What the shelf is known by at Themely. A file from before has none.
    #[serde(default)]
    pub shelf_etag: Option<String>,
    /// When all of it was heard, in milliseconds since 1970.
    pub asked: u64,
}

/// What of that is believed.
pub struct Seen {
    pub keys: Keys,
    pub catalog: Catalog,
    pub shelf: Shelf,
    pub asked: u64,
}

impl Seen {
    /// Whether it was heard no longer ago than this.
    pub fn is_within(&self, age: Duration) -> bool {
        let since = clock::millis().checked_sub(self.asked);
        since.is_some_and(|since| u128::from(since) < age.as_millis())
    }
}

impl Kept {
    pub fn read(root: &Path) -> Self {
        let mut own: Self = disk::cached(root, FILE);
        // One of a damaged file that no header may have would stop every ask before it is sent, and nothing new would ever be heard.
        let is_bad = |tag: &mut String| !tag.bytes().all(|b| (b' '..=b'~').contains(&b));
        let tags = [
            &mut own.keys.etag,
            &mut own.catalog.etag,
            &mut own.shelf_etag,
        ];
        for tag in tags {
            tag.take_if(is_bad);
        }
        own
    }

    /// Without room for it, it is asked for again after the next start.
    pub fn write(&self, root: &Path) {
        let bytes = serde_json::to_vec(self).unwrap_or_default();
        if let Err(why) = disk::write(root, &root.join(FILE), &bytes) {
            log::say(&format!("Themely's catalog can't be kept: {why}"));
        }
    }

    pub fn believed(&self, numbers: &Market) -> Result<Seen, Wrong> {
        let own = &self.keys;
        let keys = Keys::read(own.body.as_bytes(), &own.minisig, numbers.keys)?;
        let own = &self.catalog;
        let catalog = Catalog::read(own.body.as_bytes(), &own.minisig, &keys, &numbers.catalog)?;
        Ok(Seen {
            keys,
            catalog,
            shelf: shelf::read(self.shelf.as_bytes()).unwrap_or_default(),
            asked: self.asked,
        })
    }
}

/// What the account bought that is signed in to, as Themely said it last.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Bought {
    pub packages: BTreeSet<String>,
    /// Those that were bought once, and are not any more.
    pub back: BTreeSet<String>,
    /// When that was, in milliseconds since 1970. None: never.
    pub asked: Option<u64>,
    /// None: Themely didn't say it yet, or this sign-in may not see it.
    pub library: Option<Library>,
    /// Themely said that this sign-in may not see it. A new one may.
    #[serde(default)]
    pub no_library: bool,
}

/// What the account marked as a favourite on Themely, and what it downloaded, by their ids with the newest first.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Library {
    pub favorites: Vec<String>,
    pub downloads: Vec<String>,
}

impl Bought {
    pub fn read(root: &Path) -> Self {
        disk::cached(root, BOUGHT)
    }

    pub fn forget(root: &Path) {
        let file = root.join(BOUGHT);
        if disk::is_missing(&file) {
            return;
        }
        if let Err(why) = disk::remove(root, &file) {
            log::say(&format!("what was bought on Themely stays there: {why}"));
        }
    }

    /// These are bought now.
    pub fn now_has(&mut self, all: BTreeSet<String>) {
        self.back.append(&mut self.packages);
        self.back.retain(|id| !all.contains(id));
        self.packages = all;
        self.asked = Some(clock::millis());
    }
}

/// Without room for it, it is asked for again when somebody wants to know.
pub fn keep_bought(root: &Path, bought: &Bought) {
    let bytes = serde_json::to_vec(bought).unwrap_or_default();
    if let Err(why) = disk::write(root, &root.join(BOUGHT), &bytes) {
        log::say(&format!("what was bought on Themely can't be kept: {why}"));
    }
}

/// The highest numbers that were seen here, and what is off. A damaged file says nothing.
pub fn numbers(root: &Path) -> Market {
    let bytes = disk::read(root, &root.join(MARKET)).ok().flatten();
    let own = bytes.and_then(|bytes| Market::parse(&bytes));
    own.unwrap_or_default()
}
