//! The coding agents: what each session does, the limits of the plans, and the tokens of each day. What happens is told by the program
//! that the agents start. The tokens are counted from the agents' own files, of which only numbers, names of models and names of
//! projects are read. Nothing is read before the user has switched it on, and the limits of either are only asked for directly when
//! that is switched on for it too.
mod app_server;
mod codex;
mod direct;
mod files;
mod helper;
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

pub use app_server::program as codex_program;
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

/// What is counted of each agent.
const COUNTED: [&str; 8] = [
    "today",
    "today-in",
    "today-out",
    "today-cache",
    "week",
    "days",
    "models",
    "projects",
];

/// Nothing is known.
fn nothing() -> Vec<Reading> {
    let of = |agent| {
        let counted = COUNTED.map(|value| Reading::empty(name(agent, value)));
        let limits = Reading::empty(name(agent, "limits"));
        counted.into_iter().chain([limits])
    };
    let all = [
        "agents.sessions",
        "agents.limits",
        "agents.waiting",
        "agents.done",
    ]
    .map(Reading::empty);
    let own = Agent::ALL.into_iter().flat_map(of);
    all.into_iter().chain(own).collect()
}

async fn serve(context: &Context) -> Result<(), Stop> {
    let mut turns = [direct::Turn::default(), direct::Turn::default()];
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
                Some(home) => read(context, home, &mut turns).await,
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
        // Empty, and not unknown, as long as nobody is just done: the agents are switched on.
        let done = self.sessions.done.now().map_or("", |(_, name)| name);
        let mut all = vec![
            Reading::new("agents.done", done),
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
            return COUNTED.map(|value| Reading::empty(name(agent, value)));
        };
        let day = |(at, tokens): &(i64, u64)| json!({ "day": at, "tokens": tokens });
        let days: Vec<Value> = sum.days.iter().map(day).collect();
        [
            Reading::new(name(agent, "today"), sum.today.all()),
            Reading::new(name(agent, "today-in"), sum.today.input),
            Reading::new(name(agent, "today-out"), sum.today.output),
            Reading::new(name(agent, "today-cache"), sum.today.cache),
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

/// Asking for the limits of one of them directly.
struct Direct<'a> {
    agent: Agent,
    context: &'a Context,
    home: &'a Path,
    turn: &'a mut direct::Turn,
    /// What there is to say of the last one.
    note: Option<String>,
    /// The request that is out. Codex is told to end when this goes.
    out: Option<Pin<Box<dyn Future<Output = Asked> + Send>>>,
}

impl<'a> Direct<'a> {
    fn new(agent: Agent, context: &'a Context, home: &'a Path, turn: &'a mut direct::Turn) -> Self {
        // What was said before this is over.
        context.agent_says(agent, None);
        Self {
            agent,
            context,
            home,
            turn,
            out: None,
            note: None,
        }
    }

    /// Whether a page or an alert has its limits.
    fn is_used(&self) -> bool {
        let own = name(self.agent, "limits");
        let names = ["agents.limits", &own];
        let has =
            |name: &str| self.context.wanted(name) || self.context.wanted(&format!("{name}.*"));
        names.into_iter().any(has)
    }

    /// Tells it each time: whoever switched it off and on has nothing of what was said before.
    fn say(&mut self, note: Option<String>) {
        self.context.agent_says(self.agent, note.as_deref());
        self.note = note;
    }

    fn ask(&self) -> Pin<Box<dyn Future<Output = Asked> + Send>> {
        let home = self.home.to_path_buf();
        match self.agent {
            Agent::Claude => Box::pin(async move {
                let net = Net::shared().map_err(direct::Not::Now)?;
                direct::ask(&net, home, now()).await
            }),
            Agent::Codex => {
                let program = self.context.codex().unwrap_or_default();
                Box::pin(app_server::ask(program))
            }
        }
    }

    /// Asks when it is time, and leaves nothing of it once it is switched off. Whether there was something.
    fn look(&mut self, limits: &mut Limits) -> bool {
        if !self.context.agent_limits(self.agent) {
            self.out = None;
            self.say(None);
            return limits.forget(self.agent, By::Service);
        }
        if self.out.is_none() && self.turn.is_now() && self.is_used() {
            self.turn.begin();
            self.out = Some(self.ask());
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
            Ok(all) => limits.set(self.agent, By::Service, now(), all),
            Err(not) if not.is_over() => _ = limits.forget(self.agent, By::Service),
            Err(_) => {}
        }
    }
}

/// What Codex' own records say of its limits: that is what is left when it isn't asked, or doesn't answer.
fn from_records(counting: &Counting, limits: &mut Limits) {
    // While it counts there is something newer soon.
    if let Ok(usage) = counting.usage.try_lock()
        && let Some((at, all)) = usage.codex_limits()
    {
        limits.set(Agent::Codex, By::Agent, at, all);
    }
}

/// Waits until then. For ever, when there is no such time.
async fn until(at: Option<Instant>) {
    match at {
        Some(at) => sleep_until(at).await,
        None => std::future::pending().await,
    }
}

async fn read(context: &Context, home: &Path, turns: &mut [direct::Turn; 2]) {
    let [of_claude, of_codex] = turns;
    let mut claude = Direct::new(Agent::Claude, context, home, of_claude);
    let mut codex = Direct::new(Agent::Codex, context, home, of_codex);
    let mut changes = context.changes();
    let (mut known, counting) = (Known::default(), Counting::begin(home));
    let (mut looks, mut counts) = (interval(LIVE), interval(COUNT));
    let (calls, folder) = (Calls::default(), Arc::new(PathBuf::from(home)));
    let mut show = Some(Instant::now());
    let mut noted = None;
    loop {
        let notes = [&claude, &codex].map(|one| one.note.as_deref());
        let note = notes.into_iter().flatten().collect::<Vec<_>>().join(" ");
        let note = Some(note).filter(|note| !note.is_empty());
        if note != noted {
            noted.clone_from(&note);
            context.state(State::Ok { note });
        }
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
                claude.look(&mut known.limits);
                if codex.look(&mut known.limits) {
                    from_records(&counting, &mut known.limits);
                }
                show = show.or(Some(Instant::now()));
            }
            Ok(()) = changes.changed() => {
                let was_asked = codex.look(&mut known.limits);
                if was_asked {
                    from_records(&counting, &mut known.limits);
                }
                if claude.look(&mut known.limits) || was_asked {
                    show = show.or(Some(Instant::now()));
                }
            }
            said = claude.answer() => {
                claude.hear(said, &mut known.limits);
                show = show.or(Some(Instant::now()));
            }
            said = codex.answer() => {
                codex.hear(said, &mut known.limits);
                from_records(&counting, &mut known.limits);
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
            // At once, or it would not be seen that it was empty between two.
            () = until(known.sessions.done.next()) => {
                if known.sessions.done.look() {
                    context.publish(known.readings(now()));
                }
            }
            () = until(show) => {
                context.publish(known.readings(now()));
                show = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Command, Host, start};
    use sidegrid_agent::event::{Event, Now};

    /// Keeps what was said of who is just done. The user's folder it has isn't there, so nothing is read.
    #[derive(Default)]
    struct Hears(Mutex<Vec<Value>>);

    impl Host for Hears {
        fn publish(&self, _: &str, readings: Vec<Reading>) {
            let mut all = self.0.lock().unwrap();
            for one in readings {
                if one.name == "agents.done" && all.last() != Some(&one.value) {
                    all.push(one.value);
                }
            }
        }
        fn fresh(&self, _: &str) {}
        fn describe(&self, _: &str, _: Vec<crate::reading::Described>) {}
        fn state(&self, _: &str, _: State) {}
        fn setting(&self, _: &str) -> Option<Value> {
            None
        }
        fn log(&self, _: &str, _: &str) {}
        fn agents(&self) -> Option<PathBuf> {
            Some(std::env::temp_dir().join("sidegrid-nobody-has-this-folder"))
        }
    }

    #[tokio::test(start_paused = true)]
    async fn each_that_is_done_is_told_also_while_another_one_sits_done() {
        let host = Arc::new(Hears::default());
        let running = start(Arc::new(CodingAgents), host.clone());
        let say = |session: &str, project: Option<&str>, state: Now| {
            let event = Event {
                agent: Agent::Codex,
                session: session.into(),
                now: state,
                at: now(),
                below: false,
                project: project.map(Into::into),
                tool: None,
                model: None,
            };
            let with = serde_json::to_value(Said::Event(event)).unwrap();
            assert!(running.command(Command {
                name: SAID.into(),
                with,
            }));
        };
        let seconds = |n| tokio::time::sleep(Duration::from_secs(n));
        seconds(1).await;
        say("a", Some("garden"), Now::Done);
        seconds(12).await;
        // Two of one project, right after each other, and one of which no project is known.
        for id in ["b", "c"] {
            say(id, Some("kitchen"), Now::Working);
            say(id, Some("kitchen"), Now::Done);
        }
        seconds(5).await;
        say("d", None, Now::Done);
        // It is said again, and that is no news.
        say("a", Some("garden"), Now::Done);
        seconds(40).await;
        // One that goes on isn't done any more.
        say("a", Some("garden"), Now::Working);
        say("a", Some("garden"), Now::Done);
        seconds(2).await;
        say("a", Some("garden"), Now::Working);
        seconds(2).await;
        let all = host.0.lock().unwrap().clone();
        let told = [
            "", "garden", "", "kitchen", "", "kitchen", "", "Codex", "", "garden", "",
        ];
        assert_eq!(all[0], Value::Null, "not known before it was read");
        assert_eq!(all[1..], told.map(Value::from));
        running.stop().await;
    }
}
