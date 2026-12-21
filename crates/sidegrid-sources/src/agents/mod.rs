//! The coding agents: what each session does, the limits of the plans, and the tokens of each day. What happens is told by the program
//! that the agents start. The tokens are counted from the agents' own files, of which only numbers, names of models and names of
//! projects are read. Nothing is read before the user has switched it on, and Claude's limits are only asked for directly when that is
//! switched on too.
mod codex;
mod direct;
mod files;
mod limits;
mod live;
mod sessions;
mod tokens;
mod usage;

use crate::blocking::Calls;
use crate::host::{Context, Run, Source};
use crate::net::Net;
use crate::reading::{Reading, State, Stop};
use limits::{By, Limits};
use serde_json::{Value, json};
use sessions::Sessions;
use sidegrid_agent::numbers::Limit;
use sidegrid_agent::{Agent, Said};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, TryLockError};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::{Instant, interval, sleep_until};
use usage::Usage;

pub use direct::file as login_file;

/// The command that hands over what the program said. No source.json has it, so no button can send it.
pub const SAID: &str = "said";

/// Many things happen in one moment. They are shown together.
const SOON: Duration = Duration::from_millis(250);
/// How often the sessions of Claude Code are looked at that say themselves how they are.
const LIVE: Duration = Duration::from_secs(5);
/// How often the tokens are counted.
const COUNT: Duration = Duration::from_secs(60);

pub struct CodingAgents;

impl Source for CodingAgents {
    fn id(&self) -> &'static str {
        "agents"
    }
    fn declares(&self) -> &'static [&'static str] {
        &["agents"]
    }
    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(serve(context))
    }
}

fn now() -> u64 {
    jiff::Timestamp::now().as_millisecond().max(0) as u64
}

/// The name of a value of one agent.
fn name(agent: Agent, value: &str) -> String {
    format!("agents.{}.{value}", agent.id())
}

/// Nothing is known.
fn nothing() -> Vec<Reading> {
    let each = ["limits", "today", "week", "days", "models", "projects"];
    let of = |agent| each.map(|value| Reading::empty(name(agent, value)));
    let all = ["agents.sessions", "agents.limits", "agents.waiting"].map(Reading::empty);
    let own = Agent::ALL.into_iter().flat_map(of);
    all.into_iter().chain(own).collect()
}

