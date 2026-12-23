//! The thread of one connection: each ask in its own time, the values it brings, and what to do when one fails. Whatever it waits for or
//! hangs on is only its own.
use super::door::REPEATS;
use super::fit::{Fit, Room};
use super::one::One;
use super::pictures::Found;
use super::run::{Runs, Wrong};
use crate::values::plugins::Watched;
use serde_json::{Map, Value};
use sidegrid_scripts::{Failures, Helper, Outcome};
use sidegrid_sources::{Reading, State};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::time::sleep;

/// How often the helper is looked at while nothing is asked of it.
const LOOK: Duration = Duration::from_secs(30);
/// An ask that failed is tried again after this at the latest when its server wasn't there, and after ten minutes when it is the
/// script's own mistake.
const AWAY: Duration = Duration::from_secs(60);
/// One that is done seldom isn't waited for that long when it failed.
const SOON: Duration = Duration::from_secs(30);
/// What watches the pages isn't done again sooner than this, however fast they turn.
const APART: Duration = Duration::from_secs(3);
/// So many different lines one connection writes in the log.
const MOST_LINES: usize = 200;
const LEFT_OUT: &str = "Some of what it brings can't be used. Sidegrid's log says which.";
const TOO_MUCH: &str =
    "It brings more than Sidegrid holds for one connection, so some of it is left out.";

/// One ask, and when it is due.
struct Due {
    name: String,
    every: Duration,
    keep: Duration,
    after: Option<String>,
    /// The names it watches, and what stood for their `*` when it was done last, at `began`.
    watches: Vec<String>,
    watched: Watched,
    began: Option<Instant>,
    next: Instant,
    failures: Failures,
    /// How it went the last time, and what there is to say of it when it went well.
    went: Option<Result<(), Wrong>>,
    note: Option<&'static str>,
}

fn names(all: &Value) -> Vec<String> {
    let all = all.as_array().into_iter().flatten();
    all.filter_map(Value::as_str).map(str::to_string).collect()
}

/// The asks for this kind of connection.
fn all(plugin: &Value, kind: &str, now: Instant) -> Vec<Due> {
    let asks = plugin["asks"].as_object().into_iter().flatten();
    let is_its = |ask: &Value| ask["connection"].as_str().is_none_or(|own| own == kind);
    let seconds = |ask: &Value, key: &str| {
        let seconds = ask[key].as_f64()?;
        Duration::try_from_secs_f64(seconds).ok()
    };
    let one = |(name, ask): (&String, &Value)| {
        let every = seconds(ask, "every").unwrap_or(SOON);
        let every = every.max(Duration::from_secs(1));
        Due {
            name: name.clone(),
            every,
            keep: seconds(ask, "keep").unwrap_or(every * 10),
            after: ask["after"].as_str().map(str::to_string),
            watches: names(&ask["watches"]),
            watched: Watched::new(),
            began: None,
            next: now,
            failures: Failures::default(),
            went: None,
            note: None,
        }
    };
    asks.filter(|(_, ask)| is_its(ask)).map(one).collect()
}

/// What is tried before anything is saved: one ask, after those it needs. One that is fine with no answer at all would say of any server
/// that it works, so it is only taken when there is no other.
pub fn tried(plugin: &Value, kind: &str) -> Vec<String> {
    let all = all(plugin, kind, Instant::now());
    let is_sure = |due: &&Due| {
        let get = plugin["asks"][&due.name]["get"].as_object();
        get.is_none_or(|get| get.is_empty() || get.values().any(|r| r["required"] != false))
    };
    let mut next = all.iter().find(is_sure).or(all.first());
    let mut tried = Vec::new();
    while let Some(due) = next.filter(|due| !tried.contains(&due.name)) {
        tried.insert(0, due.name.clone());
        let after = due.after.as_ref();
        next = after.and_then(|after| all.iter().find(|due| due.name == *after));
    }
    tried
}

