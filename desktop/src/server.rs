//! The server, seen from the app: it is started, watched, and started again when it is gone.
use crate::fault::{Fault, Kind};
use crate::rescue::{self, No, Rescue};
use crate::running::{self, MISSES};
use crate::{came, login, tray, windows};
use sidegrid_server::folder::{self, Taken};
use sidegrid_server::log;
use sidegrid_server::pc::{process::Process, session};
use sidegrid_server::run_file::{self, Run};
use sidegrid_server::store::{self, Refused, Store};
use std::io::{self, BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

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
/// How long one that says nothing more has to end.
const ENDS: Duration = Duration::from_secs(2);
/// How long it is waited for the folder, and how often it is looked.
const PATIENCE: Duration = Duration::from_secs(15);
const LOOK: Duration = Duration::from_millis(50);

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How often the server was gone, and whether that it is there says anything.
#[derive(Default)]
struct Ends {
    /// In a row, also when it didn't start at all.
    row: usize,
    /// When it was there and stopped.
    stops: Vec<Instant>,
    /// It keeps stopping. That is over when one stays, or when the user has it tried again.
    is_shaky: bool,
}

impl Ends {
    fn stopped(&mut self, now: Instant) {
        self.stops.retain(|stop| now.duration_since(*stop) < WITHIN);
        self.stops.push(now);
        self.is_shaky |= self.stops.len() >= OFTEN;
    }

    /// How long is waited before the next try.
    fn wait(&mut self) -> Duration {
        self.row += 1;
        WAITS[self.row.min(WAITS.len()) - 1]
    }

    /// The server has been there for so long. Whether it can be counted on.
    fn stays(&mut self, there: Duration) -> bool {
        if there >= WITHIN {
            *self = Self::default();
        }
        !self.is_shaky
    }
}

#[derive(Default)]
struct Now {
    /// Set as soon as there is a process, also when it isn't listening yet.
    process: Option<Arc<Process>>,
    run: Option<Run>,
    /// What opens when the server is there.
    wanted: Vec<Wanted>,
    /// The user has it started again, so that it is gone is no fault.
    again: bool,
    ends: Ends,
}

/// A window that was asked for before the server was there.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// At this section, when there is one.
    Studio(Option<&'static str>),
    Settings,
    Help,
}

impl Wanted {
    /// By the window's name. None for one that isn't about the server.
    pub fn of(label: &str) -> Option<Self> {
        match label {
            "studio" => Some(Self::Studio(None)),
            "settings" => Some(Self::Settings),
            "help" => Some(Self::Help),
            _ => None,
        }
    }
}

pub struct Keeper {
    root: PathBuf,
    pub dev: bool,
    now: Mutex<Now>,
    stopping: AtomicBool,
    /// Held while a server is started, and by who changes the files without one.
    turn: Mutex<()>,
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
                wanted: wanted.then_some(Wanted::Studio(None)).into_iter().collect(),
                ..Now::default()
            }),
            stopping: AtomicBool::new(false),
            turn: Mutex::default(),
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

    /// The same, after the server was asked to go to another port: it says so in its file, with a token that is new each time. Whether it is
    /// somewhere else now, or listens anew.
    pub fn look_again(&self) -> bool {
        let mut now = lock(&self.now);
        let written = run_file::read(&self.root);
        let (Some(run), Some(written)) = (&mut now.run, written) else {
            return false;
        };
        let is_other = written.port != run.port || written.token != run.token;
        let has_moved = written.pid == run.pid && is_other;
        if has_moved {
            *run = written;
        }
        has_moved
    }

    /// Has the server stop, and the loop that keeps it starts another one at once. One that hangs is ended. Without one it is tried now.
    pub fn again(&self) {
        self.look_again();
        let (process, run) = {
            let mut now = lock(&self.now);
            now.again = now.process.is_some();
            (now.process.clone(), now.run.clone())
        };
        match process {
            Some(process) => running::stop(&process, run.as_ref()),
            None => self.hurry(),
        }
    }

    /// The user wants it tried now, and what was before doesn't count.
    pub fn hurry(&self) {
        lock(&self.now).ends = Ends::default();
        let _ = self.hurry.send(());
    }

    /// The same, and without it this window opens as soon as it is there.
    pub fn run_or_want(&self, window: Wanted) -> Option<Run> {
        let run = self.run();
        if run.is_none() {
            self.want(window);
            self.hurry();
        }
        run
    }

    /// This window opens as soon as it can be shown.
    pub fn want(&self, window: Wanted) {
        let mut now = lock(&self.now);
        let is_studio = |one: &Wanted| matches!(one, Wanted::Studio(_));
        // The studio once, at the section that was asked for last.
        now.wanted
            .retain(|one| *one != window && !(is_studio(one) && is_studio(&window)));
        now.wanted.push(window);
    }

    pub fn want_nothing(&self) {
        lock(&self.now).wanted.clear();
    }

    pub fn is_wanted(&self) -> bool {
        !lock(&self.now).wanted.is_empty()
    }

    /// Does something with the files while no server has them. One that runs is stopped for it, and is started again after it.
    pub fn alone<T>(&self, work: impl FnOnce(&Store) -> Result<T, Refused>) -> Result<T, No> {
        let began = Instant::now();
        let _turn = loop {
            match self.turn.try_lock() {
                Ok(turn) => break turn,
                Err(TryLockError::Poisoned(turn)) => break turn.into_inner(),
                Err(TryLockError::WouldBlock) if began.elapsed() < PATIENCE => {
                    std::thread::sleep(LOOK);
                }
                Err(TryLockError::WouldBlock) => {
                    let say = "Server starting. Try again shortly.";
                    return Err(No::from(say.to_string()));
                }
            }
        };
        self.again_if_there();
        let began = Instant::now();
        let _held = loop {
            match folder::hold(&self.root) {
                Ok(held) => break held,
                Err(Taken::Running) if began.elapsed() < PATIENCE => std::thread::sleep(LOOK),
                Err(Taken::Running) => {
                    let say = "Another Sidegrid server is using this folder. Close it and retry.";
                    return Err(No::from(say.to_string()));
                }
                Err(Taken::Cannot(why)) => return Err(No::from(why)),
            }
        };
        let store = Store::open(&self.root, env!("CARGO_PKG_VERSION"));
        store.settle(|| {});
        work(&store).map_err(No::from)
    }

    fn again_if_there(&self) {
        if lock(&self.now).process.is_some() {
            self.again();
        }
    }

    fn over(&self) -> bool {
        self.stopping.load(Ordering::SeqCst) || session::ending()
    }

    /// Keeps a server running until the app stops.
    pub fn keep(&self, app: &AppHandle) {
        while !self.over() {
            let began = Instant::now();
            let there = {
                let _turn = lock(&self.turn);
                self.join().map_or_else(|| self.start(), Ok)
            };
            let wrong = match there {
                Ok((process, run)) => {
                    self.is_there(app, run);
                    self.watch(app, &process, began);
                    if self.let_go() && !self.over() {
                        log::say("the server is started again, as the user asked");
                        lock(&self.now).ends = Ends::default();
                        continue;
                    }
                    lock(&self.now).ends.stopped(Instant::now());
                    None
                }
                Err(why) => {
                    // The one that was started is gone too, and there is nothing to stop.
                    self.let_go();
                    Some(why)
                }
            };
            if self.over() {
                return;
            }
            let crashed = wrong.is_none();
            let words = wrong.as_ref().map(|wrong| wrong.say.as_str());
            log::say(words.unwrap_or("the server is gone"));
            let hurried = lock(&self.hurried);
            // What was asked before this is answered by the next start.
            while hurried.try_recv().is_ok() {}
            if crashed && !starts_again(&self.root) {
                let stopped = "the server stopped.";
                tray::say(app, Some(&format!("{stopped} Open starts it again.")));
                windows::say(app, Some(stopped));
                let _ = hurried.recv();
                continue;
            }
            let (is_shaky, wait) = {
                let ends = &mut lock(&self.now).ends;
                (ends.is_shaky, ends.wait())
            };
            let keeps = || Fault::new(Kind::Ends, "the server keeps stopping.");
            if let Some(fault) = wrong.or_else(|| is_shaky.then(keeps)) {
                tray::say(app, Some(&format!("{} Open shows what helps.", fault.say)));
                windows::say(app, Some(&fault.say));
                rescue::report(app, fault);
            }
            let _ = hurried.recv_timeout(wait);
        }
    }

    /// The server is gone. Whether the user asked for that.
    fn let_go(&self) -> bool {
        let mut now = lock(&self.now);
        (now.run, now.process) = (None, None);
        std::mem::take(&mut now.again)
    }

    fn is_there(&self, app: &AppHandle, run: Run) {
        lock(&self.now).run = Some(run.clone());
        tray::say(app, None);
        windows::say(app, None);
        windows::server_is_there(app, &run);
        self.arrive_unless_stuck(app, Duration::ZERO);
    }

    /// `there` is how long the server has been. While it keeps stopping what helps stays: it would go and come back each time.
    fn arrive_unless_stuck(&self, app: &AppHandle, there: Duration) {
        let stays = lock(&self.now).ends.stays(there);
        // What was wrong with the windows isn't right because the server is there.
        if stays && !app.state::<Rescue>().is_about_windows() {
            self.arrive(app);
        }
    }

    /// Opens what was wanted, and what helped until then goes.
    pub fn arrive(&self, app: &AppHandle) {
        app.state::<Rescue>().forget();
        // Not in the loop's own line: it would be held while they open.
        let wanted = std::mem::take(&mut lock(&self.now).wanted);
        for window in wanted {
            match window {
                Wanted::Studio(section) => windows::open_studio(app, section),
                Wanted::Settings => windows::open_settings(app.clone(), None),
                Wanted::Help => windows::help_again(app),
            }
        }
        rescue::over(app);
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
    fn watch(&self, app: &AppHandle, process: &Process, began: Instant) {
        let (mut misses, mut asked) = (0, Instant::now());
        let name = &app.package_info().name;
        login::follow(&self.root, name);
        windows::zoom(app);
        while !process.ended_within(BEAT) {
            // The settings can be changed at any time, by the studio, a backup or by hand.
            login::follow(&self.root, name);
            windows::zoom(app);
            windows::follow_server(app);
            // The PC slept in between, and everything is slow for a moment.
            let slept = asked.elapsed() > BEAT * 2;
            let run = self.run();
            if run.is_some_and(|run| running::answers(&run)) || slept || self.over() {
                misses = 0;
                self.arrive_unless_stuck(app, began.elapsed());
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
    fn start(&self) -> Result<(Arc<Process>, Run), Fault> {
        let cannot = |e: io::Error| {
            let say = if e.kind() == io::ErrorKind::NotFound {
                format!("the file {} is missing.", running::PROGRAM)
            } else {
                format!("the file {} cannot be started: {e}.", running::PROGRAM)
            };
            Fault::new(Kind::Missing, say)
        };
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
        let unwatched = || Fault::new(Kind::Ends, "the server cannot be watched.");
        let process = self.holds(process.ok_or_else(unwatched)?);
        if self.over() {
            process.end();
        }
        let said = child.stderr.take().map(|err| {
            std::thread::spawn(move || {
                let lines = BufReader::new(err).lines().map_while(Result::ok);
                lines.fold(String::new(), |last, line| {
                    if cfg!(debug_assertions) {
                        eprintln!("server: {line}");
                    }
                    if line.trim().is_empty() { last } else { line }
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
                let has_ended = process.ended_within(ENDS);
                let code = if has_ended { process.exit_code() } else { 0 };
                process.end();
                let said = said.and_then(|s| s.join().ok()).unwrap_or_default();
                let fault = Fault::ended(&self.root, code, said);
                Err(came::about_port(&self.root, fault))
            }
        }
    }

    /// Asks the server to stop, and ends it when it doesn't.
    pub fn stop(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        self.hurry();
        self.look_again();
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

#[test]
fn a_server_that_keeps_stopping_counts_as_that_until_one_stays() {
    let (began, second) = (Instant::now(), Duration::from_secs(1));
    let mut ends = Ends::default();
    // Each lives 12 s, and then it is waited.
    let mut now = began;
    let mut stays = Vec::new();
    for _ in 0..12 {
        now += 12 * second;
        stays.push(ends.stays(10 * second));
        ends.stopped(now);
        now += ends.wait();
    }
    assert_eq!(stays, [[true; 5].as_slice(), &[false; 7]].concat());
    assert!(ends.stays(WITHIN) && ends.stays(second));
    // It starts from the first again.
    assert_eq!(ends.wait(), WAITS[0]);
}
