//! What decides on this PC: which page each display shows, which alerts there are and what each island says. One task has all of it.
//! It looks when a value changes that something reads, when one of the machines asked for it, and when somebody did something.
mod brain;
mod carried;
mod countdowns;
mod desk;
mod files;
mod history;
mod judged;
mod keeper;
mod locks;
mod look;
mod most;
mod past;
mod run;
mod start;
#[cfg(test)]
mod tests;
mod time;
pub mod told;
mod tried;

pub use brain::{Act, MOST_MUTED, No};
pub use countdowns::of_file as countdowns_of;
pub use files::{SCRIPT, script, script_in, words};
pub use judged::{can_decide, judged, judged_alerts, when_of};
pub use keeper::BEGINS_AGAIN;
pub(crate) use look::View;
pub use past::past;
pub use start::Start;

use crate::displays::Displays;
use crate::stop::Stop;
use crate::store::Store;
use crate::values::Values;
use files::Choices;
use history::History;
use run::Run;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::{Mutex as Held, mpsc, oneshot, watch};
use tokio::task::{JoinHandle, spawn_blocking};
use tokio::time::timeout;
use told::Told;

/// So much can wait to be done. A display that asks for more has to wait itself.
const WAITING: usize = 64;
/// Whoever asked for something waits this long at most: a disk can hang.
const PATIENCE: Duration = Duration::from_secs(10);
/// It looks at least this often: the hours when alerts are quiet go by the PC's clock, and that can be set.
const LONGEST: Duration = Duration::from_secs(60);
/// How long what a display shows while its touch is set up is there without being said again.
pub const SETUP_LASTS: Duration = Duration::from_secs(5);

type Done = oneshot::Sender<Result<(), No>>;

enum Ask {
    Act(Option<String>, Vec<Act>, Done),
    /// Something was saved.
    Saved(oneshot::Sender<()>),
    /// How the rules of this screen stand.
    Rules(String, oneshot::Sender<Vec<Value>>),
    /// How each alert stands.
    Stands(oneshot::Sender<Vec<Value>>),
}

/// What it reads and writes.
#[derive(Clone)]
pub struct Parts {
    pub store: Arc<Store>,
    pub values: Arc<Values>,
    pub displays: Arc<Displays>,
}

/// What everybody else has of it.
pub struct Logic {
    ask: mpsc::Sender<Ask>,
    /// Held by the one that runs.
    asked: Arc<Held<mpsc::Receiver<Ask>>>,
    displays: Mutex<HashMap<String, watch::Sender<Arc<Told>>>>,
    alerts: Mutex<Alerts>,
    choices: Mutex<Choices>,
    /// Told when a remote can be told something else: how a display is doing, how many alerts there are, until when they are muted, or
    /// what it can choose from.
    pub changed: watch::Sender<()>,
    /// What the alerts said. It is here and not in what runs, so none of it is lost when that breaks. None until it was read.
    history: Mutex<Option<History>>,
}

/// The alerts, for the studio.
#[derive(Default, Clone)]
pub struct Alerts {
    pub open: Vec<Value>,
    pub history: Arc<Vec<Value>>,
    pub muted: Option<u64>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Default for Logic {
    fn default() -> Self {
        let (ask, asked) = mpsc::channel(WAITING);
        Self {
            ask,
            asked: Arc::new(Held::new(asked)),
            displays: Mutex::default(),
            alerts: Mutex::default(),
            choices: Mutex::default(),
            changed: watch::Sender::default(),
            history: Mutex::default(),
        }
    }
}

impl Logic {
    /// Has something done, on a display or, without one, on all of them.
    pub async fn act(&self, display: Option<&str>, act: Act) -> Result<(), No> {
        self.acts(display, vec![act]).await
    }

    /// The same for more than one thing: all of it is done, or nothing.
    pub async fn acts(&self, display: Option<&str>, acts: Vec<Act>) -> Result<(), No> {
        let (done, wait) = oneshot::channel();
        let ask = Ask::Act(display.map(str::to_string), acts, done);
        self.ask.try_send(ask).map_err(|_| No::Busy)?;
        let done = timeout(PATIENCE, wait).await;
        done.ok().and_then(Result::ok).unwrap_or(Err(No::Busy))
    }

