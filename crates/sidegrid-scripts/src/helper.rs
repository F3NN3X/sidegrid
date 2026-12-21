//! The helper process, from the host's side: how to start it, and the messages to and from it.
use crate::Trouble;
use crate::job::Job;
use crate::launch::{self, Folder};
use crate::wire;
use serde_json::Value as Json;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::Duration;

/// How long a helper has to say it is ready. Only a PC with too much to do needs more than a moment.
const READY: Duration = Duration::from_secs(10);
/// A message is written in pieces of this many bytes. A helper that has read all of one leaves at most a piece that is not yet
/// counted as taken; where more than that waits, it has asked on without reading, and gets nothing more.
const PIECE: usize = 64 * 1024;
/// The processor time a helper may use while nothing is asked of it. It should use none.
const MOST_AT_REST: Duration = Duration::from_secs(1);

/// How to start the helper: a program and its arguments, and whose scripts it runs.
///
/// The program calls [`serve`](crate::serve) before anything else. It must not load user32.dll, itself or through another library,
/// because the helper may not use the desktop and does not start with it: `sidegrid` and `sidegrid-script-helper` are such
/// programs, and `sidegrid-server` is not, so the server starts `sidegrid-script-helper`.
#[derive(Debug, Clone)]
pub struct Helper {
    program: PathBuf,
    args: Vec<OsString>,
    container: Arc<Container>,
}

/// The name of the AppContainer, and whether it is only for as long as someone here may start a helper in it.
#[derive(Debug)]
struct Container {
    name: String,
    passing: bool,
}

impl Drop for Container {
    fn drop(&mut self) {
        if self.passing {
            // What cannot be removed now is found again by the next start, or by `remove_all_containers`.
            let _ = launch::remove_container(&self.name);
        }
    }
}

impl Helper {
    /// `name` is the package's id. Each name has an AppContainer of its own, and no helper reaches into another's, so two packages
    /// never share a name. It stays until [`remove_container`](crate::remove_container).
    pub fn new(
        name: impl Into<String>,
        program: impl Into<PathBuf>,
        args: impl IntoIterator<Item = impl Into<OsString>>,
    ) -> Self {
        Self {
            program: program.into(),
            args: args.into_iter().map(Into::into).collect(),
            container: Arc::new(Container {
                name: name.into(),
                passing: false,
            }),
        }
    }

    /// The running program itself, started with this first argument.
    pub fn this_program(name: impl Into<String>, argument: &str) -> std::io::Result<Self> {
        Ok(Self::new(name, std::env::current_exe()?, [argument]))
    }

    /// The AppContainer goes when the last clone of this does, and nothing of it stays on the PC. For a program that runs a script
    /// once, and not again and again. It is one of its own, so that going it takes nothing from another program that runs the same.
    pub fn passing(self) -> Self {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let number = MADE.fetch_add(1, Ordering::Relaxed);
        Self {
            container: Arc::new(Container {
                name: format!("{} {} {number}", self.container.name, std::process::id()),
                passing: true,
            }),
            ..self
        }
    }

    /// Starts one, shut in, and waits until it says it is ready. Nothing of a script is in it until then.
    pub(crate) fn start(&self, memory: usize) -> Result<Running, Trouble> {
        self.start_shut_in(memory).map_err(Trouble::NotShutIn)
    }

    fn start_shut_in(&self, memory: usize) -> Result<Running, String> {
        let text = |e: std::io::Error| e.to_string();
        let folder = Folder::make().map_err(text)?;
        let job = Job::new(memory).map_err(text)?;
        let name = &self.container.name;
        let launched =
            launch::start(name, &self.program, &self.args, folder.path(), &job).map_err(text)?;
        let running = Running::new(launched, job, folder);
        match running.messages.recv_timeout(READY) {
            Ok(Ok(message)) if message["ready"] == true => Ok(running),
            Ok(Ok(_)) => Err("it did not say it was ready".into()),
            Ok(Err(why)) => Err(format!("it {why}")),
            Err(RecvTimeoutError::Disconnected) => Err(format!("it {ENDED}")),
            Err(RecvTimeoutError::Timeout) => Err(format!(
                "it was not ready within {} seconds",
                READY.as_secs()
            )),
        }
    }
}

