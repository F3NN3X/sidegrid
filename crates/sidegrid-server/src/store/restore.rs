//! Putting a backup back. What is in it is unpacked beside what is there, and then they change places, one after the other. That can't
//! be done in one step, so a mark says that it has begun: a start that finds it goes on until it is done, and one that doesn't find
//! it has everything as it was. What was replaced goes to `state/set-aside/`.
use super::backup::{self, ABOUT, LIMITS, STATE, TOP};
use super::{LAST_GOOD, Refused, aside, disk, inside, sites};
use crate::{clock, log};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const FOLDER: &str = "restore";
/// Beside what is unpacked, so nothing in a zip can be taken for it.
const MARK: &str = "restore/begun";
const UNPACKED: &str = "restore/new";
/// Another word for each backup that was put back. A window can hear of it after the next start too.
const LAST: &str = "state/restored";
const AGAIN: Duration = Duration::from_millis(100);

/// What the mark says: where everything goes that is replaced, and which places the backup has something for.
#[derive(Serialize, Deserialize)]
struct Begun {
    before: String,
    new: Vec<String>,
    /// Everything begins anew. The last good settings go too then, and those that were put aside: they would come back.
    #[serde(default)]
    reset: bool,
}

/// The settings that only go when everything begins anew, from the data folder down.
pub fn old_settings(root: &Path) -> impl Iterator<Item = String> {
    let aside = aside::all(root).into_iter().filter(|a| a.file == STATE[0]);
    let good = [LAST_GOOD.to_string()].into_iter();
    good.chain(aside.map(|a| a.now))
        .filter(|name| !disk::is_missing(&root.join(name)))
}

/// Whether what lies here goes when everything begins anew. `left` is as a backup says it: a file, or a place in one.
pub fn goes(left: &str) -> bool {
    let file = left.split_once(": ").map_or(left, |(file, _)| file);
    file.starts_with("mine/") || STATE.contains(&file)
}

fn places() -> impl Iterator<Item = &'static str> {
    ["mine"].into_iter().chain(STATE)
}

/// Where what the backup has for a place is, once it is unpacked.
pub fn new(root: &Path, place: &str) -> PathBuf {
    root.join(UNPACKED).join(TOP).join(place)
}

/// What a backup says of itself.
pub struct About {
    /// What is not in it.
    pub left: Vec<String>,
    /// The packages that were installed when it was made.
    pub packages: Vec<Value>,
    /// What was sent to Themely by then.
    pub sent: Value,
}

/// Unpacks a backup beside what is there, once it is known to be one.
pub fn unpack(root: &Path, file: &Path) -> Result<About, Refused> {
    forget(root);
    let into = root.join(UNPACKED);
    let done = make(root, &into).and_then(|()| {
        sidegrid_formats::unpack(file, &into, &LIMITS).map_err(|not| {
            log::say(&format!(
                "a backup can't be unpacked: {}",
                backup::told(not.why)
            ));
            // A full disk says nothing of the backup.
            not.error.map_or_else(
                || Refused::Unusable(backup::DAMAGED.into()),
                |e| disk::refused(&e),
            )
        })
    });
    done.and_then(|top| {
        let about = known(&top)?;
        // All the way on the disk before anything is moved for it.
        disk::flush(&into).map_err(|e| disk::refused(&e))?;
        Ok(about)
    })
    .inspect_err(|_| forget(root))
}

fn make(root: &Path, into: &Path) -> Result<(), Refused> {
    if disk::has_link(root, into) {
        return Err(Refused::Link);
    }
    fs::create_dir_all(into).map_err(|e| disk::refused(&e))
}

/// Whether one is going on, or came to a stop halfway: a document that isn't there now can be on its way.
pub fn has_begun(root: &Path) -> bool {
    !disk::is_missing(&root.join(MARK))
}

/// Below which folder that is which a start leaves at a place, once it has gone on with what was cut off: the data folder, or where the
/// backup is unpacked. None: nothing is left there.
pub fn leaves(root: &Path, place: &str) -> io::Result<Option<PathBuf>> {
    let mark = disk::read(root, &root.join(MARK))?;
    let begun = mark.and_then(|mark| serde_json::from_slice::<Begun>(&mark).ok());
    let Some(begun) = begun else {
        return Ok(Some(root.to_path_buf()));
    };
    // As `forward` does it.
    let has_new = begun.new.iter().any(|p| p == place);
    Ok(if has_new && new(root, place).exists() {
        Some(root.join(UNPACKED).join(TOP))
    } else if !has_new && !root.join(&begun.before).join(place).exists() {
        None
    } else {
        Some(root.to_path_buf())
    })
}

