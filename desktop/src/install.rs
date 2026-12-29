//! Puts another version in the place of this one. The app can't do that itself: it has to be gone for it. So a copy of it stays behind,
//! runs the installer, and starts whatever is there then. When the installer fails or is closed, the programs that were there go back
//! first. When the PC goes off meanwhile, half of each version can be there: then it is done again at the next start.
use crate::one::Only;
use crate::registry::{self, Text};
use crate::{HIDDEN, UPDATED, releases, terminal};
use serde::{Deserialize, Serialize};
use sidegrid_server::log;
use sidegrid_server::pc::process::Process;
use sidegrid_server::store::disk;
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

/// What the copy is started with, before the number of the app's process.
pub const INSTALL: &str = "--install";
/// Safe to delete.
const FOLDER: &str = "cache/updates";
const COPY: &str = "sidegrid-update.exe";
const BEFORE: &str = "before";
const NOTE: &str = "update.json";
/// What the note is called while an installer that was started by hand is at work. It has the file open for that long.
const ASIDE: &str = "update.by-hand.json";
/// The copy that is at it has this file open.
const TURN: &str = "turn";
/// What Windows starts once when the user signs in the next time, and forgets.
const NEXT_TIME: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
/// So often the installer is run when it was cut off. After that the version before comes back.
const TIMES: u32 = 3;
/// The app saves, and its server stops. After that the installer has it quit.
const GOES: Duration = Duration::from_secs(60);
/// A virus scanner can hold a file for a moment.
const TRIES: u32 = 20;
const AGAIN: Duration = Duration::from_millis(if cfg!(test) { 5 } else { 500 });
/// How often another copy is waited for. One that is at it takes longer than that.
const TURNS: u32 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum End {
    Finished,
    Failed,
}

/// What is still to know after an update, or to go on with it.
#[derive(Clone, Serialize, Deserialize)]
pub struct Note {
    pub from: String,
    pub to: String,
    /// The windows that were open, with where the user was in each.
    pub windows: Vec<(String, Option<String>)>,
    /// Only the copy knows it, once the installer has ended. Without it nobody can say which version is there. It also stays open while the
    /// programs from before can't all be put back.
    pub end: Option<End>,
    /// Why the installer didn't even start.
    pub why: Option<String>,
    /// Where the app is, and its name there.
    app: PathBuf,
    installer: PathBuf,
    /// What the address said of the version: the signature is looked at each time before the installer is run.
    said: serde_json::Value,
    /// How often the installer was run.
    times: u32,
    /// The programs from before are all in `BEFORE`.
    kept: bool,
}

pub fn folder(root: &Path) -> PathBuf {
    root.join(FOLDER)
}

pub fn note(root: &Path) -> Option<Note> {
    let json = fs::read(folder(root).join(NOTE)).ok()?;
    serde_json::from_slice(&json).ok()
}

pub fn write_note(root: &Path, note: &Note) -> io::Result<()> {
    let json = serde_json::to_vec(note).map_err(io::Error::other)?;
    disk::write(root, &folder(root).join(NOTE), &json)
}

pub fn forget_note(root: &Path) {
    let _ = fs::remove_file(folder(root).join(NOTE));
}

/// An installer that was started by hand puts the note aside, and deletes it when all of its files are there (installer.nsh). One that was
/// closed or cut off before that can have left half of a version, so what was still to be done is done after all.
fn bring_back(root: &Path) {
    let (aside, own) = (folder(root).join(ASIDE), folder(root).join(NOTE));
    if own.exists() {
        let _ = fs::remove_file(aside);
    } else {
        let _ = fs::rename(aside, own);
    }
}

/// Takes away what an update left, and with `all` the installers too. Nothing while one is halfway: it is needed at the next start.
pub fn clean(root: &Path, all: bool) {
    if note(root).is_some_and(|note| note.end.is_none()) {
        return;
    }
    for entry in fs::read_dir(folder(root)).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            let _ = fs::remove_dir_all(&path);
        } else if path.ends_with(COPY) || (all && !path.ends_with(NOTE)) {
            let _ = fs::remove_file(&path);
        }
    }
}

