//! The arrangements that the user remembered, in `state/`: they are of the monitors of this PC, so no backup has them.
use super::One;
use crate::store::{Refused, Store};
use serde::{Deserialize, Serialize};
use serde_json::json;

const FILE: &str = "monitors.json";
/// Nobody has more.
pub const MOST: usize = 50;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub id: String,
    pub title: String,
    pub monitors: Vec<One>,
}

#[derive(Deserialize)]
struct File {
    kept: Vec<Kept>,
}

/// All of them. An error when they can't be read: then nothing is written over them.
pub fn all(store: &Store) -> Result<Vec<Kept>, Refused> {
    let Some(found) = store.own_file(FILE)? else {
        return Ok(Vec::new());
    };
    let file: File = serde_json::from_slice(&found)
        .map_err(|_| Refused::Failed("The arrangements of the monitors can't be read.".into()))?;
    Ok(file.kept)
}

pub fn write(store: &Store, all: &[Kept]) -> Result<(), Refused> {
    let file = json!({ "format": 1, "kept": all });
    store.write_own_file(FILE, file.to_string().as_bytes())
}