/// What a backup says of itself, when it is one that this version can read.
fn known(top: &Path) -> Result<About, Refused> {
    let file = top.join(ABOUT);
    let is_small = fs::metadata(&file).is_ok_and(|m| m.len() <= inside::LARGEST_DOCUMENT);
    let about = is_small.then(|| fs::read(&file).ok()).flatten();
    let about = inside::about(about).map_err(Refused::Unusable)?;
    let left = about.get("left").and_then(Value::as_array);
    let left = left.into_iter().flatten().filter_map(Value::as_str);
    let packages = about.get("packages").and_then(Value::as_array);
    Ok(About {
        left: left.map(str::to_string).collect(),
        packages: packages.cloned().unwrap_or_default(),
        sent: about.get("sent").cloned().unwrap_or_default(),
    })
}

/// Takes away what was unpacked. Only when nothing has changed places, or everything has.
pub fn forget(root: &Path) {
    let _ = disk::remove(root, &root.join(UNPACKED));
    // A mark that was cut off before it was one.
    disk::sweep(root, &root.join(FOLDER), 0);
    disk::remove_empty(root, &root.join(FOLDER));
}

pub struct Stopped {
    pub why: Refused,
    /// Some have changed places and some have not, and the next start goes on.
    pub halfway: bool,
}

/// Gives where everything is that was replaced. `reset`: with nothing in its place.
pub fn swap(root: &Path, reset: bool) -> Result<String, Stopped> {
    let begun = begin(root, reset).map_err(|e| {
        forget(root);
        Stopped {
            why: disk::refused(&e),
            halfway: false,
        }
    })?;
    match forward(root, &begun) {
        Ok(()) => Ok(begun.before),
        Err(e) => {
            log::say(&format!("the backup is not put back: {e}"));
            Err(Stopped {
                why: disk::refused(&e),
                halfway: back(root, &begun).is_err(),
            })
        }
    }
}

fn begin(root: &Path, reset: bool) -> io::Result<Begun> {
    let before = aside::before_restore(root)?;
    let begun = Begun {
        before: aside::within(root, &before),
        new: places()
            .filter(|p| new(root, p).exists())
            .map(str::to_string)
            .collect(),
        reset,
    };
    disk::write(root, &root.join(MARK), &serde_json::to_vec(&begun)?).inspect_err(|_| {
        disk::remove_empty(root, &before);
    })?;
    Ok(begun)
}

/// Moves what is at a place to `old`, or beside it when something is there already: made since by someone else. An empty folder is as
/// good as none, and goes.
fn put_away(root: &Path, now: &Path, old: &Path) -> io::Result<()> {
    if disk::is_missing(now) {
        return Ok(());
    }
    if !disk::has_link(root, now) && now.is_dir() && fs::read_dir(now)?.next().is_none() {
        return disk::retry(|| fs::remove_dir(now));
    }
    let name = old.file_name().unwrap_or_default().to_string_lossy();
    let free = (2..).map(|n| old.with_file_name(format!("{name}-{n}")));
    let mut free = [old.to_path_buf()].into_iter().chain(free);
    let to = free.find(|to| disk::is_missing(to)).unwrap_or_default();
    disk::take(root, now, &to)
}