async fn serve(context: &Context) -> Result<(), Stop> {
    let mut turn = direct::Turn::default();
    loop {
        let home = context.agents();
        context.publish(nothing());
        context.state(State::Ok { note: None });
        let other = async {
            while context.agents() == home {
                context.changed().await;
            }
        };
        let work = async {
            match &home {
                Some(home) => read(context, home, &mut turn).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            () = context.stopped() => return Ok(()),
            () = other => {}
            () = work => {}
        }
    }
}

/// All that is known, and what it is shown as.
#[derive(Default)]
struct Known {
    sessions: Sessions,
    limits: Limits,
}

impl Known {
    fn hear(&mut self, said: &Value) {
        match serde_json::from_value(said.clone()) {
            Ok(Said::Event(event)) => self.sessions.event(event),
            Ok(Said::Numbers(numbers)) => {
                if let Some(limits) = &numbers.limits {
                    let limits = limits.clone();
                    self.limits
                        .set(Agent::Claude, By::Agent, numbers.at, limits);
                }
                self.sessions.numbers(numbers);
            }
            Err(_) => {}
        }
    }

    fn readings(&mut self, now: u64) -> Vec<Reading> {
        self.sessions.sweep(now);
        let mut all = vec![
            Reading::new("agents.sessions", self.sessions.rows()),
            Reading::new("agents.waiting", self.sessions.waiting()),
            Reading::new("agents.limits", self.limits.all(now)),
        ];
        let of = |agent| Reading::new(name(agent, "limits"), self.limits.of(agent, now));
        all.extend(Agent::ALL.map(of));
        all
    }
}

fn counted(usage: &Usage, today: jiff::civil::Date) -> Vec<Reading> {
    let share = |rows: Vec<(String, u64)>, all: u64| -> Value {
        let one = |(name, tokens): (String, u64)| {
            let share = tokens as f64 * 100.0 / all.max(1) as f64;
            json!({ "name": name, "tokens": tokens, "share": (share * 10.0).round() / 10.0 })
        };
        rows.into_iter().map(one).collect()
    };
    let of = |agent: Agent| {
        let Some(sum) = usage.sum(agent, today) else {
            // It isn't there, which is not the same as nothing used.
            return ["today", "week", "days", "models", "projects"]
                .map(|value| Reading::empty(name(agent, value)));
        };
        let day = |(at, tokens): &(i64, u64)| json!({ "day": at, "tokens": tokens });
        let days: Vec<Value> = sum.days.iter().map(day).collect();
        [
            Reading::new(name(agent, "today"), sum.today),
            Reading::new(name(agent, "week"), sum.week),
            Reading::new(name(agent, "days"), days),
            Reading::new(name(agent, "models"), share(sum.models, sum.week)),
            Reading::new(name(agent, "projects"), share(sum.projects, sum.week)),
        ]
    };
    Agent::ALL.into_iter().flat_map(of).collect()
}

/// Counts beside everything else, because the first time it can be a lot. What it came to is there when `done` says so.
struct Counting {
    usage: Arc<Mutex<Usage>>,
    done: Arc<Notify>,
    stop: Arc<AtomicBool>,
}

impl Counting {
    fn begin(home: &Path) -> Self {
        let stop = Arc::<AtomicBool>::default();
        Self {
            usage: Arc::new(Mutex::new(Usage::new(home, Arc::clone(&stop)))),
            done: Arc::default(),
            stop,
        }
    }

    /// One count at a time: when the last goes on, there is no next one yet.
    fn count(&self) {
        let (usage, done) = (Arc::clone(&self.usage), Arc::clone(&self.done));
        tokio::task::spawn_blocking(move || {
            let mut usage = match usage.try_lock() {
                Ok(usage) => usage,
                // Whatever broke off a count is no reason to have no more of them.
                Err(TryLockError::Poisoned(broken)) => broken.into_inner(),
                Err(TryLockError::WouldBlock) => return,
            };
            usage.count();
            done.notify_one();
        });
    }
}

impl Drop for Counting {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

type Asked = Result<Vec<Limit>, direct::Not>;

/// Asking for Claude's limits directly.
struct Direct<'a> {
    context: &'a Context,
    home: &'a Path,
    turn: &'a mut direct::Turn,
    /// The request that is out.
    out: Option<Pin<Box<dyn Future<Output = Asked> + Send>>>,
    /// What there is to say of the last one.
    note: Option<String>,
}

impl<'a> Direct<'a> {
    fn new(context: &'a Context, home: &'a Path, turn: &'a mut direct::Turn) -> Self {
        Self {
            context,
            home,
            turn,
            out: None,
            note: None,
        }
    }

    /// Whether a page or an alert has Claude's limits.
    fn is_used(&self) -> bool {
        let names = [
            "agents.limits",
            "agents.limits.*",
            "agents.claude.limits",
            "agents.claude.limits.*",
        ];
        names.iter().any(|name| self.context.wanted(name))
    }

    fn say(&mut self, note: Option<String>) {
        if self.note != note {
            self.note.clone_from(&note);
            self.context.state(State::Ok { note });
        }
    }

    /// Asks when it is time, and leaves nothing of it once it is switched off. Whether there was something.
    fn look(&mut self, limits: &mut Limits) -> bool {
        if !self.context.agent_limits() {
            self.out = None;
            self.say(None);
            return limits.forget(Agent::Claude, By::Service);
        }
        if self.out.is_none() && self.turn.is_now() && self.is_used() {
            self.turn.begin();
            let home = self.home.to_path_buf();
            self.out = Some(Box::pin(async move {
                let net = Net::shared().map_err(direct::Not::Now)?;
                direct::ask(&net, home, now()).await
            }));
        }
        false
    }

    /// Waits for the answer. For ever, when nothing was asked.
    async fn answer(&mut self) -> Asked {
        let said = match &mut self.out {
            Some(out) => out.await,
            None => std::future::pending().await,
        };
        self.out = None;
        said
    }

    fn hear(&mut self, said: Asked, limits: &mut Limits) {
        self.turn.end(&said);
        self.say(said.as_ref().err().map(|not| not.say().to_string()));
        match said {
            Ok(all) => limits.set(Agent::Claude, By::Service, now(), all),
            Err(not) if not.is_over() => _ = limits.forget(Agent::Claude, By::Service),
            Err(_) => {}
        }
    }
}

async fn read(context: &Context, home: &Path, turn: &mut direct::Turn) {
    let mut direct = Direct::new(context, home, turn);
    let mut changes = context.changes();
    let (mut known, counting) = (Known::default(), Counting::begin(home));
    let (mut looks, mut counts) = (interval(LIVE), interval(COUNT));
    let (calls, folder) = (Calls::default(), Arc::new(PathBuf::from(home)));
    let mut show = Some(Instant::now());
    loop {
        let shown = async {
            match show {
                Some(at) => sleep_until(at).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            said = context.command() => match said {
                Some(said) if said.name == SAID => {
                    known.hear(&said.with);
                    show = show.or(Some(Instant::now() + SOON));
                }
                Some(_) => {}
                None => return,
            },
            _ = looks.tick() => {
                if let Some(live) = calls.ask(&folder, |home| live::sessions(home)).await {
                    known.sessions.live(live, now());
                }
                direct.look(&mut known.limits);
                show = show.or(Some(Instant::now()));
            }
            Ok(()) = changes.changed() => {
                if direct.look(&mut known.limits) {
                    show = show.or(Some(Instant::now()));
                }
            }
            said = direct.answer() => {
                direct.hear(said, &mut known.limits);
                show = show.or(Some(Instant::now()));
            }
            _ = counts.tick() => counting.count(),
            () = counting.done.notified() => {
                let usage = counting.usage.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some((at, limits)) = usage.codex_limits() {
                    known.limits.set(Agent::Codex, By::Agent, at, limits);
                }
                context.publish(counted(&usage, usage::today()));
                show = show.or(Some(Instant::now()));
            }
            () = shown => {
                context.publish(known.readings(now()));
                show = None;
            }
        }
    }
}
