//! Whether this copy was put here by the installer. One that somebody built, or that lies somewhere else, isn't updated.
use crate::registry;
use std::path::{Path, PathBuf};

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

/// The folder of this copy, when it is the one that Windows has in its list. `name` is the program's.
pub fn folder(name: &str) -> Option<PathBuf> {
    if cfg!(debug_assertions) {
        return None;
    }
    let own = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let line = registry::read(&format!(r"{KEY}\{name}"), "UninstallString");
    let line = String::from_utf16(&line.ok()??.units).ok()?;
    let listed = Path::new(line.trim_matches('"')).parent()?.canonicalize();
    (listed.ok()? == own.canonicalize().ok()?).then_some(own)
}
