//! The settings of an agent, which are another program's file. It is read whole, and written so that a stop at any moment leaves the old
//! one or the new one, that nothing is written over what somebody changed meanwhile, and that no link leads out of the user's folder.
use super::lines::PROGRAM;
use crate::pc::file::{move_new, names_of, put_over};
use crate::store::disk;
use sidegrid_agent::Agent;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// Far more than anybody has in one.
const LARGEST: u64 = 8 * 1024 * 1024;
const FILE_SHARE_READ: u32 = 1;
const FILE_SHARE_DELETE: u32 = 4;
const MARK: &str = "\u{feff}";

pub const NOT_READ: &str = "This file is written in a way that Sidegrid can't read, so it stays as it is. Look at it in an editor: often there is a comma too many.";
const NOT_TEXT: &str = "This file isn't saved as UTF-8, so Sidegrid can't read it and it stays as it is. Save it as UTF-8 in an editor.";
const TOO_LARGE: &str = "This file is larger than 8 MB, which is more than Sidegrid reads of settings, so it stays as it is.";
const OUTSIDE: &str =
    "This file is behind a link that leads out of your user folder, so it stays as it is.";
const HELD: &str = "This file can't be changed now. Another program holds it, or it is read only.";
pub const CHANGED: &str =
    "Another program changed this file at the same moment, so nothing was written. Try again.";

/// What is said of a file with a second name (a hard link), and what somebody can do about it.
fn two_names(file: &Path, bytes: &[u8]) -> String {
    let file = file.display();
    let has_ours = String::from_utf8_lossy(bytes)
        .to_lowercase()
        .contains(PROGRAM);
    let by_hand = match has_ours {
        true => format!(
            " Or take the lines of Sidegrid out in an editor: those with {PROGRAM} in them."
        ),
        false => String::new(),
    };
    format!(
        "{file} is in two places on this PC at once (a hard link). Changing it here would part them, so it stays as it is. To undo the link, copy the file, delete this one, and give the copy its name.{by_hand}"
    )
}

/// A settings file as it was read.
pub struct Settings {
    /// Where it really is.
    file: PathBuf,
    /// None: the agent is here, and has no such file.
    bytes: Option<Vec<u8>>,
}

/// Where an agent has what we write in.
pub fn place(home: &Path, agent: Agent) -> PathBuf {
    match agent {
        Agent::Claude => home.join(".claude").join("settings.json"),
        Agent::Codex => home.join(".codex").join("hooks.json"),
    }
}

/// What the names of the files beside it have in them, and the end of the one that holds what was there.
const OURS: &str = ".sidegrid-";
const OLD: &str = ".old";

fn is_missing(e: &io::Error) -> bool {
    e.kind() == ErrorKind::NotFound
}

/// Puts back the file that a stop left beside its place, in the middle of a write. Whether there was one. Only then is the new one still
/// beside it too. An old one alone is from a change that was done, so whoever took the file away since then did mean it.
fn came_back(file: &Path) -> bool {
    let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else {
        return false;
    };
    let begins = format!(".{}{OURS}", name.to_string_lossy());
    let new_of = |front: &str| folder.join(format!("{front}{}", disk::NEW));
    let is_old = |found: &PathBuf| {
        let name = found.file_name().unwrap_or_default().to_string_lossy();
        let front = name.strip_suffix(OLD).filter(|n| n.starts_with(&begins));
        front.is_some_and(|front| new_of(front).is_file())
    };
    let all = fs::read_dir(folder).into_iter().flatten().flatten();
    let old = all.map(|found| found.path()).find(is_old);
    let is_back = old.as_ref().is_some_and(|old| move_new(old, file).is_ok());
    if let Some(old) = old.filter(|_| is_back) {
        let _ = fs::remove_file(old.with_extension(&disk::NEW[1..]));
    }
    is_back
}

