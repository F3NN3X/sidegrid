//! That everything here was the preview's: the real one copied it at its first start (`copy.rs`), once. The preview's folder stays as it is.
pub mod copy;
#[cfg(test)]
mod tests;

use crate::store::disk;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

/// It is there from the moment everything else is.
const FILE: &str = "state/came.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Came {
    /// The preview's data folder.
    pub from: PathBuf,
    /// Windows starts this one now and not the preview, and so does the terminal.
    #[serde(default)]
    pub settled: bool,
    /// The user was told what is still to do.
    #[serde(default)]
    pub seen: bool,
}

impl Came {
    /// None: nothing here was the preview's, or nobody can say so.
    pub fn read(root: &Path) -> Option<Self> {
        let json = disk::read(root, &root.join(FILE)).ok()??;
        serde_json::from_slice(&json).ok()
    }

    pub fn write(&self, root: &Path) -> io::Result<()> {
        let json = serde_json::to_vec(self).map_err(io::Error::other)?;
        disk::write(root, &root.join(FILE), &json)
    }
}
