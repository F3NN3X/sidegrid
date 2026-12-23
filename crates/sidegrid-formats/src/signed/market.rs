//! What stays of all that on this PC: the highest numbers that were seen, and which of the installed packages are off. It holds without
//! a network and after a restart.
use super::{About, Catalog, Keys, Statement};
use crate::names::is_package;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The file, from the data folder down, beside the list of what is installed.
pub const MARKET: &str = "packages/.sidegrid/market.json";
const FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Market {
    format: u32,
    /// The highest number of a list of keys, and of a catalog, that was believed.
    pub keys: u64,
    pub catalog: u64,
    /// The packages that are off, by id.
    pub off: BTreeMap<String, Off>,
}

/// Why a package that is installed isn't used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Off {
    /// The SHA-256 of the file it was installed from. When another one is installed by then, that isn't off.
    pub file: String,
    pub state: State,
    /// Why: for a pulled one what Themely says, for the other one a whole sentence.
    pub why: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Themely took this version back.
    Pulled,
    /// Themely's word for it doesn't hold any more, because the key was taken back.
    Unvouched,
}

impl Default for Market {
    fn default() -> Self {
        Self {
            format: FORMAT,
            keys: 0,
            catalog: 0,
            off: BTreeMap::new(),
        }
    }
}

impl Market {
    /// None when this is no such file.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let own: Self = serde_json::from_slice(bytes).ok()?;
        let fits = own.format == FORMAT && own.off.keys().all(|id| is_package(id));
        fits.then_some(own)
    }

    /// Whether what was installed from this file is off.
    pub fn off(&self, id: &str, file: &str) -> Option<&Off> {
        self.off.get(id).filter(|off| off.file == file)
    }
}

/// Whether a package from Themely has to be off, by the newest catalog and keys. `statement`: its `themely.json`.
pub fn off(about: &About<'_>, statement: &[u8], keys: &Keys, catalog: &Catalog) -> Option<Off> {
    let listed = catalog.package(about.id);
    let pulled = listed.and_then(|own| own.pulled(about.version));
    let (state, why) = match pulled {
        Some(pulled) => (State::Pulled, pulled.reason.clone()),
        None => {
            let wrong = Statement::read(statement, keys, about).err()?;
            (State::Unvouched, wrong.to_string())
        }
    };
    Some(Off {
        file: about.file.into(),
        state,
        why,
    })
}