pub struct Worker {
    one: Arc<One>,
    due: Vec<Due>,
    /// What came back the last time, by the ask.
    last: Map<String, Value>,
    /// What it has brought.
    room: Room,
    /// The lines it wrote in the log.
    said: BTreeSet<String>,
    left_out: bool,
}

impl Worker {
    pub fn new(one: Arc<One>) -> Self {
        let kind = one.kind["id"].as_str().unwrap_or_default();
        Self {
            due: all(&one.brought.plugin, kind, Instant::now()),
            one,
            last: Map::new(),
            room: Room::default(),
            said: BTreeSet::new(),
            left_out: false,
        }
    }

    /// Reads until the connection is over.
    pub fn is_over(&self) -> bool {
        self.one.is_over()
    }

    pub fn run(mut self, helper: Helper, net: Handle) {
        let one = Arc::clone(&self.one);
        let mut runs = Runs::new(&one, helper, net);
        let watches = self.due.iter().any(|due| !due.watches.is_empty());
        let mut pages = watches.then(|| one.pages());
        while !one.is_over() {
            let again = one.take_again();
            let now = Instant::now();
            for due in self.due.iter_mut().filter(|d| again.contains(&d.name)) {
                due.next = now;
            }
            if let Some(pages) = &mut pages {
                pages.mark_unchanged();
                self.look_at_pages();
            }
            match self.next() {
                Some((at, next)) if next <= now => self.ask(at, &mut runs),
                next => {
                    let next = next.map_or(now + LOOK, |(_, next)| next);
                    runs.net
                        .block_on(wait(&one, &mut pages, next.min(now + LOOK)));
                    self.look(&mut runs);
                }
            }
        }
    }

    /// Has what watches the pages be done soon when they show something that it wasn't told of. One that failed waits its time.
    fn look_at_pages(&mut self) {
        let works = |due: &&mut Due| due.went.as_ref().is_none_or(Result::is_ok);
        let watching = self.due.iter_mut().filter(|d| !d.watches.is_empty());
        for due in watching.filter(works) {
            let shown = self.one.watched(&due.watches);
            let is_told = |(name, all): (&String, &BTreeSet<String>)| {
                let told = due.watched.get(name);
                all.is_empty() || told.is_some_and(|told| all.is_subset(told))
            };
            if !shown.iter().all(is_told) {
                let soon = due.began.map_or(due.next, |began| began + APART);
                due.next = due.next.min(soon);
            }
        }
    }

    /// The ask that is due first, and when. One that needs another waits until that has worked.
    fn next(&self) -> Option<(usize, Instant)> {
        let is_free = |due: &Due| {
            let after = due.after.as_ref();
            after.is_none_or(|after| self.last.contains_key(after))
        };
        let all = self.due.iter().enumerate();
        all.filter(|(_, due)| is_free(due))
            .map(|(at, due)| (at, due.next))
            .min_by_key(|(_, next)| *next)
    }

    fn ask(&mut self, at: usize, runs: &mut Runs<'_>) {
        let began = Instant::now();
        let name = self.due[at].name.clone();
        let due = &mut self.due[at];
        due.began = Some(began);
        due.watched = match due.watches.is_empty() {
            true => Watched::new(),
            false => self.one.watched(&due.watches),
        };
        let done = runs.ask(&name, &self.last, &due.watched);
        if self.one.is_over() {
            return;
        }
        self.due[at].note = runs.repeats.take().then_some(REPEATS);
        let went = done.map(|(outcome, got)| {
            self.keep(at, outcome);
            self.last.insert(name.clone(), got);
            if let Some(script) = &runs.script {
                self.one.note(script.notes());
            }
        });
        if let Err(wrong) = &went {
            let line = wrong.log.as_ref();
            let line = line.map(|why| format!("{name}: {why}"));
            line.into_iter().for_each(|line| self.write(line));
        }
        let now = Instant::now();
        let due = &mut self.due[at];
        due.next = match &went {
            Ok(()) => {
                due.failures.worked(now);
                began + due.every
            }
            Err(wrong) => {
                due.failures.failed(now);
                let pause = due.failures.wait(now);
                let pause = if wrong.is_away() {
                    pause.min(AWAY)
                } else {
                    pause
                };
                now + pause.max(due.every.min(SOON))
            }
        };
        due.went = Some(went);
        self.say();
    }

