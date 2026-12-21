//! The key both have. The server makes it when the source is switched on, sealed for this user of Windows: it is of no use to somebody
//! else who can read the data folder, and nobody else can put one of their own in its place.
use crate::signed::{KEY, Key};
use std::io;
use std::path::{Path, PathBuf};

const IS_FOR: &[u8] = b"sidegrid agents";
/// In the folder of the app's own files.
pub const NAME: &str = "agents.key";

pub fn file(data: &Path) -> PathBuf {
    data.join("state").join(NAME)
}

/// A new one, and as it is written.
pub fn make() -> io::Result<(Key, Vec<u8>)> {
    let mut bytes = [0u8; KEY];
    getrandom::fill(&mut bytes).map_err(io::Error::other)?;
    let sealed = windows::seal(&bytes, IS_FOR)?;
    Ok((Key(bytes), sealed))
}

pub fn open(sealed: &[u8]) -> Option<Key> {
    let bytes = windows::open(sealed, IS_FOR).ok()?;
    Some(Key(bytes.try_into().ok()?))
}

#[cfg(windows)]
use crate::win as windows;

#[cfg(not(windows))]
mod windows {
    use std::io;

    pub fn seal(_: &[u8], _: &[u8]) -> io::Result<Vec<u8>> {
        Err(io::ErrorKind::Unsupported.into())
    }

    pub fn open(_: &[u8], _: &[u8]) -> io::Result<Vec<u8>> {
        Err(io::ErrorKind::Unsupported.into())
    }
}
