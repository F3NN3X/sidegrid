#![forbid(unsafe_code)]
//! The formats of Sidegrid, and the checker that holds a package folder against them.
pub mod bundle;
pub mod explain;
pub mod finding;
pub mod names;
mod package;
mod source;
mod theme;
pub mod types;
mod widget;

pub use finding::{Finding, Level, Report, Rule};
pub use package::check_package;
