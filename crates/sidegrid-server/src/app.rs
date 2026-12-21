//! The desktop app, seen from the server: when it is gone without having asked for a stop, it is started again.
use crate::log;
use crate::pc::{process::Process, session};
use crate::stop::Stop;
use std::io::{Error, ErrorKind};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// It is started again once in this time at most.
const BETWEEN: Duration = Duration::from_secs(60);
/// Windows can end the app first when the session ends, and tells the server a moment later.
const FIRST: Duration = Duration::from_millis(500);
/// With the app's file gone this long, it isn't coming back: it was taken off this PC.
const MISSING: Duration = Duration::from_secs(300);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct App {
    stop: Stop,
    /// What to start again. Without it the server stops when the app is gone: nobody would be left to stop it.
    program: Option<PathBuf>,
    followed: Mutex<Followed>,
}

#[derive(Default)]
struct Followed {
    /// Counts the apps, so one that was followed before is not missed.
    turn: u64,
    started: Option<Instant>,
}

/// Why an app is not followed.
pub enum Refused {
    /// It is no app of this PC.
    Unknown,
    /// It is another version, or lies in another place. This server makes room for its own.
    Other,
}

impl App {
    pub fn new(stop: Stop, program: Option<PathBuf>) -> Arc<Self> {
        Arc::new(Self {
            stop,
            program,
            followed: Mutex::default(),
        })
    }

    fn followed(&self) -> MutexGuard<'_, Followed> {
        self.followed.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Watches the app that started the server. None when it was gone before it could be looked at.
    pub fn follow_first(self: &Arc<Self>, process: Option<Process>) {
        let runs = |p: &Process| self.program.as_ref().is_none_or(|program| p.runs(program));
        self.watch(process.filter(runs), &mut self.followed());
    }

    /// From here on it is this process that is watched. It says which program it is and which version, and both are the ones this
    /// server belongs to.
    pub fn follow(
        self: &Arc<Self>,
        pid: u32,
        program: Option<&Path>,
        version: &str,
    ) -> Result<(), Refused> {
        let process = Process::open(pid).ok_or(Refused::Unknown)?;
        if program.is_some_and(|program| !process.runs(program)) {
            return Err(Refused::Unknown);
        }
        let ours = match (&self.program, program) {
            (Some(ours), Some(_)) => process.runs(ours),
            (None, None) => true,
            _ => false,
        };
        if !ours || version != env!("CARGO_PKG_VERSION") {
            return Err(Refused::Other);
        }
        self.watch(Some(process), &mut self.followed());
        Ok(())
    }

    fn watch(self: &Arc<Self>, process: Option<Process>, followed: &mut Followed) {
        followed.turn += 1;
        let (app, turn) = (Arc::clone(self), followed.turn);
        std::thread::spawn(move || {
            if let Some(process) = process {
                process.ended();
            }
            app.gone(turn);
        });
    }

    fn gone(self: &Arc<Self>, turn: u64) {
        let mut missing: Option<Instant> = None;
        loop {
            std::thread::sleep(FIRST);
            let mut followed = self.followed();
            if self.stop.begun() || session::ending() || followed.turn != turn {
                return;
            }
            let Some(program) = &self.program else {
                log::say("the app is gone, so the server stops too");
                self.stop.begin();
                return;
            };
            if missing.is_some_and(|m| m.elapsed() >= MISSING) {
                log::say("the app's file is gone, so the server stops too");
                self.stop.begin();
                return;
            }
            if !program.exists() {
                missing.get_or_insert_with(Instant::now);
                continue;
            }
            missing = None;
            if followed.started.is_some_and(|s| s.elapsed() < BETWEEN) {
                continue;
            }
            followed.started = Some(Instant::now());
            match start(program) {
                Ok(process) => {
                    log::say("the app was gone, and is started again");
                    self.watch(Some(process), &mut followed);
                    return;
                }
                Err(e) => log::say(&format!("the app cannot be started again: {e}")),
            }
        }
    }
}

fn start(program: &Path) -> Result<Process, Error> {
    let child = Command::new(program)
        .arg("--hidden")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // The child is held until it has been opened, so the number is still its own.
    Process::open(child.id()).ok_or_else(|| ErrorKind::NotFound.into())
}
