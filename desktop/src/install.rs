//! Puts another version in the place of this one. The app can't do that itself: it has to be gone for it. So a copy of it stays behind,
//! runs the installer, and starts whatever is there then. When the installer fails or is closed, the programs that were there go back
//! first. When the PC goes off meanwhile, half of each version can be there: then it is done again at the next start.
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
const AGAIN: Duration = Duration::from_millis(500);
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
    /// Only the copy knows it, once the installer has ended. Without it nobody can say which version is there.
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

/// Takes away what an update left, and with `all` the installers too. Only when none is halfway.
pub fn clean(root: &Path, all: bool) {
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
        kept: false,
    };
    write_note(root, &note)?;
    start_copy(root).inspect_err(|_| forget_note(root))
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
    if shows && note.windows.is_empty() {
        note.windows.push(("studio".to_string(), None));
        let _ = write_note(root, &note);
    }
    drop(turn);
    let Err(e) = start_copy(root) else {
        return true;
    };
    log::say(&format!("the update can't go on: {e}"));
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
    let Some(mut note) = note(root) else {
        return ExitCode::from(2);
    };
    if let Some(app) = app.and_then(Process::open) {
        app.ended_within(GOES);
    }
    if note.end.is_none() {
        next_time(root, name, true);
        let before = folder(root).join(BEFORE);
        let done = install(root, &before, &mut note);
        if let Err(why) = &done {
            log::say(why.as_deref().unwrap_or("the installer didn't finish"));
            if note.kept
                && let Err(e) = put_back(&note, &before)
            {
                log::say(&format!("the programs from before aren't all back: {e}"));
            }
        }
        note.end = Some(if done.is_ok() {
            End::Finished
        } else {
            End::Failed
        });
        note.why = done.err().flatten();
        if let Err(e) = write_note(root, &note) {
            log::say(&format!("how the update went can't be written down: {e}"));
            // Without an end it would be gone on with at each start.
            forget_note(root);
        }
        next_time(root, name, false);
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
fn install(root: &Path, before: &Path, note: &mut Note) -> Result<(), Option<String>> {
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
        write_note(root, note).map_err(words)?;
    }
    // Open until it has ended, so what was looked at is what is run.
    let _open = releases::open_later(&note.installer, note.said.clone()).map_err(|why| {
        Some(format!(
            "Update verification failed. Download the update again. Details: {why}"
        ))
    })?;
    let mut installer = Command::new(&note.installer);
    installer.args(["/P", "/UPDATE"]).stdin(Stdio::null());
    let ended = installer.status().map_err(words)?;
    if !ended.success() {
        log::say(&format!("the installer ended with {ended}"));
        return Err(None);
    }
    let home = home(note);
    for program in programs(home).map_err(words)? {
        flush(&home.join(program)).map_err(words)?;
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
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut tries = 0;
    loop {
        match fs::copy(from, to).and_then(|_| flush(to)) {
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

fn put_back(note: &Note, before: &Path) -> io::Result<()> {
    let mut result = Ok(());
    for program in programs(before)? {
        let (old, own) = (before.join(&program), home(note).join(&program));
        let is_same = fs::read(&own).ok() == Some(fs::read(&old)?);
        if !is_same {
            // Each of them, also when one can't be.
            result = result.and(copy(&old, &own));
        }
    }
    result
}