/// What the host holds of a running helper.
pub(crate) struct Running {
    process: Arc<launch::Process>,
    /// What is to be written to the helper. A thread of its own writes it, so a helper that does not read cannot hold the host.
    writer: Sender<String>,
    /// The bytes of it that the helper has not taken yet: never more than one message and a piece.
    waiting: Arc<AtomicUsize>,
    /// Whether it has been told something that it has not answered yet. It may say one thing then, and nothing otherwise.
    asked: Arc<AtomicBool>,
    pub messages: Receiver<Result<Json, String>>,
    /// The processor time it had used when it was last done.
    rested: Duration,
    job: Job,
    /// After the process, which stands in it.
    _folder: Folder,
}

impl Running {
    fn new(launched: launch::Launched, job: Job, folder: Folder) -> Self {
        let launch::Launched {
            mut stdin,
            stdout,
            process,
        } = launched;
        let process = Arc::new(process);
        // To begin with, it is to say that it is ready.
        let asked = Arc::new(AtomicBool::new(true));
        let waiting = Arc::new(AtomicUsize::new(0));
        let (sender, messages) = mpsc::sync_channel(1);
        let (its, may_speak) = (Arc::clone(&process), Arc::clone(&asked));
        std::thread::spawn(move || {
            let mut stdout = BufReader::new(stdout);
            loop {
                let next = next_message(&mut stdout, &may_speak);
                let over = next.is_err();
                if over {
                    its.kill();
                }
                if sender.send(next).is_err() || over {
                    return;
                }
            }
        });
        let (writer, to_write) = mpsc::channel::<String>();
        let unread = Arc::clone(&waiting);
        std::thread::spawn(move || {
            while let Ok(text) = to_write.recv() {
                for piece in text.as_bytes().chunks(PIECE) {
                    if stdin.write_all(piece).is_err() || stdin.flush().is_err() {
                        return;
                    }
                    unread.fetch_sub(piece.len(), Ordering::SeqCst);
                }
            }
        });
        Self {
            process,
            writer,
            waiting,
            asked,
            messages,
            rested: Duration::ZERO,
            job,
            _folder: folder,
        }
    }

    /// Has a message written, as `wire::line` made it. An error says why the helper has to go.
    pub fn send(&self, line: String) -> Result<(), &'static str> {
        if self.waiting.fetch_add(line.len(), Ordering::SeqCst) > PIECE {
            return Err("asked on without reading what it was sent");
        }
        self.asked.store(true, Ordering::SeqCst);
        self.writer
            .send(line)
            .map_err(|_| "ended before it could be told what to do")
    }

    /// The processor time it has used since it was started. None where that can't be told: only the clock counts then.
    pub fn used(&self) -> Option<Duration> {
        self.job.time_used().ok().filter(|_| cfg!(windows))
    }

    /// The helper is done with what it was asked: from now on it should use no processor time.
    pub fn rest(&mut self) {
        // When it cannot be read now it cannot be read at the next look either, and that ends the helper.
        self.rested = self.job.time_used().unwrap_or_default();
    }

    /// Whether the helper has kept quiet since it was done. An error says why it has to go.
    pub fn at_rest(&self) -> Result<(), String> {
        match self.messages.try_recv() {
            Err(TryRecvError::Empty) => {}
            Ok(Err(why)) => return Err(why),
            Ok(Ok(_)) => return Err(UNASKED.into()),
            Err(TryRecvError::Disconnected) => return Err(ENDED.into()),
        }
        let used = self
            .job
            .time_used()
            .map_err(|why| format!("could not be looked at ({why})"))?;
        if used.saturating_sub(self.rested) > MOST_AT_REST {
            return Err("went on working when nothing was asked of it".into());
        }
        Ok(())
    }
}

/// Why a helper is gone that the host did not end.
pub(crate) const ENDED: &str = "ended on its own";
const UNASKED: &str = "said something when nothing was asked of it";

/// The next message, if the helper may say one now. What it says unasked is not read at all, so none of it is held here.
fn next_message(from: &mut impl BufRead, asked: &AtomicBool) -> Result<Json, String> {
    let more = from.fill_buf().map_err(|e| e.to_string())?;
    if more.is_empty() {
        return Err(ENDED.into());
    }
    if !asked.swap(false, Ordering::SeqCst) {
        return Err(UNASKED.into());
    }
    match wire::read(from) {
        Ok(Some(message)) => Ok(message),
        Ok(None) => Err(ENDED.into()),
        Err(why) => Err(format!("sent something that cannot be read ({why})")),
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // The threads end with the pipes.
        self.process.kill();
    }
}
