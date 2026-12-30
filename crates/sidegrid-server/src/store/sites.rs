//! What the web engine has kept of the sites that a card keeps the user signed in to (desktop/src/sites). It goes when the user signs out of
//! all of them, and when everything begins anew. The app can still have it open then, so first it is written down that it goes: nothing uses
//! it any more until it has.
use super::restore;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// Beside what else can be made again, though this can't: it is in no backup, and nobody else's program is asked to keep it.
const FOLDER: &str = "cache/sites";
const GOES: &str = "cache/sites-go";
/// What is in the mark of a reset. Another one is of somebody who signs out, and stays when the reset is undone.
const RESET: &[u8] = b"reset";

pub fn folder(root: &Path) -> PathBuf {
    root.join(FOLDER)
}

/// It goes, now or later.
pub fn mark(root: &Path) -> io::Result<()> {
    set(root, b"")
}

fn set(root: &Path, why: &[u8]) -> io::Result<()> {
    let mark = root.join(GOES);
    mark.parent().map_or(Ok(()), std::fs::create_dir_all)?;
    std::fs::write(mark, why)
}

/// The same with everything else, once the reset has gone through: as long as that one can still be undone, nobody deletes anything.
pub fn mark_with_reset(root: &Path) -> io::Result<()> {
    if root.join(GOES).try_exists()? {
        return Ok(());
    }
    set(root, RESET)
}

/// The reset has gone through, so another one that is undone has no say in it.
pub fn reset_is_through(root: &Path) -> io::Result<()> {
    if root.join(GOES).try_exists()? {
        return mark(root);
    }
    Ok(())
}

/// The reset is undone, so it stays, unless somebody signed out besides.
pub fn undo_reset(root: &Path) -> io::Result<()> {
    let mark = root.join(GOES);
    match std::fs::read(&mark) {
        Ok(why) if why == RESET => or_gone(std::fs::remove_file(mark)),
        Ok(_) => Ok(()),
        Err(e) => or_gone(Err(e)),
    }
}

/// Whether it is to go now, and hasn't yet.
pub fn is_marked(root: &Path) -> bool {
    root.join(GOES).exists() && !restore::has_begun(root)
}

/// Deletes it if it is to go. To be called before anything uses it. An error: it is still there.
pub fn finish(root: &Path) -> io::Result<()> {
    if !root.join(GOES).try_exists()? {
        return Ok(());
    }
    if restore::has_begun(root) {
        return Err(io::Error::other("a reset isn't through yet"));
    }
    or_gone(std::fs::remove_dir_all(folder(root)))?;
    or_gone(std::fs::remove_file(root.join(GOES)))
}

fn or_gone(done: io::Result<()>) -> io::Result<()> {
    done.or_else(|e| match e.kind() {
        ErrorKind::NotFound => Ok(()),
        _ => Err(e),
    })
}

/// The only one that would notice when every start signed the user out of all sites.
#[test]
fn what_is_held_goes_later_and_what_nobody_marked_stays() {
    use std::os::windows::fs::OpenOptionsExt;
    let root = std::env::temp_dir().join(format!("sidegrid-sites-{}", std::process::id()));
    let cookies = folder(&root).join("EBWebView/Cookies");
    std::fs::create_dir_all(cookies.parent().expect("a folder")).expect("a folder");
    std::fs::write(&cookies, "who=me").expect("a file");
    finish(&root).expect("nothing to do");
    assert!(cookies.is_file());

    mark(&root).expect("marked");
    let mut open = std::fs::File::options();
    let held = open.read(true).share_mode(1).open(&cookies).expect("open");
    assert!(finish(&root).is_err() && cookies.is_file());
    drop(held);
    finish(&root).expect("gone");
    assert!(!folder(&root).exists() && !root.join(GOES).exists());
    std::fs::remove_dir_all(&root).expect("ours");
}