/// Starts the copy. It waits until this app is gone.
pub fn begin(
    root: &Path,
    installer: &Path,
    (from, to): (&str, &str),
    said: serde_json::Value,
    windows: Vec<(String, Option<String>)>,
) -> io::Result<()> {
    let app = std::env::current_exe()?;
    copy(&app, &folder(root).join(COPY))?;
    // What is here now can be half of each version, when the programs from before couldn't all be put back.
    let earlier = note(root).filter(|had| had.end.is_none());
    let kept = earlier.as_ref().is_some_and(|had| had.kept);
    let note = Note {
        from: from.to_string(),
        to: to.to_string(),
        windows,
        end: None,
        why: None,
        app,
        installer: installer.to_path_buf(),
        said,
        times: 0,
        kept,
    };
    write_note(root, &note)?;
    start_copy(root).inspect_err(|_| {
        // The putting back is still to be done.
        let is_back = earlier.is_some_and(|earlier| write_note(root, &earlier).is_ok());
        if !is_back {
            forget_note(root);
        }
    })
}

fn start_copy(root: &Path) -> io::Result<()> {
    let started = Command::new(folder(root).join(COPY))
        .args([INSTALL, &std::process::id().to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    started.map(drop)
}

/// Whoever has it is the only one who installs. It is given back when the process ends, however that happens.
fn turn(root: &Path) -> Option<File> {
    let mut open = File::options();
    open.create(true).write(true).truncate(false).share_mode(0);
    open.open(folder(root).join(TURN)).ok()
}

/// Whether an update is halfway: then the app that starts has to go, and is started again when it is done. The copy is at it, or goes on
/// with it now. `shows`: the user wants to see something.
pub fn is_halfway(root: &Path, shows: bool) -> bool {
    let is_open = |note: &Note| note.end.is_none();
    bring_back(root);
    if note(root).filter(is_open).is_none() {
        return false;
    }
    let Some(turn) = turn(root) else {
        return true;
    };
    // The copy can have ended just now.
    let Some(mut note) = note(root).filter(is_open) else {
        return false;
    };
    // Only the putting back is left, and that waits until the app is gone.
    if note.times >= TIMES && Only::is_there(root) {
        return false;
    }
    if shows && note.windows.is_empty() {
        note.windows.push(("studio".to_string(), None));
        let _ = write_note(root, &note);
    }
    drop(turn);
    // A virus scanner can have taken the copy away.
    let is_gone = |e: &io::Error| e.kind() == ErrorKind::NotFound;
    let started = start_copy(root).or_else(|e| match is_gone(&e) {
        true => copy(&note.app, &folder(root).join(COPY)).and_then(|()| start_copy(root)),
        false => Err(e),
    });
    let Err(e) = started else {
        return true;
    };
    log::say(&format!("the update can't go on: {e}"));
    // What is left to put back is tried at the next start.
    if note.times >= TIMES {
        return false;
    }
    note.end = Some(End::Failed);
    note.why = Some(format!("it was cut off, and can't go on: {e}"));
    let _ = write_note(root, &note);
    false
}

/// What the copy does.
pub fn run(root: &Path, name: &str, app: Option<u32>) -> ExitCode {
    log::open(root, "update");
    let mut tries = 0;
    let turn = loop {
        match turn(root) {
            Some(turn) => break turn,
            // Another copy is at it.
            None if tries == TURNS => return ExitCode::SUCCESS,
            None => std::thread::sleep(AGAIN),
        }
        tries += 1;
    };
    bring_back(root);
    let Some(mut note) = note(root) else {
        return ExitCode::from(2);
    };
    if let Some(app) = app.and_then(Process::open) {
        app.ended_within(GOES);
    }
    if note.end.is_none() {
        next_time(root, name, true);
        // Open until the installer has ended, so what was looked at is what is run.
        let signed = |note: &Note| releases::open_later(&note.installer, note.said.clone());
        if !update(root, &mut note, signed) {
            return ExitCode::SUCCESS;
        }
        if note.end.is_some() {
            next_time(root, name, false);
        }
    }
    drop(turn);
    // Its windows are in the note.
    let mut app = Command::new(&note.app);
    app.args([HIDDEN, UPDATED]).stdin(Stdio::null());
    if let Some(folder) = note.app.parent() {
        app.current_dir(folder);
    }
    match app.spawn() {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            log::say(&format!("Sidegrid can't be started: {e}"));
            ExitCode::FAILURE
        }
    }
}

/// Runs the installer once, or puts back what was there, and writes down how it went. `open` looks at the installer first. When not all
/// can be put back, there is no end yet, and each start tries that once more. False when somebody installed one by hand meanwhile: then
/// all of this is over.
fn update(root: &Path, note: &mut Note, open: impl Fn(&Note) -> Result<File, String>) -> bool {
    let is_over = || {
        let is_over = is_taken_away(root);
        if is_over {
            log::say("another version was installed meanwhile");
        }
        is_over
    };
    // While this waited for the app to go. The note isn't written again then.
    if is_over() {
        return false;
    }
    let before = folder(root).join(BEFORE);
    let done = install(root, &before, note, open);
    let mut is_back = true;
    if let Err(why) = &done {
        log::say(why.as_deref().unwrap_or("the installer didn't finish"));
        if note.kept
            && let Err(e) = put_back(root, note, &before)
        {
            log::say(&format!("the programs from before aren't all back: {e}"));
            // Without the folder there is nothing to try again with.
            is_back = !before.is_dir();
        }
    }
    if is_over() {
        return false;
    }
    (note.end, note.why) = match done {
        Ok(()) => (Some(End::Finished), None),
        // The first time knows why.
        Err(why) => (is_back.then_some(End::Failed), why.or(note.why.take())),
    };
    if note.end.is_none() {
        note.times = TIMES;
    }
    if let Err(e) = write_note(root, note) {
        log::say(&format!("how the update went can't be written down: {e}"));
        // Without an end it would be gone on with at each start.
        if note.end.is_some() {
            forget_note(root);
        }
    }
    true
}

/// An installer that is run by hand takes the note away, or puts it aside (installer.nsh).
fn is_taken_away(root: &Path) -> bool {
    matches!(folder(root).join(NOTE).try_exists(), Ok(false))
}

/// The installer empties the app's own file before it writes it. When the PC goes off then, nobody can start the app, so Windows starts the
/// copy. `name` is the program's.
fn next_time(root: &Path, name: &str, on: bool) {
    // On a folder of its own it is a try, and Windows would start it on the real one.
    if std::env::var_os("SIDEGRID_DATA_DIR").is_some() {
        return;
    }
    let copy = folder(root).join(COPY);
    let line = Text::plain(&format!("\"{}\" {INSTALL}", copy.display()));
    let done = registry::write(NEXT_TIME, name, on.then_some(&line));
    if let Err(e) = done.or_else(|e| match e.kind() {
        // Windows takes it out itself.
        ErrorKind::NotFound if !on => Ok(()),
        _ => Err(e),
    }) {
        log::say(&format!(
            "what is started the next time can't be changed: {e}"
        ));
    }
}

/// An error without words is one of the installer itself: it was closed, or it failed and said so.
fn install(
    root: &Path,
    before: &Path,
    note: &mut Note,
    open: impl Fn(&Note) -> Result<File, String>,
) -> Result<(), Option<String>> {
    let words = |e: io::Error| Some(e.to_string());
    if note.times >= TIMES {
        log::say("it was cut off too often");
        return Err(None);
    }
    note.times += 1;
    write_note(root, note).map_err(words)?;
    // Only from before the first time: after that it can be half of each.
    if !note.kept {
        keep(note, before).map_err(words)?;
        note.kept = true;
        if is_taken_away(root) {
            return Err(None);
        }
        write_note(root, note).map_err(words)?;
    }
    let _open = open(note).map_err(|why| {
        Some(format!(
            "Update verification failed. Download the update again. Details: {why}"
        ))
    })?;
    if is_taken_away(root) {
        return Err(None);
    }
    let mut installer = Command::new(&note.installer);
    installer.args(["/P", "/UPDATE"]).stdin(Stdio::null());
    let ended = installer.status().map_err(words)?;
    if !ended.success() {
        log::say(&format!("the installer ended with {ended}"));
        return Err(None);
    }
    let home = home(note);
    // They are there. One that runs already, or that a virus scanner holds, is no reason to undo it.
    for program in programs(home).unwrap_or_default() {
        if let Err(e) = patiently(|| flush(&home.join(&program))) {
            log::say(&format!("{} is held: {e}", program.display()));
        }
    }
    Ok(())
}

fn home(note: &Note) -> &Path {
    note.app.parent().unwrap_or(Path::new(""))
}

/// The programs of a version, as they are called from its folder.
fn programs(home: &Path) -> io::Result<Vec<PathBuf>> {
    let mut all = Vec::new();
    for within in ["", terminal::FOLDER] {
        let entries = match fs::read_dir(home.join(within)) {
            Err(e) if e.kind() == ErrorKind::NotFound && !within.is_empty() => continue,
            entries => entries?,
        };
        for entry in entries {
            let program = Path::new(within).join(entry?.file_name());
            if program.extension().is_some_and(|e| e == "exe") {
                all.push(program);
            }
        }
    }
    Ok(all)
}

/// All the way on the disk.
fn flush(file: &Path) -> io::Result<()> {
    File::options().write(true).open(file)?.sync_all()
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    copy_unless(from, to, || false)
}

/// `is_over` is asked before each try.
fn copy_unless(from: &Path, to: &Path, is_over: impl Fn() -> bool) -> io::Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    patiently(|| {
        if is_over() {
            return Ok(());
        }
        fs::copy(from, to).and_then(|_| flush(to))
    })
}

