// Moving a folder an older version left to where this one keeps it, once (the rename to Sidegrid): copied to a
// `.moving` folder beside the new one, checked file for file, marked, then renamed into place. The old folder stays until
// the next start, so a move cut short, or going back to the older version, still finds it; that start removes it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// In a moved folder until the old one is removed: the old folder's path.
pub const MARK: &str = ".moved-from";

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing to do: no old folder, or the new one was there before it.
    Nothing,
    /// Copied over on this start; the old folder stays until the next.
    Moved { files: u64, bytes: u64 },
    /// Moved on an earlier start: the old folder is gone now.
    Settled,
    /// Moved on an earlier start, but the old folder couldn't be removed yet (the next start tries again).
    Kept(String),
}

/// Moves `old` to `new` unless `new` is there (see the top of the file). `skip` names what stays behind, as paths relative
/// to `old` with `/` (a browser's caches). An error leaves `new` absent, so the next start tries again.
pub fn move_once(old: &Path, new: &Path, skip: &[&str]) -> io::Result<Outcome> {
    let mark = new.join(MARK);
    if mark.is_file() {
        if let Err(e) = remove_if_present(old) {
            return Ok(Outcome::Kept(format!("{}: {e}", old.display())));
        }
        fs::remove_file(&mark)?;
        return Ok(Outcome::Settled);
    }
    if new.exists() || !old.is_dir() {
        return Ok(Outcome::Nothing);
    }
    let partial = moving(new);
    let copied = remove_if_present(&partial) // a move cut short
        .and_then(|()| copy_tree(old, &partial, Path::new(""), skip))
        .and_then(|copied| {
            let found = tally(&partial)?;
            if found == copied {
                Ok(copied)
            } else {
                Err(io::Error::other(format!("the copy holds {} files and {} bytes of {} and {}", found.0, found.1, copied.0, copied.1)))
            }
        })
        .and_then(|copied| fs::write(partial.join(MARK), old.display().to_string()).map(|()| copied));
    match copied {
        Ok((files, bytes)) => {
            fs::rename(&partial, new)?;
            Ok(Outcome::Moved { files, bytes })
        }
        Err(e) => {
            let _ = fs::remove_dir_all(&partial);
            Err(io::Error::new(e.kind(), format!("copying {} to {}: {e}", old.display(), new.display())))
        }
    }
}

fn moving(new: &Path) -> PathBuf {
    let mut name = new.file_name().unwrap_or_default().to_os_string();
    name.push(".moving");
    new.with_file_name(name)
}

fn remove_if_present(dir: &Path) -> io::Result<()> {
    match fs::remove_dir_all(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

fn skipped(rel: &Path, skip: &[&str]) -> bool {
    skip.iter().any(|s| rel == Path::new(s))
}

/// Copies the files and folders of `from` into `to` (links are left out), but for `skip`; returns the files and bytes copied.
fn copy_tree(from: &Path, to: &Path, rel: &Path, skip: &[&str]) -> io::Result<(u64, u64)> {
    fs::create_dir_all(to)?;
    let mut total = (0, 0);
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let rel = rel.join(entry.file_name());
        if skipped(&rel, skip) {
            continue;
        }
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            let (files, bytes) = copy_tree(&entry.path(), &target, &rel, skip)?;
            total = (total.0 + files, total.1 + bytes);
        } else if kind.is_file() {
            let bytes = copy_file(&entry.path(), &target)?;
            total = (total.0 + 1, total.1 + bytes);
        }
    }
    Ok(total)
}

/// Copies a file. One only this user may reach (a secret: the agent hook key, the Themely sign-in) stays that way: a plain
/// copy takes the new folder's permissions on Windows, and the server refuses a secret others may read.
fn copy_file(from: &Path, to: &Path) -> io::Result<u64> {
    if crate::key_file::owner_only(from) {
        let secret = fs::read(from)?;
        crate::key_file::write_secret(to, &secret)?;
        Ok(secret.len() as u64)
    } else {
        fs::copy(from, to)
    }
}

