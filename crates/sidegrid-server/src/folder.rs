//! The data folder: where it is, and that one server at a time has it.
use std::fs::{self, File, TryLockError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The preview app's own folder, so it never meets the installed 1.x. The uninstaller takes it away by this name too, when the user wants
/// that: it is the `identifier` in tauri.conf.json.
const APP: &str = if cfg!(feature = "trial") {
    "dev.themely.sidegrid.trial"
} else {
    "dev.themely.sidegrid.preview"
};
const VERSION: &str = "v2";

/// `SIDEGRID_DATA_DIR`, or the app's own. A debug build only takes the first: a test never runs on someone's screens.
pub fn find() -> Result<PathBuf, String> {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    if let Some(dir) = set("SIDEGRID_DATA_DIR") {
        return std::path::absolute(dir)
            .map_err(|e| format!("SIDEGRID_DATA_DIR is no folder: {e}"));
    }
    if cfg!(debug_assertions) {
        return Err(
            "a debug build needs a folder of its own: set SIDEGRID_DATA_DIR to an empty one".into(),
        );
    }
    set("LOCALAPPDATA")
        .map(|local| Path::new(&local).join(APP).join(VERSION))
        .ok_or_else(|| "Windows doesn't say where the app data is (LOCALAPPDATA)".into())
}

pub enum Taken {
    /// Another server has the folder.
    Running,
    Cannot(String),
}

/// The folder is this server's as long as this is held. Windows lets go of it when the process ends, however it ends. None in a
/// folder that can't be written to, or on a full disk: nobody changes anything there.
pub struct Held(#[allow(dead_code)] Option<File>);

pub fn hold(root: &Path) -> Result<Held, Taken> {
    let cannot =
        |e: std::io::Error| Taken::Cannot(format!("cannot use the folder {}: {e}", root.display()));
    fs::create_dir_all(root).map_err(cannot)?;
    // Beside `mine` and `state`, not in them: a restore puts others in their place.
    let path = root.join("server.lock");
    let create = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path);
    let full = matches!(&create, Err(e) if e.kind() == ErrorKind::StorageFull);
    let file = match create.or_else(|_| File::open(&path)) {
        Ok(file) => file,
        Err(e) if full || e.kind() == ErrorKind::PermissionDenied => return Ok(Held(None)),
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Held(None)),
        Err(e) => return Err(cannot(e)),
    };
    match file.try_lock() {
        Ok(()) => Ok(Held(Some(file))),
        Err(TryLockError::WouldBlock) => Err(Taken::Running),
        Err(TryLockError::Error(e)) => Err(cannot(e)),
    }
}
