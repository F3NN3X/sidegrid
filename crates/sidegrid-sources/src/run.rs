//! Runs a source, and runs it again when it ends. Each source has a task of its own, so none can hold up another.
use crate::host::{Context, Host, Source};
use crate::reading::{Asked, Command, Found, State, Stop, Went};
use crate::wake::Wakes;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::Instant;

/// How long to wait before starting again, after the first, second, third and every later end.
const AFTER: [Duration; 4] = [
    Duration::from_secs(1),
    Duration::from_secs(5),
    Duration::from_secs(30),
    Duration::from_secs(60),
];
/// A run that lasted this long was a good one: the next end starts from the first wait again.
const GOOD_RUN: Duration = Duration::from_secs(60);

/// A source that is running.
pub struct Running {
    stop: watch::Sender<bool>,
    commands: Asks,
    task: JoinHandle<()>,
}

/// Starts a source. It says `waiting` until its first reading.
pub fn start(source: Arc<dyn Source>, host: Arc<dyn Host>) -> Running {
    let (stop, stopped) = watch::channel(false);
    let (commands, asked) = mpsc::channel(16);
    let (answers, reached) = (source.answers(), source.clone());
    let context = Arc::new(Context::new(source.as_ref(), host, stopped, asked));
    let task = tokio::spawn(keep_running(source, context));
    Running {
        stop,
        commands: Asks {
            commands,
            answers,
            source: reached,
        },
        task,
    }
}

/// The way to ask a running source for something, for whoever doesn't hold it.
#[derive(Clone)]
pub struct Asks {
    commands: mpsc::Sender<Asked>,
    answers: bool,
    source: Arc<dyn Source>,
}

impl Asks {
    /// Whether the source did it already, without its run: see [`Source::at_once`].
    pub fn at_once(&self, command: &Command) -> bool {
        self.source.at_once(command)
    }

    /// Whether its last reading says nothing about what it can do: see [`Source::does_unread`].
    pub fn does_unread(&self) -> bool {
        self.source.does_unread()
    }

    /// False when the source does not take it: it ended, or has too much to do.
    pub fn command(&self, command: Command) -> bool {
        self.commands.try_send(command.into()).is_ok()
    }

    /// The same, and how to hear how it went, from a source that says so. None when the source does not take it.
    pub fn ask(&self, command: Command) -> Option<Option<oneshot::Receiver<Went>>> {
        self.ask_for(command, Found::default())
    }

    /// The same, for a command that brings something back: it is in `found` once it is done.
    pub fn ask_for(
        &self,
        command: Command,
        found: Found,
    ) -> Option<Option<oneshot::Receiver<Went>>> {
        if !self.answers {
            return self.command(command).then_some(None);
        }
        let (went, hears) = oneshot::channel();
        let asked = Asked {
            went: Some(went),
            found,
            ..command.into()
        };
        self.commands.try_send(asked).ok()?;
        Some(Some(hears))
    }
}

impl Running {
    pub fn asks(&self) -> Asks {
        self.commands.clone()
    }

    /// Gives the source something to do. False when it does not take it: it ended, or has too much to do.
    pub fn command(&self, command: Command) -> bool {
        self.commands.command(command)
    }

    pub async fn stop(self) {
        let _ = self.stop.send(true);
        let _ = self.task.await;
    }
}

async fn keep_running(source: Arc<dyn Source>, context: Arc<Context>) {
    let mut ends = 0;
    let mut wakes = Wakes::default();
    while !context.stopping() {
        context.state(State::Waiting);
        let (started, last) = (Instant::now(), source.last());
        let mut task = {
            let (source, context) = (source.clone(), context.clone());
            tokio::spawn(async move { source.run(&context).await })
        };
        let ended = tokio::select! {
            joined = &mut task => joined,
            () = context.stopped() => {
                let _ = tokio::time::timeout(last, &mut task).await;
                task.abort();
                return;
            }
        };
        let why = match ended {
            Ok(Ok(())) if context.stopping() => return,
            Ok(Ok(())) => Stop::new("ended", "It stopped by itself."),
            Ok(Err(stop)) => stop,
            Err(error) if error.is_panic() => Stop::new("crashed", "Source crashed. Restarting…"),
            Err(_) => return,
        };
        context.log(&format!("stopped, {}: {}", why.code, why.say));
        context.state(State::Stopped {
            code: why.code.to_string(),
            say: why.say,
        });
        if started.elapsed() >= GOOD_RUN {
            ends = 0;
        }
        tokio::select! {
            goes_on = context.pause(AFTER[ends.min(AFTER.len() - 1)]) => if !goes_on {
                return;
            },
            () = wakes.next() => {}
        }
        ends += 1;
    }
}
