//! What the web engine has kept of the sites that a card keeps the user signed in to (desktop/src/sites). It goes when the user signs out of
//! all of them, and when everything begins anew. The app can still have it open then, so first it is written down that it goes: nothing uses
//! it any more until it has.
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// Beside what else can be made again, though this can't: it is in no backup, and nobody else's program is asked to keep it.
const FOLDER: &str = "cache/sites";
const GOES: &str = "cache/sites-go";

pub fn folder(root: &Path) -> PathBuf {
    root.join(FOLDER)
}

/// It goes, now or later. Whether that is new.
pub fn mark(root: &Path) -> io::Result<bool> {
    let mark = root.join(GOES);
    if mark.try_exists()? {
        return Ok(false);
    }
    mark.parent().map_or(Ok(()), std::fs::create_dir_all)?;
    std::fs::write(mark, b"").map(|()| true)
}

/// Whether it is to go, and hasn't yet.
pub fn is_marked(root: &Path) -> bool {
    root.join(GOES).exists()
}

/// It stays after all.
pub fn unmark(root: &Path) -> io::Result<()> {
    or_gone(std::fs::remove_file(root.join(GOES)))
}

/// Deletes it if it is to go. To be called before anything uses it. An error: it is still there.
pub fn finish(root: &Path) -> io::Result<()> {
    if !root.join(GOES).try_exists()? {
        return Ok(());
    }
    or_gone(std::fs::remove_dir_all(folder(root)))?;
    unmark(root)
}

fn or_gone(done: io::Result<()>) -> io::Result<()> {
    done.or_else(|e| match e.kind() {
        ErrorKind::NotFound => Ok(()),
        _ => Err(e),
    })
}

#[test]
fn what_is_held_goes_later_and_what_nobody_marked_stays() {
    use std::os::windows::fs::OpenOptionsExt;
    let root = std::env::temp_dir().join(format!("sidegrid-sites-{}", std::process::id()));
    let cookies = folder(&root).join("EBWebView/Cookies");
    std::fs::create_dir_all(cookies.parent().expect("a folder")).expect("a folder");
    std::fs::write(&cookies, "who=me").expect("a file");
    finish(&root).expect("nothing to do");
    assert!(cookies.is_file());

    assert!(mark(&root).expect("marked") && !mark(&root).expect("marked"));
    let mut open = std::fs::File::options();
    let held = open.read(true).share_mode(1).open(&cookies).expect("open");
    assert!(finish(&root).is_err() && cookies.is_file());
    drop(held);
    finish(&root).expect("gone");
    assert!(!folder(&root).exists() && !root.join(GOES).exists());
    std::fs::remove_dir_all(&root).expect("ours");
}