    /// Hands over what the script made, as far as plugin.json declares it.
    fn keep(&mut self, at: usize, outcome: Outcome) {
        for line in outcome.log {
            self.write(format!("says {line}"));
        }
        let one = Arc::clone(&self.one);
        let (plugin, keep) = (&one.brought.plugin, self.due[at].keep);
        let mut found = Vec::new();
        let mut picture = |name: &str, named: &str| {
            let one = Found::new(&one.source, plugin, &one.door, name, named)?;
            let address = one.address();
            found.push(one);
            Some(address)
        };
        let mut fit = Fit {
            dropped: BTreeSet::new(),
            is_full: false,
            room: &mut self.room,
            came: (Instant::now(), keep),
            picture: &mut picture,
        };
        let kept = fit.all(outcome.value, &plugin["values"]);
        let (dropped, is_full) = (fit.dropped, fit.is_full);
        if is_full {
            self.due[at].note = Some(TOO_MUCH);
        }
        self.left_out |= !dropped.is_empty();
        dropped.into_iter().for_each(|line| self.write(line));
        let whole = |(name, value)| Reading::new(format!("{}.{name}", one.source), value);
        let readings: Vec<_> = kept.into_iter().map(whole).collect();
        one.links.come(
            &readings.iter().map(|r| r.name.to_string()).collect(),
            found,
        );
        one.publish(readings, keep);
    }

    /// Writes a line in the log, the first time.
    fn write(&mut self, line: String) {
        if self.said.len() < MOST_LINES && !self.said.contains(&line) {
            self.one.log(&line);
            self.said.insert(line);
        }
    }

    /// A look at the helper between two asks. One that did something by itself is ended, and the script waits like after any mistake.
    fn look(&mut self, runs: &mut Runs<'_>) {
        let Some(Err(why)) = runs.script.as_mut().map(|script| script.look()) else {
            return;
        };
        self.write(why.to_string());
        let now = Instant::now();
        for due in &mut self.due {
            due.failures.failed(now);
            due.next = due.next.max(now + due.failures.wait(now));
        }
    }

    /// Says how the connection is doing: well when any ask works, with what doesn't as a note.
    fn say(&self) {
        let went = || self.due.iter().filter_map(|due| due.went.as_ref());
        let wrong = went().find_map(|went| went.as_ref().err());
        let works = went().any(Result::is_ok);
        let note = || {
            let note = self.due.iter().find_map(|due| due.note);
            note.or(self.left_out.then_some(LEFT_OUT))
        };
        let state = match wrong {
            Some(wrong) if !works => State::Stopped {
                code: wrong.code.into(),
                say: wrong.say.clone(),
            },
            wrong => State::Ok {
                note: wrong
                    .map(|w| w.say.clone())
                    .or_else(|| note().map(str::to_string)),
            },
        };
        self.one
            .say(state, wrong.and_then(|wrong| wrong.shows.as_deref()));
    }
}

/// Waits until then, unless the connection is over or something is to be done at once.
async fn wait(one: &One, pages: &mut Option<watch::Receiver<()>>, until: Instant) {
    let change = async {
        let is_told = match pages {
            Some(pages) => pages.changed().await.is_ok(),
            None => false,
        };
        if !is_told {
            std::future::pending::<()>().await;
        }
    };
    tokio::select! {
        () = change => {}
        () = one.ends() => {}
        () = one.hurry.notified() => {}
        () = sleep(until.saturating_duration_since(Instant::now())) => {}
    }
}
