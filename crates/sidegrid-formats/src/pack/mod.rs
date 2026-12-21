//! A package as one file: `<id>-<version>.sidegrid`, a zip with one folder in it named by the id.
//!
//! Packing gives the same bytes for the same files on every PC. Reading never trusts the archive: its names, its sizes and what
//! its entries say they are are all checked here, and what it holds is counted as it is unpacked.
mod entry;
mod read;
mod write;

pub use read::{Unpacked, check_file, check_unpacked, check_unpacked_in};
pub use write::{Packed, Refused, pack};

/// A package file larger than this is not opened.
pub(crate) const LARGEST_FILE: u64 = 70 * 1024 * 1024;
/// More files than this are not a package.
pub(crate) const MOST_FILES: usize = 2000;
/// A package unpacks to no more than this many bytes.
pub(crate) const MOST_BYTES: u64 = 64 * 1024 * 1024;
/// A package unpacks to no more than this many times the size of its file.
pub(crate) const MOST_RATIO: u64 = 100;
/// The extension of a packed package.
pub const EXTENSION: &str = "sidegrid";
