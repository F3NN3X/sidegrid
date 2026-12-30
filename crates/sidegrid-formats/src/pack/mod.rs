//! A package as one file: `<id>-<version>.sidegrid`, a zip with one folder in it named by the id.
//!
//! Packing gives the same bytes for the same files on every PC. Reading never trusts the archive: its names, its sizes and what
//! its entries say they are are all checked here, and what it holds is counted as it is unpacked.
mod digest;
mod entry;
mod read;
mod write;

pub use digest::{Unread, digest};
pub(crate) use digest::{digest_with, hex};
pub use entry::problem as name_problem;
pub(crate) use read::unpack_file;
pub use read::{
    NotUnpacked, Unpacked, check_archive, check_file, clear_unpacked, unpack, unpack_in,
};
pub use write::{Packed, Refused, pack, packed};

use crate::package::{DEEPEST, MOST_FOLDERS, belongs, belongs_folder};

/// A package file larger than this is not opened.
pub const LARGEST_FILE: u64 = 70 * 1024 * 1024;
/// More files than this are not a package.
pub(crate) const MOST_FILES: usize = 2000;
/// A package unpacks to no more than this many bytes.
pub(crate) const MOST_BYTES: u64 = 64 * 1024 * 1024;
/// A package unpacks to no more than this many times the size of its file.
pub(crate) const MOST_RATIO: u64 = 100;

/// What an archive may hold, and how much of it. Every other rule is the same for all of them.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// What the archive is, for what is said about it.
    pub what: &'static str,
    /// The size of the file itself. One that needs zip64 is never read.
    pub file: u64,
    pub files: usize,
    pub folders: usize,
    /// How many folders lie in each other, below the top one.
    pub deepest: usize,
    /// Unpacked.
    pub bytes: u64,
    /// Unpacked, as so many times the size of the file.
    pub ratio: u64,
    /// The name of the one folder in it, when only one will do.
    pub top: Option<&'static str>,
    /// Whether a file may be in it, by the names from the top folder down.
    pub belongs: fn(&[&str]) -> bool,
    /// The same for a folder.
    pub belongs_folder: fn(&[&str]) -> bool,
}

/// What holds for a package.
const PACKAGE: Limits = Limits {
    what: "package",
    file: LARGEST_FILE,
    files: MOST_FILES,
    folders: MOST_FOLDERS,
    deepest: DEEPEST,
    bytes: MOST_BYTES,
    ratio: MOST_RATIO,
    top: None,
    belongs,
    belongs_folder,
};

/// The extension of a packed package.
pub const EXTENSION: &str = "sidegrid";
