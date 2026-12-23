//! The data folder: where it is, that one server at a time has it, and taking it away.
use crate::store::disk;
use sidegrid_build::{Build, THIS};
use std::fs::{self, File, TryLockError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// What is ours in the build's folder. The real one's folder is 1.x's own: nothing else in it is ever written, moved or taken away.
const VERSION: &str = "v2";
/// Where everything of the preview's is put together, before it is there as the one above.
const COMING: &str = "v2-coming";

/// The user's local app data. `SIDEGRID_EARLIER_DIR` stands for it in a test, and a debug build only takes that: it never comes near what
/// somebody has there.
pub fn local() -> Option<PathBuf> {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let usual = || set("LOCALAPPDATA").filter(|_| !cfg!(debug_assertions));
    set("SIDEGRID_EARLIER_DIR")
        .or_else(usual)
        .map(PathBuf::from)
}

/// Where a build keeps everything, in the user's local app data.
pub fn of(build: &Build, local: &Path) -> PathBuf {
    local.join(build.folder).join(VERSION)
}

/// Beside a data folder: on the same disk, so what is there gets its place in one step.
pub fn coming(root: &Path) -> PathBuf {
    root.with_file_name(COMING)
}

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
        .map(|local| of(&THIS, Path::new(&local)))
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

/// Takes away everything this build keeps there, for the uninstaller, and nothing beside it: in the real one's folder is all of 1.x. Of a
/// link only the link goes. What was left, and why.
pub fn forget(build: &Build, local: &Path) -> Result<(), String> {
    let root = of(build, local);
    if !disk::is_missing(&root) && matches!(hold(&root), Err(Taken::Running)) {
        return Err(format!("{} is in use", root.display()));
    }
    for folder in [coming(&root), root] {
        let gone = disk::remove_itself(local, &folder);
        if let Err(e) = gone.or_else(|e| disk::is_missing(&folder).then_some(()).ok_or(e)) {
            return Err(format!("{}: {e}", folder.display()));
        }
    }
    // Only when nothing else is in it.
    let _ = fs::remove_dir(local.join(build.folder));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sidegrid_build::PREVIEW;
    use std::collections::BTreeMap;

    const REAL: Build = Build {
        folder: "dev.themely.sidegrid",
        ..PREVIEW
    };

    /// Every file and folder from here down, with what is in it.
    fn all(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut found = BTreeMap::new();
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                found.extend(all(&path));
            }
            found.insert(path.clone(), fs::read(&path).unwrap_or_default());
        }
        found
    }

    #[test]
    fn no_test_reaches_what_somebody_has() {
        let is_given = |name| std::env::var_os(name).is_some();
        assert!(is_given("SIDEGRID_EARLIER_DIR") || local().is_none());
        assert!(is_given("SIDEGRID_DATA_DIR") || find().is_err());
    }

    /// The box in the uninstaller is ticked: whichever of the two it is, all of 1.x is there as it was, and so is the other one.
    #[test]
    fn what_goes_is_ours_alone() {
        let local = std::env::temp_dir().join(format!("sidegrid-forget-{}", std::process::id()));
        let _ = fs::remove_dir_all(&local);
        let write = |name: &str| {
            let file = local.join(name);
            fs::create_dir_all(file.parent().expect("a folder")).expect("made");
            fs::write(file, name).expect("written");
        };
        for name in [
            r"dev.themely.sidegrid\Dashboard\dashboard.json",
            r"dev.themely.sidegrid\EBWebView\Default\Cookies",
            r"dev.themely.sidegrid\agent-hook.key",
            r"dev.themely.sidegrid\v20\kept.txt",
            r"Sidegrid\sidegrid.exe",
        ] {
            write(name);
        }
        let of_1x = all(&local);
        // Nothing of ours is there yet.
        assert_eq!(forget(&REAL, &local), Ok(()));
        assert!(all(&local) == of_1x);

        let outside = local.join("outside");
        write(r"outside\kept.txt");
        for (build, other) in [(&REAL, &PREVIEW), (&PREVIEW, &REAL)] {
            let _ = fs::remove_dir_all(of(other, &local));
            fs::create_dir_all(of(other, &local)).expect("made");
            fs::write(of(other, &local).join("theirs.txt"), "x").expect("written");
            let own = of(build, &local);
            let _ = fs::remove_dir_all(&own);
            let _ = fs::remove_dir(local.join(build.folder));
            let before = all(&local);
            fs::create_dir_all(own.join("mine")).expect("made");
            fs::write(own.join("mine/a.txt"), "x").expect("written");
            fs::create_dir_all(coming(&own).join("mine")).expect("made");
            let link = std::process::Command::new("cmd")
                .args(["/d", "/c", "mklink", "/j"])
                .args([own.join("link"), outside.clone()])
                .output();
            assert!(link.expect("cmd").status.success());
            {
                let _held = hold(&own);
                assert!(forget(build, &local).is_err(), "a server has it");
            }
            assert!(own.join("mine/a.txt").is_file());
            assert_eq!(forget(build, &local), Ok(()));
            assert!(all(&local) == before);
        }
        // All of it lies somewhere else, and a link leads there.
        let own = of(&REAL, &local);
        let _ = fs::remove_dir_all(&own);
        let link = std::process::Command::new("cmd")
            .args(["/d", "/c", "mklink", "/j"])
            .args([&own, &outside])
            .output();
        assert!(link.expect("cmd").status.success());
        assert_eq!(forget(&REAL, &local), Ok(()));
        assert!(!own.exists() && outside.join("kept.txt").is_file());
        assert!(
            of_1x
                .iter()
                .all(|(path, was)| fs::read(path).unwrap_or_default() == *was)
        );
        let _ = fs::remove_dir_all(&local);
    }
}
