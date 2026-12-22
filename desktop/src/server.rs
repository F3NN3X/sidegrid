//! The server, seen from the app: it is started, watched, and started again when it is gone.
use crate::running::{self, MISSES};
use crate::{login, tray, windows};
use sidegrid_server::pc::{process::Process, session};
use sidegrid_server::run_file::{self, Run};
use sidegrid_server::{log, store};
use std::io::{self, BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::AppHandle;

/// No console, also not one that is hidden.
const DETACHED_PROCESS: u32 = 0x0000_0008;

/// How long it waits before the first start again, the second, and so on. The last one is for all that follow.
const WAITS: [Duration; 4] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(30),
];
/// Gone this often within this time, it says so in the tray.
const OFTEN: usize = 5;
const WITHIN: Duration = Duration::from_secs(120);
/// How often it is asked whether it still answers. One that hangs is there and shows nothing.
const BEAT: Duration = Duration::from_secs(10);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Default)]
struct Now {
    /// Set as soon as there is a process, also when it isn't listening yet.
    process: Option<Arc<Process>>,
    run: Option<Run>,
    /// The studio opens when the server is there, at this section when there is one.
    wanted: Option<Option<&'static str>>,
}

pub struct Keeper {
    root: PathBuf,
    pub dev: bool,
    now: Mutex<Now>,
    stopping: AtomicBool,
    /// Someone wants the studio: no reason to wait any longer.
    hurry: Sender<()>,
    hurried: Mutex<Receiver<()>>,
}

