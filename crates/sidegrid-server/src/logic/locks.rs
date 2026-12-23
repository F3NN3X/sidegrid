//! The pages that somebody locked. They hold until somebody unlocks them, so also over a restart: per display and screen, in a file of
//! their own.
use crate::store::Store;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const FILE: &str = "locks.json";

/// The page that is locked, by the name of its screen.
pub type Pages = BTreeMap<String, String>;
/// The same by the id of the display.
pub type Locks = BTreeMap<String, Pages>;

/// Those of before this start. A file that can't be read has none.
pub fn read(store: &Store) -> Locks {
    let found = store.own_file(FILE).ok().flatten().unwrap_or_default();
    let mut found: Value = serde_json::from_slice(&found).unwrap_or_default();
    serde_json::from_value(found["displays"].take()).unwrap_or_default()
}

pub fn write(store: &Store, locks: &Locks) -> bool {
    let file = json!({ "format": 1, "displays": locks });
    store
        .write_own_file(FILE, file.to_string().as_bytes())
        .is_ok()
}