/// The files under `dir` and their bytes.
fn tally(dir: &Path) -> io::Result<(u64, u64)> {
    let mut total = (0, 0);
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            let (files, bytes) = tally(&entry.path())?;
            total = (total.0 + files, total.1 + bytes);
        } else if kind.is_file() {
            total = (total.0 + 1, total.1 + entry.metadata()?.len());
        }
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(root: &Path) {
        fs::create_dir_all(root.join("a/b")).unwrap();
        fs::create_dir_all(root.join("Cache/x")).unwrap();
        fs::write(root.join("settings.json"), "{}").unwrap();
        fs::write(root.join("a/b/c.bin"), [1u8; 300]).unwrap();
        fs::write(root.join("Cache/x/big"), [0u8; 1000]).unwrap();
    }

    #[test]
    fn copies_checks_and_marks_then_removes_the_old_folder_on_the_next_start() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("old"), dir.path().join("deep/new"));
        tree(&old);
        assert_eq!(move_once(&old, &new, &["Cache"]).unwrap(), Outcome::Moved { files: 2, bytes: 302 });
        assert_eq!(fs::read(new.join("a/b/c.bin")).unwrap(), vec![1u8; 300]);
        assert!(!new.join("Cache").exists(), "what is skipped stays behind");
        assert!(old.join("settings.json").is_file(), "the old folder stays for this start");
        assert_eq!(fs::read_to_string(new.join(MARK)).unwrap(), old.display().to_string());
        assert!(!moving(&new).exists());

        assert_eq!(move_once(&old, &new, &["Cache"]).unwrap(), Outcome::Settled);
        assert!(!old.exists() && !new.join(MARK).exists());
        assert!(new.join("settings.json").is_file());
        assert_eq!(move_once(&old, &new, &["Cache"]).unwrap(), Outcome::Nothing);
    }

    #[test]
    fn a_secret_stays_owner_only() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("old"), dir.path().join("new"));
        tree(&old);
        crate::key_file::write_secret(&old.join("themely-signin.json"), b"{\"token\":\"t\"}").unwrap();
        assert!(crate::key_file::owner_only(&old.join("themely-signin.json")) && !crate::key_file::owner_only(&old.join("settings.json")));
        move_once(&old, &new, &[]).unwrap();
        assert!(crate::key_file::owner_only(&new.join("themely-signin.json")), "the copy is owner-only too");
        assert_eq!(fs::read(new.join("themely-signin.json")).unwrap(), b"{\"token\":\"t\"}");
    }

    #[test]
    fn leaves_a_folder_that_was_there_before_and_moves_nothing_without_an_old_one() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("old"), dir.path().join("new"));
        assert_eq!(move_once(&old, &new, &[]).unwrap(), Outcome::Nothing);
        assert!(!new.exists());
        tree(&old);
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join("settings.json"), "mine").unwrap();
        assert_eq!(move_once(&old, &new, &[]).unwrap(), Outcome::Nothing);
        assert_eq!(fs::read_to_string(new.join("settings.json")).unwrap(), "mine");
        assert!(old.join("settings.json").is_file());
    }

    #[test]
    fn starts_over_after_a_move_cut_short() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("old"), dir.path().join("new"));
        tree(&old);
        fs::create_dir_all(moving(&new)).unwrap();
        fs::write(moving(&new).join("half"), "x").unwrap();
        assert_eq!(move_once(&old, &new, &[]).unwrap(), Outcome::Moved { files: 3, bytes: 1302 });
        assert!(!new.join("half").exists());
    }

    #[test]
    fn a_failed_copy_leaves_no_new_folder_so_the_next_start_tries_again() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old");
        tree(&old);
        // The new folder's parent is a file: nothing can be made there.
        fs::write(dir.path().join("file"), "").unwrap();
        let new = dir.path().join("file/new");
        let err = move_once(&old, &new, &[]).unwrap_err();
        assert!(err.to_string().contains("copying"), "{err}");
        assert!(!new.exists() && old.join("settings.json").is_file());
    }

    #[cfg(windows)]
    #[test]
    fn keeps_the_mark_while_the_old_folder_is_in_use() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("old"), dir.path().join("new"));
        tree(&old);
        move_once(&old, &new, &[]).unwrap();
        // Held open without delete sharing, as a running older version holds its files.
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(old.join("settings.json")).unwrap();
        assert!(matches!(move_once(&old, &new, &[]).unwrap(), Outcome::Kept(_)));
        assert!(new.join(MARK).is_file());
        drop(held);
        assert_eq!(move_once(&old, &new, &[]).unwrap(), Outcome::Settled);
    }
}
