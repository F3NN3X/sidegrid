//! What was heard from Themely last, as it came, in `cache/`. It is believed again each time it is read: its signatures are held against the
//! keys, and its numbers against the highest that were ever seen here, which are in `market.json`.
use super::ask::Signed;
use super::shelf::{self, Shelf};
use crate::clock;
use crate::log;
use crate::store::{Refused, Store, disk};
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
        let bytes = disk::read(root, &root.join(FILE)).ok().flatten();
        let kept = bytes.and_then(|bytes| serde_json::from_slice(&bytes).ok());
        kept.unwrap_or_default()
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
}

impl Bought {
    pub fn read(root: &Path) -> Self {
        let bytes = disk::read(root, &root.join(BOUGHT)).ok().flatten();
        let kept = bytes.and_then(|bytes| serde_json::from_slice(&bytes).ok());
        kept.unwrap_or_default()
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

/// Writes down what is higher than what was seen before, and leaves the rest of the file.
pub fn note(store: &Store, seen: &Market) {
    let done = store.alone(|root| {
        let file = root.join(MARKET);
        let bytes = disk::read(root, &file).map_err(|e| disk::refused(&e))?;
        let old = bytes.and_then(|bytes| Market::parse(&bytes));
        let mut new = old.clone().unwrap_or_default();
        new.keys = new.keys.max(seen.keys);
        for (key, number) in &seen.catalog {
            let highest = new.catalog.entry(key.clone()).or_default();
            *highest = (*highest).max(*number);
        }
        if old.as_ref() == Some(&new) {
            return Ok(());
        }
        let json = serde_json::to_vec(&new).map_err(|e| Refused::Failed(e.to_string()))?;
        disk::write(root, &file, &json).map_err(|e| disk::refused(&e))
    });
    if let Err(why) = done {
        log::say(&format!(
            "the numbers of Themely's catalog can't be kept: {why:?}"
        ));
    }
}
