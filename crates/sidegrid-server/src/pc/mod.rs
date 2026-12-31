//! What only Windows can say or do: a file for one user, who has a port, a process, the end of the session.
#![allow(unsafe_code)]
// The one place this crate calls Windows itself, but for `programs/start.rs`, and for the seal of the secrets, which is in `sidegrid-agent`.
// Every handle and block of memory is made and let go in the same file, and every result is checked.
pub mod background;
pub mod file;
pub mod local_time;
pub mod locale;
pub mod monitors;
pub mod networks;
pub mod port;
pub mod private_file;
pub mod process;
pub mod rust_panel;
pub mod session;
pub mod shown_pipe;

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

/// Text as Windows takes it, with a zero at the end.
pub(crate) fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}