/// None when the agent isn't here: it has no folder, and gets none from us. An error is a sentence.
pub fn read(home: &Path, agent: Agent) -> Result<Option<Settings>, String> {
    let named = place(home, agent);
    let home = fs::canonicalize(home).map_err(|_| NOT_READ)?;
    let place = place(&home, agent);
    let folder = place.parent().unwrap_or(&home);
    let folder = match fs::canonicalize(folder) {
        Err(e) if is_missing(&e) => return Ok(None),
        folder => folder.map_err(|_| HELD)?,
    };
    if !folder.starts_with(&home) || folder == home {
        return Err(OUTSIDE.into());
    }
    let file = folder.join(place.file_name().unwrap_or_default());
    if disk::is_missing(&file) && !came_back(&file) {
        return Ok(Some(Settings { file, bytes: None }));
    }
    // A link to another place in the user's folder is followed, and stays a link.
    let file = fs::canonicalize(file).map_err(|_| NOT_READ)?;
    if !file.starts_with(&home) {
        return Err(OUTSIDE.into());
    }
    let about = fs::metadata(&file).map_err(|_| HELD)?;
    if !about.is_file() {
        return Err(NOT_READ.into());
    }
    if about.len() > LARGEST {
        return Err(TOO_LARGE.into());
    }
    let bytes = disk::retry(|| {
        let mut open = File::open(&file)?;
        let mut bytes = Vec::new();
        open.read_to_end(&mut bytes)?;
        Ok((bytes, names_of(&open)?))
    });
    let (bytes, names) = bytes.map_err(|_| HELD)?;
    if names > 1 {
        return Err(two_names(&named, &bytes));
    }
    std::str::from_utf8(&bytes).map_err(|_| NOT_TEXT)?;
    let bytes = Some(bytes);
    Ok(Some(Settings { file, bytes }))
}

impl Settings {
    /// None when there is no file.
    pub fn text(&self) -> Option<&str> {
        let text = std::str::from_utf8(self.bytes.as_deref()?).ok()?;
        Some(text.strip_prefix(MARK).unwrap_or(text))
    }

    pub fn bytes(&self) -> Option<&[u8]> {
        self.bytes.as_deref()
    }