/// Tries it again while a file is held.
fn patiently(work: impl Fn() -> io::Result<()>) -> io::Result<()> {
    let mut tries = 0;
    loop {
        match work() {
            Err(e) if tries == TRIES => return Err(e),
            Err(_) => std::thread::sleep(AGAIN),
            Ok(()) => return Ok(()),
        }
        tries += 1;
    }
}

fn keep(note: &Note, before: &Path) -> io::Result<()> {
    let _ = fs::remove_dir_all(before);
    fs::create_dir_all(before)?;
    let home = home(note);
    for program in programs(home)? {
        copy(&home.join(&program), &before.join(&program))?;
    }
    Ok(())
}

fn put_back(root: &Path, note: &Note, before: &Path) -> io::Result<()> {
    let mut result = Ok(());
    for program in programs(before)? {
        let (old, own) = (before.join(&program), home(note).join(&program));
        // One that can't be read now is copied, which waits for it.
        let is_same = fs::read(&old).is_ok_and(|old| fs::read(&own).is_ok_and(|own| own == old));
        if !is_same {
            // Each of them, also when one can't be.
            result = result.and(copy_unless(&old, &own, || is_taken_away(root)));
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    const PROGRAMS: [&str; 3] = ["app.exe", "server.exe", "cli/tool.exe"];

    /// A data folder, and a program folder with the old version in it. An installer is some lines of the command line, run in that folder.
    struct Pc(PathBuf);

    impl Pc {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir()
                .join(format!("sidegrid-install-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("app/cli")).expect("made");
            fs::create_dir_all(folder(&root)).expect("made");
            let pc = Self(root);
            for program in PROGRAMS {
                fs::write(pc.at(program), "old").expect("written");
            }
            let note = Note {
                from: "1".into(),
                to: "2".into(),
                windows: Vec::new(),
                end: None,
                why: None,
                app: pc.at("app.exe"),
                installer: pc.0.join("installer.cmd"),
                said: serde_json::Value::Null,
                times: 0,
                kept: false,
            };
            write_note(&pc.0, &note).expect("written");
            pc
        }

        fn at(&self, program: &str) -> PathBuf {
            self.0.join("app").join(program)
        }

        /// What each program is now.
        fn has(&self) -> [String; 3] {
            PROGRAMS.map(|program| {
                let text = fs::read_to_string(self.at(program)).unwrap_or_default();
                text.trim().to_string()
            })
        }

        fn note(&self) -> Note {
            note(&self.0).expect("a note")
        }

        /// As the copy does it when it starts, from what is written down. Each line of the installer ends well or not by itself.
        fn updates(&self, installer: &[&str]) -> Note {
            let folder = format!("@cd /d \"{}\"", self.0.join("app").display());
            let lines = [&[folder.as_str()], installer].concat().join("\r\n");
            let mut note = self.note();
            fs::write(&note.installer, lines).expect("written");
            update(&self.0, &mut note, |note| {
                File::open(&note.installer).map_err(|e| e.to_string())
            });
            self.note()
        }

        /// The PC goes off while the installer writes: nothing after that is done, and half of each version is there.
        fn goes_off(&self) {
            let mut note = self.note();
            let off = catch_unwind(AssertUnwindSafe(|| {
                update(&self.0, &mut note, |_| {
                    fs::write(self.at("app.exe"), "").expect("written");
                    fs::write(self.at("server.exe"), "new").expect("written");
                    panic!("off")
                });
            }));
            assert!(off.is_err() && self.note().end.is_none());
        }
    }

    impl Drop for Pc {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Open as a virus scanner has it, or Windows a program that runs: others may read it and not write.
    fn hold(file: &Path) -> File {
        const READ: u32 = 1;
        let mut open = File::options();
        open.read(true).share_mode(READ);
        open.open(file).expect("held")
    }

    const ALL: [&str; 3] = [
        "@echo new>app.exe",
        "@echo new>server.exe",
        "@echo new>cli\\tool.exe",
    ];

    #[test]
    fn an_installer_that_is_closed_halfway_leaves_the_version_from_before() {
        let pc = Pc::new("closed");
        let note = pc.updates(&[ALL[0], "@del server.exe", "@rmdir /s /q cli", "@exit /b 1"]);
        assert!(note.end == Some(End::Failed) && note.why.is_none());
        assert_eq!(pc.has(), ["old"; 3]);
    }

    #[test]
    fn an_update_that_was_cut_off_goes_on_and_not_for_ever() {
        let pc = Pc::new("off");
        pc.goes_off();
        assert!(pc.updates(&ALL).end == Some(End::Finished));
        assert_eq!(pc.has(), ["new"; 3]);

        let pc = Pc::new("off-again");
        (0..TIMES).for_each(|_| pc.goes_off());
        assert!(pc.updates(&ALL).end == Some(End::Failed));
        // What was kept is from before the first time.
        assert_eq!(pc.has(), ["old"; 3]);
    }

    #[test]
    fn a_program_that_is_held_after_the_installer_undoes_nothing() {
        let pc = Pc::new("held");
        let tool = pc.at("cli/tool.exe");
        fs::write(&tool, "new").expect("written");
        let held = hold(&tool);
        let note = pc.updates(&ALL[..2]);
        drop(held);
        assert!(note.end == Some(End::Finished), "{:?}", note.why);
        assert_eq!(pc.has(), ["new"; 3]);
    }

    #[test]
    fn what_cannot_be_put_back_is_put_back_at_a_later_start() {
        let pc = Pc::new("later");
        pc.goes_off();
        let held = hold(&pc.at("app.exe"));
        // Twice, and nothing of it is taken away in between.
        for _ in 0..2 {
            assert!(pc.updates(&["@exit /b 1"]).end.is_none());
            clean(&pc.0, true);
            // Without the copy it can't be done now, and stays to be done.
            assert!(!is_halfway(&pc.0, false) && pc.note().end.is_none());
        }
        drop(held);
        // The installer isn't run any more.
        assert!(pc.updates(&ALL).end == Some(End::Failed));
        assert_eq!(pc.has(), ["old"; 3]);
        clean(&pc.0, true);
        assert!(!folder(&pc.0).join(BEFORE).exists());
    }

    #[test]
    fn a_version_that_is_installed_by_hand_meanwhile_stays() {
        let pc = Pc::new("by-hand");
        pc.goes_off();
        let by_hand = |_: &Note| {
            forget_note(&pc.0);
            for program in PROGRAMS {
                fs::write(pc.at(program), "newer").expect("written");
            }
            Err("cut off".to_string())
        };
        assert!(!update(&pc.0, &mut pc.note(), by_hand));
        assert_eq!(pc.has(), ["newer"; 3]);
        assert!(note(&pc.0).is_none());
    }

    #[test]
    fn an_update_that_waits_while_one_is_installed_by_hand_does_not_follow_it() {
        let pc = Pc::new("waits");
        let mut note = pc.note();
        fs::rename(folder(&pc.0).join(NOTE), folder(&pc.0).join(ASIDE)).expect("aside");
        let runs = |_: &Note| -> Result<File, String> { panic!("it was run") };
        assert!(!update(&pc.0, &mut note, runs));
        assert!(!folder(&pc.0).join(NOTE).exists());
    }

    #[test]
    fn what_was_to_be_put_back_still_is_when_one_by_hand_is_closed_halfway() {
        let pc = Pc::new("aside");
        (0..TIMES).for_each(|_| pc.goes_off());
        let [own, aside] = [NOTE, ASIDE].map(|name| folder(&pc.0).join(name));
        fs::rename(&own, &aside).expect("aside");
        // As long as it is at work nothing is put in its way.
        let held = hold(&aside);
        assert!(!is_halfway(&pc.0, false) && !own.exists());
        drop(held);
        is_halfway(&pc.0, false);
        assert!(pc.updates(&ALL).end == Some(End::Failed));
        assert_eq!(pc.has(), ["old"; 3]);
    }

    #[test]
    fn a_copy_that_is_gone_is_made_again() {
        let pc = Pc::new("copy");
        pc.goes_off();
        fs::write(pc.at("app.exe"), "old").expect("written");
        let copy = folder(&pc.0).join(COPY);
        assert!(!copy.exists());
        // What is in it here can't be started.
        is_halfway(&pc.0, false);
        assert_eq!(fs::read_to_string(copy).expect("made again"), "old");
    }

    #[test]
    fn one_that_cannot_be_put_back_keeps_no_other_from_it() {
        let pc = Pc::new("back");
        pc.goes_off();
        let before = folder(&pc.0).join(BEFORE);
        // Its copy can't even be read.
        let mut nobody = File::options();
        let nobody = nobody.read(true).share_mode(0).open(before.join("app.exe"));
        assert!(put_back(&pc.0, &pc.note(), &before).is_err());
        assert_eq!(pc.has(), ["", "old", "old"]);
        drop(nobody.expect("held"));
        fs::write(pc.at("server.exe"), "new").expect("written");
        let held = hold(&pc.at("app.exe"));
        assert!(put_back(&pc.0, &pc.note(), &before).is_err());
        assert_eq!(pc.has(), ["", "old", "old"]);
        drop(held);
        put_back(&pc.0, &pc.note(), &before).expect("all of them");
        assert_eq!(pc.has(), ["old"; 3]);
    }
}