impl Keeper {
    pub fn new(root: PathBuf, dev: bool, wanted: bool) -> Self {
        let (hurry, hurried) = channel();
        Self {
            root,
            dev,
            now: Mutex::new(Now {
                wanted: wanted.then_some(None),
                ..Now::default()
            }),
            stopping: AtomicBool::new(false),
            hurry,
            hurried: Mutex::new(hurried),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Where the server is, when it is there.
    pub fn run(&self) -> Option<Run> {
        lock(&self.now).run.clone()
    }

    /// The same, and without it the studio opens as soon as it is there.
    pub fn run_or_want(&self, section: Option<&'static str>) -> Option<Run> {
        let mut now = lock(&self.now);
        if now.run.is_none() {
            now.wanted = Some(section);
            let _ = self.hurry.send(());
        }
        now.run.clone()
    }

    fn over(&self) -> bool {
        self.stopping.load(Ordering::SeqCst) || session::ending()
    }

    /// Keeps a server running until the app stops.
    pub fn keep(&self, app: &AppHandle) {
        let mut gone: Vec<Instant> = Vec::new();
        while !self.over() {
            let began = Instant::now();
            let there = self.join().map_or_else(|| self.start(), Ok);
            let wrong = match there {
                Ok((process, run)) => {
                    self.is_there(app, run.clone());
                    self.watch(app, &process, &run);
                    let mut now = lock(&self.now);
                    (now.run, now.process) = (None, None);
                    if began.elapsed() > WITHIN {
                        gone.clear();
                    }
                    None
                }
                Err(why) => Some(why),
            };
            if self.over() {
                return;
            }
            gone.push(Instant::now());
            let lately = gone.iter().filter(|t| t.elapsed() < WITHIN).count();
            let crashed = wrong.is_none();
            log::say(wrong.as_deref().unwrap_or("the server is gone"));
            let hurried = lock(&self.hurried);
            // What was asked before this is answered by the next start.
            while hurried.try_recv().is_ok() {}
            if crashed && !starts_again(&self.root) {
                tray::say(app, Some("the server stopped. Open starts it again."));
                let _ = hurried.recv();
                continue;
            }
            if let Some(why) = wrong {
                tray::say(app, Some(&why));
            } else if lately >= OFTEN {
                tray::say(app, Some("the server keeps stopping. Its log says why."));
            }
            let _ = hurried.recv_timeout(WAITS[gone.len().min(WAITS.len()) - 1]);
        }
    }

    fn is_there(&self, app: &AppHandle, run: Run) {
        let wanted = {
            let mut now = lock(&self.now);
            now.run = Some(run.clone());
            std::mem::take(&mut now.wanted)
        };
        tray::say(app, None);
        windows::server_is_there(app, &run);
        if let Some(section) = wanted {
            windows::open_studio(app, section);
        }
    }

    fn holds(&self, process: Process) -> Arc<Process> {
        let process = Arc::new(process);
        lock(&self.now).process = Some(Arc::clone(&process));
        process
    }

    /// What the server starts again when this app is gone.
    fn program(&self) -> Option<PathBuf> {
        std::env::current_exe().ok().filter(|_| !self.dev)
    }

    /// A server that is there already: this app was gone, and it went on.
    fn join(&self) -> Option<(Arc<Process>, Run)> {
        let (process, run) = running::join(&self.root, self.program().as_deref())?;
        Some((self.holds(process), run))
    }

    /// Comes back when the server is gone, by itself or because it no longer answered.
    fn watch(&self, app: &AppHandle, process: &Process, run: &Run) {
        let (mut misses, mut asked) = (0, Instant::now());
        let name = &app.package_info().name;
        login::follow(&self.root, name);
        while !process.ended_within(BEAT) {
            // The settings can be changed at any time, by the studio, a backup or by hand.
            login::follow(&self.root, name);
            // The PC slept in between, and everything is slow for a moment.
            let slept = asked.elapsed() > BEAT * 2;
            if running::answers(run) || slept || self.over() {
                misses = 0;
            } else {
                misses += 1;
            }
            asked = Instant::now();
            if misses >= MISSES {
                log::say("the server no longer answers, so it is ended");
                process.end();
            }
        }
    }

    /// Starts one and waits until it listens. When it doesn't, the last thing it said is why.
    fn start(&self) -> Result<(Arc<Process>, Run), String> {
        let cannot = |e: io::Error| format!("the server cannot be started: {e}");
        let mut command = Command::new(running::program().map_err(cannot)?);
        command
            .arg("--app")
            .arg(std::process::id().to_string())
            .creation_flags(DETACHED_PROCESS)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command.args(self.program());
        let mut child = command.spawn().map_err(cannot)?;
        let process = Process::open(child.id());
        let process = self.holds(process.ok_or("the server cannot be watched")?);
        if self.over() {
            process.end();
        }
        let said = child.stderr.take().map(|err| {
            std::thread::spawn(move || {
                let lines = BufReader::new(err).lines().map_while(Result::ok);
                lines.fold(String::new(), |_, line| {
                    if cfg!(debug_assertions) {
                        eprintln!("server: {line}");
                    }
                    line
                })
            })
        });
        let mut line = String::new();
        if let Some(out) = child.stdout.take() {
            let _ = BufReader::new(out).read_line(&mut line);
        }
        // In a folder that can't be written to, the line has all of it.
        let said_all = serde_json::from_str::<Run>(&line).ok();
        let written = || run_file::read(&self.root).filter(|run| run.pid == child.id());
        match said_all.or_else(written) {
            Some(run) if !line.is_empty() => Ok((process, run)),
            _ => {
                process.end();
                let said = said.and_then(|s| s.join().ok()).unwrap_or_default();
                Err(if said.is_empty() {
                    "the server ended before it was ready".into()
                } else {
                    said
                })
            }
        }
    }

    /// Asks the server to stop, and ends it when it doesn't.
    pub fn stop(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        let _ = self.hurry.send(());
        let (process, run) = {
            let now = lock(&self.now);
            (now.process.clone(), now.run.clone())
        };
        if let Some(process) = process {
            running::stop(&process, run.as_ref());
        }
    }
}

/// Whether the settings let the server be started again after a crash.
fn starts_again(root: &Path) -> bool {
    let (settings, _) = store::settings(root, Duration::ZERO);
    settings.network.and_then(|n| n.restart) != Some(false)
}