    /// The file as it is now, when it is still what was read. Nobody writes in it as long as this is open.
    fn hold(&self, bytes: &[u8]) -> Result<File, &'static str> {
        let mut open = File::options();
        open.read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE);
        let file = disk::retry(|| open.open(&self.file));
        let mut file = file.map_err(|e| if is_missing(&e) { CHANGED } else { HELD })?;
        let mut now = Vec::new();
        file.read_to_end(&mut now).map_err(|_| HELD)?;
        if now == bytes { Ok(file) } else { Err(CHANGED) }
    }

    /// Writes this in its place. Who may read it stays as it was.
    pub fn write(&self, text: &str) -> Result<(), &'static str> {
        let beside = |end: &str| {
            let name = self.file.file_name().unwrap_or_default().to_string_lossy();
            let name = format!(".{name}{OURS}{}{end}", std::process::id());
            self.file.with_file_name(name)
        };
        let has_mark = self
            .bytes
            .as_ref()
            .is_some_and(|b| b.starts_with(MARK.as_bytes()));
        let text = [if has_mark { MARK } else { "" }, text].concat();
        let (new, old) = (beside(disk::NEW), beside(OLD));
        // One that a stop left behind. Nobody else gives a file these names. The old one goes only when the file itself is there.
        let _ = fs::remove_file(&new);
        if self.bytes.is_some() {
            let _ = fs::remove_file(&old);
        }
        let written = File::create_new(&new).and_then(|mut out| {
            out.write_all(text.as_bytes())?;
            out.sync_all()
        });
        let done = written.map_err(|_| HELD).and_then(|()| match &self.bytes {
            None => move_new(&new, &self.file).map_err(|e| match e.kind() {
                ErrorKind::AlreadyExists => CHANGED,
                _ => HELD,
            }),
            Some(bytes) => {
                let _held = self.hold(bytes)?;
                put_over(&self.file, &new, &old).map_err(|_| HELD)
            }
        });
        if done.is_err() {
            let _ = fs::remove_file(&new);
        } else if self.bytes.is_some() {
            let _ = fs::remove_file(&old);
        }
        done
    }

    /// Takes the file away, for one that we made.
    pub fn remove(&self) -> Result<(), &'static str> {
        let Some(bytes) = &self.bytes else {
            return Ok(());
        };
        let _held = self.hold(bytes)?;
        fs::remove_file(&self.file).map_err(|_| HELD)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Home(PathBuf);

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn home(name: &str) -> Home {
        let folder = format!("sidegrid-settings-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("home/.claude")).expect("made");
        Home(folder)
    }

    fn names(folder: &Path) -> Vec<String> {
        let all = fs::read_dir(folder).expect("there");
        let name = |e: io::Result<fs::DirEntry>| e.expect("one").file_name();
        all.map(|e| name(e).to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn what_was_changed_meanwhile_is_not_written_over() {
        let kept = home("changed");
        let home = kept.0.join("home");
        let file = place(&home, Agent::Claude);
        let read = || {
            super::read(&home, Agent::Claude)
                .expect("read")
                .expect("here")
        };
        assert!(super::read(&home, Agent::Codex).expect("read").is_none());
        let (missing, folder) = (read(), file.parent().expect("one"));
        fs::write(&file, "\u{feff}{}").expect("written");
        assert_eq!(missing.write("ours"), Err(CHANGED), "made meanwhile");
        // A stop in the middle of a write, by a server that is another one now.
        let old = folder.join(".settings.json.sidegrid-1.old");
        let new = folder.join(".settings.json.sidegrid-1.new");
        fs::rename(&file, &old).expect("moved");
        assert!(
            read().bytes().is_none(),
            "that change was done, and somebody took the file away later"
        );
        fs::write(&new, "ours").expect("written");
        assert!(read().bytes().is_some() && !old.exists() && !new.exists());
        let found = read();
        assert_eq!(found.text(), Some("{}"));
        found.write("{ }").expect("written");
        assert_eq!(fs::read(&file).expect("there"), "\u{feff}{ }".as_bytes());
        assert_eq!(found.write("ours"), Err(CHANGED), "changed meanwhile");
        assert_eq!(found.remove(), Err(CHANGED));
        let held = File::options().read(true).share_mode(0).open(&file);
        let was = fs::read_to_string(&file).is_err();
        assert!(was, "nobody else gets in");
        drop(held);
        let found = read();
        let locked = File::options().read(true).share_mode(1).open(&file);
        assert_eq!(found.write("ours"), Err(HELD), "it can't be moved now");
        drop(locked);
        let mut only_read = fs::metadata(&file).expect("there").permissions();
        only_read.set_readonly(true);
        fs::set_permissions(&file, only_read.clone()).expect("set");
        assert_eq!(found.write("ours"), Err(HELD), "read only");
        #[expect(clippy::permissions_set_readonly_false)]
        only_read.set_readonly(false);
        fs::set_permissions(&file, only_read).expect("set");
        assert_eq!(names(folder), ["settings.json"], "nothing is left behind");
        read().remove().expect("removed");
        assert!(names(folder).is_empty());
    }

    #[test]
    fn a_link_out_of_the_users_folder_is_not_followed() {
        let kept = home("link");
        let (home, other) = (kept.0.join("home"), kept.0.join("other"));
        fs::create_dir_all(&other).expect("made");
        fs::write(other.join("hooks.json"), "{}").expect("written");
        // A junction needs no rights of its own, unlike a link to a file.
        let (link, to) = (home.join(".codex"), other.clone());
        let made = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([&link, &to])
            .output();
        assert!(made.expect("run").status.success());
        assert_eq!(read(&home, Agent::Codex).err().as_deref(), Some(OUTSIDE));
        assert_eq!(fs::read(other.join("hooks.json")).expect("there"), b"{}");
        let _ = fs::remove_dir(&link);
    }
}
