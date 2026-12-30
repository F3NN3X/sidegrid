#![forbid(unsafe_code)]
//! The formats of Sidegrid, and the checker that holds a package folder against them.
#[cfg(all(feature = "stand-in", not(debug_assertions)))]
compile_error!(
    "the feature stand-in is for tests only: with it another root key than Themely's can be believed"
);

pub mod access;
mod baked;
pub mod bundle;
mod changes;
pub mod contrast;
mod copied;
mod document;
pub mod drawing;
mod dups;
mod effect;
pub mod explain;
pub mod finding;
pub mod foreign;
pub mod installed;
pub mod known;
mod later;
mod levels;
mod limit;
pub mod names;
pub mod outside;
mod pack;
pub(crate) mod package;
mod path;
pub mod piece;
mod plugin;
mod plugin_run;
pub mod private;
mod reading;
mod scaffold;
pub mod screen;
pub mod signed;
mod source;
mod state;
pub mod theme;
mod theme_files;
pub mod types;
pub mod used;
mod widget;
pub mod worn;

pub use access::{Access, asks_again};
pub use baked::{MOST_FONTS, baked};
pub use copied::{OnPages, copied};
pub use document::{Place, check_document, written_twice};
pub use finding::{Finding, Level, Report, Rule, Sink};
pub use known::Known;
pub use later::{VERSION, cannot_read, later, saved_by_later};
pub use pack::{
    EXTENSION, LARGEST_FILE, Limits, NotUnpacked, Packed, Refused, Unpacked, Unread, check_archive,
    check_file, clear_unpacked, digest, name_problem, pack, packed, unpack, unpack_in,
};
pub use package::{
    Folder, LARGEST_ANY as LARGEST_IN_PACKAGE, Setup, access, belongs, check_package,
    check_package_with, check_with, embedded_sources,
};
pub use path::{at, fill_path, holds, percent_decode};
pub use plugin::braces;
pub use plugin::snmp::{FIELDS as DEVICE_FIELDS, SECRETS as DEVICE_SECRETS, speaks as is_device};
pub use plugin_run::{Example, examples};
pub use reading::{CHECKS, NotLooked, Reading, read_file};
pub use scaffold::{Kind, create, guide_for_own_theme};
pub use sidegrid_scripts::Helper;
pub use state::{check_state, hide_secrets, keep_secrets};
pub use theme_files::{LARGEST_SCRIPT, can_be_drawn, pixels};