/// Every step looks at what is there first, so this can be done again from wherever it stopped.
fn forward(root: &Path, begun: &Begun) -> io::Result<()> {
    for place in places() {
        let (now, new) = (root.join(place), new(root, place));
        let old = root.join(&begun.before).join(place);
        let has_new = begun.new.iter().any(|p| p == place);
        let waits = if has_new { new.exists() } else { !old.exists() };
        if waits {
            put_away(root, &now, &old)?;
        }
        if has_new && waits {
            disk::take(root, &new, &now)?;
        }
    }
    if begun.reset {
        let before = root.join(&begun.before);
        for name in old_settings(root).collect::<Vec<_>>() {
            disk::take(root, &root.join(&name), &before.join(&name))?;
        }
    }
    if begun.reset {
        // The app can still have them open: they go once this is through and it lets go of them.
        sites::mark_with_reset(root)?;
    }
    // Before it counts as done, so no start finds the one without the other.
    disk::write(
        root,
        &root.join(LAST),
        clock::millis().to_string().as_bytes(),
    )?;
    disk::remove(root, &root.join(MARK))?;
    if begun.reset {
        let _ = sites::reset_is_through(root);
    }
    forget(root);
    Ok(())
}

/// The word for the backup that was put back last.
pub fn last(root: &Path) -> Option<String> {
    let word = disk::read(root, &root.join(LAST)).ok().flatten()?;
    let word = String::from_utf8(word).ok()?;
    // It goes into the head of an answer.
    let is_ours = !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit());
    is_ours.then_some(word)
}

/// Everything in its place as it was.
fn back(root: &Path, begun: &Begun) -> io::Result<()> {
    let before = root.join(&begun.before);
    for place in places() {
        let (now, new, old) = (root.join(place), new(root, place), before.join(place));
        let has_new = begun.new.iter().any(|p| p == place);
        if has_new && !new.exists() && now.exists() {
            disk::take(root, &now, &new)?;
        }
        if old.exists() {
            put_away(root, &now, &old)?;
            disk::take(root, &old, &now)?;
        }
    }
    if begun.reset {
        settings_back(root, &before)?;
        sites::undo_reset(root)?;
    }
    disk::remove(root, &root.join(MARK))?;
    disk::remove_empty(root, &before.join("state"));
    forget(root);
    Ok(())
}

/// Those that only a reset takes, where they were.
fn settings_back(root: &Path, before: &Path) -> io::Result<()> {
    let aside = disk::names(root, &before.join(aside::FOLDER))?;
    let aside = aside
        .iter()
        .map(|at| format!("{}/{at}/{}", aside::FOLDER, STATE[0]));
    for name in aside.chain([LAST_GOOD.to_string()]) {
        let (now, old) = (root.join(&name), before.join(&name));
        if old.exists() && !now.exists() {
            disk::take(root, &old, &now)?;
        }
        // Also one that was made for a move that failed.
        disk::remove_empty(&before.join("state"), old.parent().unwrap_or(before));
    }
    Ok(())
}

/// How a restore that was found at the start came out.
pub enum Found {
    Nothing,
    /// It could not be done, and everything is as it was.
    Undone,
    /// It can go neither way for now.
    Halfway,
}

