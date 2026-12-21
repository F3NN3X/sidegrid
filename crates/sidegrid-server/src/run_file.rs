//! `state/run.json`: where the running server is and the token that lets the app and the studio in. Only this user can read it.
use crate::pc::private_file;
use crate::store::disk;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Serialize, Deserialize)]
pub struct Run {
    pub port: u16,
    pub pid: u32,
    pub token: String,
}

/// 32 random bytes in hex, new at every start.
pub fn token() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| format!("Windows gives no random numbers: {e}"))?;
    Ok(disk::hex(&bytes))
}

fn file(root: &Path) -> PathBuf {
    root.join("state").join("run.json")
}

pub fn write(root: &Path, run: &Run) -> io::Result<()> {
    let file = file(root);
    let new = file.with_file_name(format!(".run.json.{}-0{}", run.pid, disk::NEW));
    if disk::has_link(root, &file) {
        return Err(io::Error::other("a link leads there"));
    }
    // The store makes no folder while a restore is halfway.
    std::fs::create_dir_all(file.with_file_name(""))?;
    let _ = std::fs::remove_file(&new);
    private_file::create(&new, serde_json::to_string(run)?.as_bytes())?;
    disk::patiently(|| std::fs::rename(&new, &file)).inspect_err(|_| {
        let _ = std::fs::remove_file(&new);
    })
}

/// What the last server wrote. It may be gone since.
pub fn read(root: &Path) -> Option<Run> {
    serde_json::from_slice(&disk::read(root, &file(root)).ok()??).ok()
}

/// At a stop that was asked for. After a crash the file stays, and says a server that is gone.
pub fn remove(root: &Path) {
    let _ = disk::remove(root, &file(root));
}
