#![forbid(unsafe_code)]
//! The formats of Sidegrid, and the checker that holds a package folder against them.
pub mod access;
pub mod bundle;
pub mod explain;
pub mod finding;
mod levels;
pub mod names;
pub(crate) mod package;
mod path;
mod plugin;
mod plugin_run;
mod source;
pub mod theme;
pub mod types;
pub mod used;
mod widget;

pub use access::{Access, asks_again};
pub use finding::{Finding, Level, Report, Rule};
pub use package::{Folder, Setup, access, check_package, check_package_with};
pub use path::fill_path;
pub use sidegrid_scripts::Helper;