/// At the start: goes on with one that had begun, and takes away one that had not. The server starts whatever comes of it, once the
/// mark could be read or `patience` is over.
pub fn finish(root: &Path, patience: Duration) -> Found {
    let began = Instant::now();
    let mark = loop {
        match disk::read(root, &root.join(MARK)) {
            Ok(None) => {
                forget(root);
                return Found::Nothing;
            }
            Ok(Some(mark)) => break mark,
            Err(_) if began.elapsed() < patience => std::thread::sleep(AGAIN),
            Err(_) => return Found::Halfway,
        }
    };
    log::say("going on with a restore that was cut off");
    let begun: Option<Begun> = serde_json::from_slice(&mark).ok();
    let Some(begun) = begun.filter(|b| aside::is_before_restore(&b.before)) else {
        return Found::Halfway;
    };
    let Err(e) = forward(root, &begun) else {
        return Found::Nothing;
    };
    log::say(&format!("it can't go on: {e}"));
    match back(root, &begun) {
        Ok(()) => Found::Undone,
        Err(e) => {
            log::say(&format!("and it can't go back: {e}"));
            Found::Halfway
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Doc, Store, settings};
    use super::*;
    use crate::store::pace::Pace;
    use std::fs::File;
    use std::os::windows::fs::OpenOptionsExt;

    const FILES: [&str; 4] = [
        "mine/files/a.txt",
        "state/settings.json",
        "state/alerts.json",
        "state/secrets.json",
    ];

    fn text(root: &Path, file: &str) -> String {
        fs::read_to_string(root.join(file)).unwrap_or_default()
    }

    fn read(root: &Path, doc: &Doc) -> Result<Option<Vec<u8>>, Refused> {
        disk::read(root, &doc.file(root)).map_err(|e| disk::refused(&e))
    }

    fn put(root: &Path, file: &str, text: &str) {
        disk::write(root, &root.join(file), text.as_bytes()).expect("written");
    }

    const FIRST: &str = r#"{ "format": 1, "alerts": [] }"#;
    const SECOND: &str = r#"{ "format": 1, "alerts": [], "off": true }"#;

    /// A folder and a backup of it, and other things in it since. The alerts are only there since.
    fn folder(name: &str) -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("sidegrid-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        put(&root, FILES[0], "first");
        put(&root, FILES[1], r#"{ "format": 1 }"#);
        put(&root, FILES[3], "one");
        let made = backup::make(
            &root,
            backup::Why::You,
            None,
            &|doc| read(&root, doc),
            || {},
            &Pace::default(),
        )
        .expect("a backup");
        assert_eq!(made.left, ["state/secrets.json"]);
        put(&root, FILES[0], "second");
        put(&root, FILES[1], r#"{ "format": 1, "debug": true }"#);
        put(&root, FILES[2], SECOND);
        put(&root, FILES[3], "two");
        (
            root.clone(),
            backup::find(&root, &made.name).expect("there"),
        )
    }

    fn all(root: &Path) -> [String; 4] {
        FILES.map(|file| text(root, file))
    }

    #[test]
    fn a_restore_cut_off_leaves_the_old_or_the_new() {
        // Cut off before the mark, right after it, and after each of the moves.
        for stop in 0..=6 {
            let (root, file) = folder("restore");
            let old = all(&root);
            unpack(&root, &file).expect("unpacked");
            put(&root, "restore/.begun.1-0.new", "cut off");
            if stop > 0 {
                let begun = begin(&root, false).expect("begun");
                let before = root.join(&begun.before);
                let moves = [
                    (root.join("mine"), before.join("mine")),
                    (new(&root, "mine"), root.join("mine")),
                    (root.join(FILES[1]), before.join(FILES[1])),
                    (new(&root, FILES[1]), root.join(FILES[1])),
                    (root.join(FILES[2]), before.join(FILES[2])),
                ];
                for (from, to) in &moves[..stop - 1] {
                    disk::take(&root, from, to).expect("a move");
                }
            }
            let store = Store::open(&root, "1");
            let now = all(&root);
            // A window that is still open hears that it was put back.
            let settings = Doc::new(super::super::Kind::Settings, None).expect("one");
            let knows = store.read(&settings).expect("there").restored;
            assert_eq!(knows.is_some(), stop > 0);
            if stop == 0 {
                assert_eq!(now, old);
            } else {
                let want = ["first", r#"{ "format": 1 }"#, "", "two"];
                assert_eq!(now, want, "stopped at {stop}");
                let kept = &aside::restored(&root)[0];
                assert_eq!(text(kept, FILES[0]), "second", "what it replaced is kept");
                assert_eq!(text(kept, FILES[2]), SECOND);
            }
            assert!(!root.join(FOLDER).exists(), "nothing is left behind");
            let _ = fs::remove_dir_all(&root);
        }
    }

    #[test]
    fn one_that_cannot_go_on_starts_with_what_was_there() {
        let (root, file) = folder("held");
        let old = all(&root);
        unpack(&root, &file).expect("unpacked");
        begin(&root, false).expect("begun");
        let held = File::options()
            .read(true)
            .share_mode(1)
            .open(root.join(FILES[1]));
        assert!(matches!(finish(&root, Duration::ZERO), Found::Undone));
        drop(held);
        assert_eq!(all(&root), old);
        assert!(aside::restored(&root).is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn whatever_is_held_it_ends_with_the_old_or_the_new() {
        std::thread::scope(|s| {
            for stop in 0..=4 {
                s.spawn(move || held_at(stop));
            }
        });
    }

    /// Another program holds one of the files for three starts: it can take as long as it likes, and then it goes on by itself.
    fn held_at(stop: usize) {
        for held in 0..7 {
            let (root, file) = folder(&format!("held-files-{stop}"));
            let old = all(&root);
            unpack(&root, &file).expect("unpacked");
            let begun = begin(&root, false).expect("begun");
            let before = root.join(&begun.before);
            let moves = [
                (root.join("mine"), before.join("mine")),
                (new(&root, "mine"), root.join("mine")),
                (root.join(FILES[1]), before.join(FILES[1])),
                (new(&root, FILES[1]), root.join(FILES[1])),
            ];
            for (from, to) in &moves[..stop] {
                disk::take(&root, from, to).expect("a move");
            }
            let files = [
                root.join(MARK),
                root.join(FILES[0]),
                root.join(FILES[1]),
                before.join(FILES[0]),
                before.join(FILES[1]),
                new(&root, "mine").join("files/a.txt"),
                new(&root, FILES[1]),
            ];
            let what = format!("{} at {stop}", files[held].display());
            // With 0 nobody else can even read it.
            let mut open = File::options();
            let Ok(holder) = open.read(true).share_mode(0).open(&files[held]) else {
                let _ = fs::remove_dir_all(&root);
                continue;
            };
            for _ in 0..2 {
                Store::open(&root, "1");
            }
            let store = Store::open(&root, "1");
            if !root.join(FILES[1]).exists() {
                let (_, held) = store.settings(Duration::ZERO);
                let (_, held_too) = settings(&root, Duration::ZERO);
                assert!(held && held_too, "{what}: not taken for the usual ones");
            }
            drop(holder);
            store.go_on();
            assert!(!store.go_on(), "{what}: it goes on by itself");
            let now = all(&root);
            let want = ["first", r#"{ "format": 1 }"#, "", "two"];
            assert!(now == old || now == want, "{what}: {now:?}");
            Store::open(&root, "1");
            assert!(
                !root.join(FOLDER).exists(),
                "{what}: nothing is left behind"
            );
            let _ = fs::remove_dir_all(&root);
        }
    }

    #[test]
    fn what_was_made_in_between_is_not_in_the_way() {
        for theirs in [false, true] {
            let (root, file) = folder("in-between");
            unpack(&root, &file).expect("unpacked");
            let begun = begin(&root, false).expect("begun");
            let before = root.join(&begun.before);
            disk::take(&root, &root.join("mine"), &before.join("mine")).expect("a move");
            fs::create_dir_all(root.join("mine")).expect("made");
            if theirs {
                put(&root, "mine/theirs.txt", "theirs");
            }
            Store::open(&root, "1");
            assert_eq!(text(&root, FILES[0]), "first");
            assert_eq!(text(&before, FILES[0]), "second");
            let theirs_now = if theirs { "theirs" } else { "" };
            assert_eq!(text(&before, "mine-2/theirs.txt"), theirs_now);
            let _ = fs::remove_dir_all(&root);
        }
    }

    #[test]
    fn a_backup_is_not_called_damaged_when_it_is_this_pc_that_cannot() {
        let (root, file) = folder("cannot");
        let old = all(&root);
        // Something here is in the way of what is written. A disk that is full stops it at the same place.
        let held = new(&root, FILES[0]);
        fs::create_dir_all(held.parent().expect("a folder")).expect("made");
        let holder = File::options()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(&held);
        let refused = unpack(&root, &file).map(|_| ()).expect_err("it is held");
        assert!(!matches!(refused, Refused::Unusable(_)), "{refused:?}");
        drop(holder);
        assert_eq!(all(&root), old);
        unpack(&root, &file).expect("nothing is in the way any more");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_zip_that_is_not_a_backup_is_not_unpacked() {
        let (root, _) = folder("planted");
        let old = all(&root);
        for name in ["begun", "new", "sidegrid-backups"] {
            let file = root.join("planted.zip");
            let mut zip = zip::ZipWriter::new(File::create(&file).expect("made"));
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file(format!("{name}/begun"), options)
                .expect("begun");
            io::Write::write_all(&mut zip, FIRST.as_bytes()).expect("written");
            zip.finish().expect("done");
            assert!(matches!(unpack(&root, &file), Err(Refused::Unusable(_))));
            assert!(!root.join(FOLDER).exists());
        }
        assert!(matches!(finish(&root, Duration::ZERO), Found::Nothing));
        assert_eq!(all(&root), old);
        let _ = fs::remove_dir_all(&root);
    }
}
