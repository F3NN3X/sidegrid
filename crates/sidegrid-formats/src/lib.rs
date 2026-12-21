#![forbid(unsafe_code)]
//! The formats of Sidegrid, and the checker that holds a package folder against them.
pub mod access;
pub mod bundle;
mod changes;
pub mod contrast;
mod document;
pub mod drawing;
mod dups;
mod effect;
pub mod explain;
pub mod finding;
pub mod known;
mod levels;
pub mod names;
mod pack;
pub(crate) mod package;
mod path;
mod plugin;
mod plugin_run;
mod scaffold;
pub mod screen;
mod source;
mod state;
pub mod theme;
mod theme_files;
pub mod types;
pub mod used;
mod widget;

pub use access::{Access, asks_again};
pub use document::{Place, check_document};
pub use finding::{Finding, Level, Report, Rule};
pub use known::Known;
pub use pack::{
    EXTENSION, Limits, Packed, Refused, Unpacked, check_archive, check_file, check_unpacked,
    check_unpacked_in, name_problem, pack, unpack,
};
pub use package::{
    Folder, Setup, access, belongs, check_package, check_package_with, check_with, embedded_sources,
};
pub use path::fill_path;
pub use scaffold::{Kind, create};
pub use sidegrid_scripts::Helper;
pub use state::{check_state, hide_secrets, keep_secrets};