    /// Something was saved. Comes back when every display is told of it: false when that takes too long, and they are told later.
    #[must_use]
    pub async fn saved(&self) -> bool {
        let (done, wait) = oneshot::channel();
        let ask = async { self.ask.send(Ask::Saved(done)).await.is_ok() && wait.await.is_ok() };
        timeout(PATIENCE, ask).await.unwrap_or(false)
    }

    /// How the rules of this screen stand on each display that shows it now.
    pub async fn rules(&self, screen: &str) -> Result<Vec<Value>, No> {
        self.asks(|say| Ask::Rules(screen.to_string(), say)).await
    }

    /// How each alert stands, in the order of the file.
    pub async fn stands(&self) -> Result<Vec<Value>, No> {
        self.asks(Ask::Stands).await
    }

    async fn asks<T>(&self, ask: impl FnOnce(oneshot::Sender<T>) -> Ask) -> Result<T, No> {
        let (say, said) = oneshot::channel();
        self.ask.try_send(ask(say)).map_err(|_| No::Busy)?;
        let said = timeout(PATIENCE, said).await;
        said.ok().and_then(Result::ok).ok_or(No::Busy)
    }

    /// What a display is told, now and from now on. None when there is no such display.
    pub fn hear(&self, display: &str) -> Option<watch::Receiver<Arc<Told>>> {
        lock(&self.displays).get(display).map(|t| t.subscribe())
    }

    pub fn told(&self, display: &str) -> Option<Arc<Told>> {
        let all = lock(&self.displays);
        all.get(display).map(|told| Arc::clone(&told.borrow()))
    }

    pub fn alerts(&self) -> Alerts {
        lock(&self.alerts).clone()
    }

    pub fn choices(&self) -> Choices {
        lock(&self.choices).clone()
    }

    fn choose(&self, choices: Choices) {
        let is_other = {
            let mut own = lock(&self.choices);
            let is_other = *own != choices;
            *own = choices;
            is_other
        };
        if is_other {
            self.changed.send_replace(());
        }
    }

    fn tell(&self, told: Vec<(String, Told)>) {
        let mut all = lock(&self.displays);
        let ids: HashSet<_> = told.iter().map(|(id, _)| id.clone()).collect();
        let were = all.len();
        all.retain(|id, _| ids.contains(id));
        let mut is_other = all.len() != were;
        for (id, told) in told {
            match all.get(&id) {
                Some(own) => {
                    let before = own.borrow();
                    // The version for what a page has beside its title: its icon.
                    is_other |= before.about != told.about || before.version != told.version;
                    let is_same = before.events == told.events
                        && before.about == told.about
                        && before.own == told.own
                        && Arc::ptr_eq(&before.may, &told.may);
                    drop(before);
                    if !is_same {
                        own.send_replace(Arc::new(told));
                    }
                }
                None => {
                    is_other = true;
                    all.insert(id, watch::Sender::new(Arc::new(told)));
                }
            }
        }
        drop(all);
        if is_other {
            self.changed.send_replace(());
        }
    }

    /// Has it all run, and run again when it broke, until the server is to stop. When this comes back it has read the files and looked for
    /// the first time, so every display is there, or it broke while it did.
    pub async fn begin(self: Arc<Self>, parts: Parts, stop: Stop) -> JoinHandle<()> {
        let (ready, is_ready) = oneshot::channel();
        let mut ready = Some(ready);
        let ran = tokio::spawn(async move {
            let ends = stop.clone();
            let begin = || {
                let (ready, stop) = (ready.take(), stop.clone());
                let (logic, parts) = (Arc::clone(&self), parts.clone());
                async move {
                    let Some(run) = Run::begin(logic, parts).await else {
                        return false;
                    };
                    let _ = ready.map(|ready| ready.send(()));
                    run.until(stop).await;
                    true
                }
            };
            keeper::keep(ends, begin).await;
            let mut history = lock(&self.history).take();
            let file = history.as_mut().and_then(|h| h.due(Instant::now(), true));
            if let Some(file) = file {
                let _ = spawn_blocking(move || history::write(&parts.store, &file)).await;
            }
        });
        let _ = is_ready.await;
        ran
    }
}
