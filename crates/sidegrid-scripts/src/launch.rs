//! Starting the helper process, shut in.
//!
//! On Windows it starts in its job, with its two pipes and nothing else: the handles it may inherit are listed outright. It runs
//! in an AppContainer that is its package's own, with no capabilities, less privileged than the usual kind, and refused what
//! `windows` lists. The program does not have to be readable by it, so it works where the app is installed for one user. There is
//! no second way: where this cannot be had, nothing starts, and the error says why.
//!
//! Elsewhere there is only a plain child process with no shut-in at all, and the deadline.

#[cfg(not(windows))]
use crate::job::Job;
#[cfg(not(windows))]
use std::ffi::OsString;
use std::hash::{BuildHasher, RandomState};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::{Duration, SystemTime};

#[cfg(windows)]
mod container;
#[cfg(all(windows, feature = "probe"))]
pub mod probe;
#[cfg(windows)]
mod rights;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use container::{remove_all_containers, remove_container};
#[cfg(windows)]
pub use windows::{Process, start};

pub struct Launched {
    pub stdin: Box<dyn Write + Send>,
    pub stdout: Box<dyn Read + Send>,
    pub process: Process,
}

/// What a helper's working folder is called, with a number of 16 letters after it that no other has.
const FOLDER: &str = "sidegrid-script-";
/// A folder this old was left by a host that was cut off: no helper lives as long.
const OLD: Duration = Duration::from_secs(24 * 60 * 60);

/// The helper's working folder: empty, closed to the helper itself, and gone when this is dropped after the process has ended.
pub struct Folder(PathBuf);

impl Folder {
    pub fn make() -> io::Result<Self> {
        static CLEARED: Once = Once::new();
        let parent = std::env::temp_dir();
        CLEARED.call_once(|| clear_old(&parent, SystemTime::now()));
        let number = RandomState::new().hash_one(std::process::id());
        let path = parent.join(format!("{FOLDER}{number:016x}"));
        #[cfg(windows)]
        rights::make_folder(&path)?;
        #[cfg(not(windows))]
        std::fs::create_dir(&path)?;
        Ok(Self(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir(&self.0);
    }
}

/// Removes the working folders that were left behind. Only what is called as ours are, is a folder and not a link to one, is
/// empty (as ours always are), and is older than a day.
fn clear_old(parent: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let ours = entry.file_name().to_str().is_some_and(|name| {
            name.strip_prefix(FOLDER)
                .is_some_and(|n| n.len() == 16 && n.bytes().all(|b| b.is_ascii_hexdigit()))
        });
        // Neither of these looks through a link: a link is no folder here, and removing takes away nothing that is not empty.
        let old = ours
            && entry.file_type().is_ok_and(|kind| kind.is_dir())
            && entry
                .metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|then| now.duration_since(then).is_ok_and(|age| age > OLD));
        if old {
            let _ = std::fs::remove_dir(entry.path());
        }
    }
}

#[cfg(not(windows))]
pub struct Process(std::sync::Mutex<std::process::Child>);

#[cfg(not(windows))]
impl Process {
    pub fn kill(&self) {
        let mut child = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[cfg(not(windows))]
pub fn start(
    _name: &str,
    program: &Path,
    args: &[OsString],
    folder: &Path,
    _job: &Job,
) -> io::Result<Launched> {
    use std::process::{Command, Stdio};
    let mut child = Command::new(program)
        .args(args)
        .env_clear()
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        let _ = child.kill();
        return Err(io::Error::other("it has no pipes"));
    };
    Ok(Launched {
        stdin: Box::new(stdin),
        stdout: Box::new(stdout),
        process: Process(std::sync::Mutex::new(child)),
    })
}

/// There is no AppContainer here to remove.
#[cfg(not(windows))]
pub fn remove_container(_name: &str) -> io::Result<()> {
    Ok(())
}

/// There is no AppContainer here to remove.
#[cfg(not(windows))]
pub fn remove_all_containers() -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only an empty folder that is called as ours are and is a day old goes. A link of that name stays, and what it leads to.
    #[test]
    fn only_our_own_old_folders_are_cleared() {
        let parent =
            std::env::temp_dir().join(format!("sidegrid scripts old {}", std::process::id()));
        let ours = |n: u32| parent.join(format!("{FOLDER}{n:016x}"));
        let elsewhere = parent.join("elsewhere");
        for folder in [
            &ours(1),
            &ours(2),
            &elsewhere,
            &parent.join("sidegrid-script-mine"),
        ] {
            std::fs::create_dir_all(folder).expect("a folder");
        }
        std::fs::write(ours(2).join("kept.txt"), "kept").expect("a file");
        #[cfg(windows)]
        {
            let made = std::process::Command::new("cmd")
                .args(["/c", "mklink", "/j"])
                .args([ours(3), elsewhere.clone()])
                .output()
                .expect("mklink runs");
            assert!(made.status.success(), "{made:?}");
        }
        #[cfg(not(windows))]
        std::os::unix::fs::symlink(&elsewhere, ours(3)).expect("a link");

        let now = SystemTime::now();
        clear_old(&parent, now + Duration::from_secs(23 * 60 * 60));
        let early = ours(1).exists();
        clear_old(&parent, now + Duration::from_secs(25 * 60 * 60));
        let left: Vec<bool> = [
            ours(1),
            ours(2),
            ours(3),
            elsewhere,
            parent.join("sidegrid-script-mine"),
        ]
        .iter()
        .map(|p| p.exists())
        .collect();
        let _ = std::fs::remove_dir(ours(3)).or_else(|_| std::fs::remove_file(ours(3)));
        let _ = std::fs::remove_dir_all(&parent);
        assert!(early);
        assert_eq!(left, [false, true, true, true, true]);
    }
}
