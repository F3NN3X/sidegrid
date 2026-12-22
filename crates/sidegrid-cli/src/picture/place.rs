//! The folder the pictures of one command go into. Two at once in the same one would each take away what the other has drawn.
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

/// So many folders beside each other are tried.
const MOST: usize = 20;
/// What says that somebody draws into a folder. Windows takes it away with the command, however that ends.
const HELD: &str = ".drawing";

pub struct Place {
    pub folder: PathBuf,
    _held: File,
}

impl Place {
    /// This folder, or while another command draws into it the next one: pictures-2, pictures-3 and so on.
    pub fn take(out: &Path) -> Result<Self, String> {
        for n in 1..=MOST {
            let folder = match out.file_name() {
                Some(name) if n > 1 => {
                    out.with_file_name(format!("{}-{n}", name.to_string_lossy()))
                }
                _ => out.to_path_buf(),
            };
            let why = |e: io::Error| format!("cannot make {}: {e}", folder.display());
            fs::create_dir_all(&folder).map_err(why)?;
            match hold(&folder.join(HELD)) {
                Ok(held) => {
                    return Ok(Self {
                        folder,
                        _held: held,
                    });
                }
                Err(e) if is_held(&e) => {}
                Err(e) => return Err(why(e)),
            }
        }
        Err(format!(
            "other commands draw into {} and those beside it: give another folder with --out",
            out.display()
        ))
    }
}

/// Somebody has it open, or it is just being taken away.
fn is_held(why: &io::Error) -> bool {
    const SHARING_VIOLATION: i32 = 32;
    why.raw_os_error() == Some(SHARING_VIOLATION) || why.kind() == io::ErrorKind::PermissionDenied
}

#[cfg(windows)]
fn hold(file: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE_ON_CLOSE: u32 = 0x0400_0000;
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .share_mode(0)
        .custom_flags(DELETE_ON_CLOSE)
        .open(file)
}

#[cfg(not(windows))]
fn hold(file: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(file)
}
