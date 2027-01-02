//! The thread of one connection: each ask in its own time, the values it brings, and what to do when one fails. Whatever it waits for or
//! hangs on is only its own.
mod open;

use super::earlier;
use super::fit::{Fit, Room};
use super::one::One;
use super::pictures::Found;
use super::run::{Runs, Wrong};
use super::waits::KEY_REFUSED;
use crate::values::plugins::Watched;
use open::Open;
use serde_json::{Map, Value};
use sidegrid_scripts::{Failures, Helper, Outcome};
use sidegrid_sources::wake::Wakes;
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
pub(super) const SOON: Duration = Duration::from_secs(30);
/// What watches the pages isn't done again sooner than this, however fast they turn.
const APART: Duration = Duration::from_secs(3);
/// Older readings are asked for this long after the start at the earliest.
const SETTLES: Duration = Duration::from_secs(5);
/// So many different lines one connection writes in the log.
const MOST_LINES: usize = 200;
/// What stands in for a connection that is closed because nobody looks is done at most this often, and its values last until the next time.
const UNSEEN: Duration = Duration::from_secs(60);
const LEFT_OUT: &str = "Some readings are unsupported. See the log for details.";
const TOO_MUCH: &str = "Connection data limit reached. Some readings omitted.";

/// One ask, and when it is due.
struct Due {
    name: String,
    every: Duration,
    keep: Duration,
    after: Option<String>,
    /// The connection that it stands in for.
    when_down: Option<String>,
    /// It brings older readings, each of which holds for so long, and is done once.
    earlier: Option<Duration>,
    /// So often it failed.
    tries: u32,
    /// The values it brought the last time.
    names: BTreeSet<String>,
    /// The names it watches, and what stood for their `*` when it was done last, at `began`.
    watches: Vec<String>,
    watched: Watched,
    began: Option<Instant>,
    next: Instant,
    failures: Failures,
    /// How it went the last time, and what there is to say of it when it went well.
    went: Option<Result<(), Wrong>>,
    note: Option<String>,
}

impl Due {
    /// Whether it brought its older readings.
    fn is_over(&self) -> bool {
        self.earlier.is_some() && matches!(self.went, Some(Ok(())))
    }
}

fn names(all: &Value) -> Vec<String> {
    let all = all.as_array().into_iter().flatten();
    all.filter_map(Value::as_str).map(str::to_string).collect()
}

fn seconds(of: &Value, key: &str) -> Option<Duration> {
    Duration::try_from_secs_f64(of[key].as_f64()?).ok()
}

/// The asks for this kind of connection.
fn all(plugin: &Value, kind: &str, now: Instant) -> Vec<Due> {
    let asks = plugin["asks"].as_object().into_iter().flatten();
    let is_its = |ask: &Value| ask["connection"].as_str().is_none_or(|own| own == kind);
    let one = |(name, ask): (&String, &Value)| {
        let every = seconds(ask, "every").unwrap_or(SOON);
        let every = every.max(Duration::from_secs(1));
        let earlier = seconds(ask, "earlier");
        // A connection that stays open gets a moment to bring the first values, as older readings need those.
        let first = earlier.map_or(now, |_| now + SETTLES);
        Due {
            name: name.clone(),
            every,
            keep: seconds(ask, "keep").unwrap_or(every * 10),
            after: ask["after"].as_str().map(str::to_string),
            when_down: ask["whenDown"].as_str().map(str::to_string),
            earlier,
            tries: 0,
            names: BTreeSet::new(),
            watches: names(&ask["watches"]),
            watched: Watched::new(),
            began: None,
            next: first,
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
    let mut all = all(plugin, kind, Instant::now());
    all.retain(|due| due.earlier.is_none());
    let is_sure = |due: &&Due| {
        let get = plugin["asks"][&due.name]["get"].as_object();
        get.is_none_or(|get| get.is_empty() || get.values().any(|r| r["mayFail"] != true))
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
    /// The connections that stay open.
    opens: Vec<Open>,
    /// The script reads nothing of any of them before this, so all of them together take no more than their part of the time.
    next_call: Instant,
    /// The one that is looked at first the next time.
    turn: usize,
    /// What came back the last time, by the ask.
    last: Map<String, Value>,
    /// What it has brought.
    room: Room,
    /// The lines it wrote in the log.
    said: BTreeSet<String>,
    left_out: bool,
    wakes: Wakes,
}

impl Worker {
    pub fn new(one: Arc<One>) -> Self {
        let kind = one.kind["id"].as_str().unwrap_or_default();
        let mut due = all(&one.brought.plugin, kind, Instant::now());
        if due.iter().any(|due| due.earlier.is_some()) {
            let done = one.handed_over();
            let is_done = |name: &String| done.as_ref().is_none_or(|done| done.contains(name));
            due.retain(|due| due.earlier.is_none() || !is_done(&due.name));
        }
        Self {
            due,
            opens: open::all(&one.brought.plugin, kind, Instant::now()),
            next_call: Instant::now(),
            turn: 0,
            one,
            last: Map::new(),
            room: Room::default(),
            said: BTreeSet::new(),
            left_out: false,
            wakes: Wakes::default(),
        }
    }

    pub fn is_over(&self) -> bool {
        self.one.is_over()
    }

    /// Reads until the connection is over.
    pub fn run(mut self, helper: Helper, net: Handle) {
        let one = Arc::clone(&self.one);
        let mut runs = Runs::new(&one, helper, net);
        let watches = self.due.iter().any(|due| !due.watches.is_empty());
        let mut pages = (watches || !self.opens.is_empty()).then(|| one.pages());
        while !one.is_over() {
            let again = one.take_again();
            let now = Instant::now();
            if self.wakes.is_new() {
                self.woke(now);
            }
            for due in self.due.iter_mut().filter(|d| again.contains(&d.name)) {
                due.next = now;
            }
            if let Some(pages) = &mut pages {
                pages.mark_unchanged();
                self.look_at_pages();
            }
            let soon = self.tend(&mut runs);
            let now = Instant::now();
            match self.next() {
                _ if one.is_over() => {}
                Some((at, next)) if next <= now && !self.is_held(at) => self.ask(at, &mut runs),
                next => {
                    // One that is held is due already.
                    let next =
                        next.map(|(_, next)| if next > now { next } else { now + open::HELD });
                    let next = next.into_iter().chain(soon).min();
                    let next = next.unwrap_or(now + LOOK);
                    let until = next.min(now + LOOK);
                    runs.net
                        .block_on(wait(&one, &mut pages, &mut self.wakes, until));
                    self.look(&mut runs);
                }
            }
        }
    }

    /// The PC woke up. What found nobody is done now, and what waits because of a key or its own mistake goes on waiting.
    fn woke(&mut self, now: Instant) {
        let was_away = |due: &&mut Due| {
            let wrong = due.went.as_ref().and_then(|went| went.as_ref().err());
            wrong.is_some_and(|wrong| wrong.is_away() && !wrong.is_refused)
        };
        for due in self.due.iter_mut().filter(was_away) {
            due.next = now;
        }
        self.open_again(now);
    }

    /// Has what watches the pages be done soon when they show something that it wasn't told of. One that failed waits its time.
    fn look_at_pages(&mut self) {
        let works = |due: &&mut Due| due.went.as_ref().is_none_or(Result::is_ok);
        let watching = self.due.iter_mut().filter(|d| !d.watches.is_empty());
        for due in watching.filter(works) {
            if !is_told(&self.one, &due.watches, &due.watched) {
                let soon = due.began.map_or(due.next, |began| began + APART);
                due.next = due.next.min(soon);
            }
        }
    }

    /// The one that an ask stands in for.
    fn instead(&self, due: &Due) -> Option<&Open> {
        let name = due.when_down.as_ref()?;
        self.opens.iter().find(|open| open.name == *name)
    }

    /// The ask that is due first, and when. One that needs another waits until that has worked, and one that stands in for a connection
    /// until that is lost. Nor is one done while it waits because the key
    /// was refused.
    fn next(&self) -> Option<(usize, Instant)> {
        let is_free = |due: &Due| {
            let after = due.after.as_ref();
            !due.is_over()
                && after.is_none_or(|after| self.last.contains_key(after))
                && !self.instead(due).is_some_and(Open::works)
        };
        // Older readings are only for values that have one now.
        let has_new = |due: &Due| due.earlier.is_none() && due.went.is_none() && is_free(due);
        let is_too_soon = self.due.iter().any(has_new);
        let next = |due: &Due| match due.began.filter(|_| self.is_unseen(due)) {
            Some(began) => self.due_at(due).max(began + UNSEEN),
            None => self.due_at(due),
        };
        let all = self.due.iter().enumerate();
        let all = all.filter(|(_, due)| is_free(due) && !(is_too_soon && due.earlier.is_some()));
        let all = all.map(|(at, due)| (at, next(due)));
        let first = |(at, next): &(usize, Instant)| {
            let due = &self.due[*at];
            (*next, self.one.waits.rank(&due.name), due.next)
        };
        all.min_by_key(first)
    }

    /// When it is due, and doesn't wait any more because the key was refused.
    fn due_at(&self, due: &Due) -> Instant {
        let until = self.one.waits.until(&due.name);
        until.map_or(due.next, |until| due.next.max(until))
    }

    fn is_unseen(&self, due: &Due) -> bool {
        self.instead(due).is_some_and(Open::rests)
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
        for line in runs.cuts.take() {
            self.write(line);
        }
        self.due[at].note = runs.repeats.take();
        let mut went = done.and_then(|(outcome, got)| {
            match self.due[at].earlier {
                Some(holds) => self.hand_over(&name, outcome, holds)?,
                None => {
                    self.keep(at, outcome);
                    self.last.insert(name.clone(), got);
                }
            }
            if let Some(script) = &runs.script {
                self.one.note(script.notes());
            }
            Ok(())
        });
        if let Err(wrong) = &went {
            let line = wrong.log.as_ref();
            let line = line.map(|why| format!("{name}: {why}"));
            line.into_iter().for_each(|line| self.write(line));
        }
        let (waits, got_yes) = (&self.one.waits, runs.yes.take());
        if let Err(wrong) = &mut went {
            // Without a key it says no to whoever asks.
            wrong.is_refused &= waits.sends(&name);
        }
        let is_refused = matches!(&went, Err(wrong) if wrong.is_refused);
        if is_refused {
            waits.refused(&name);
        } else if got_yes {
            waits.worked(&name);
        }
        let now = Instant::now();
        let due = &mut self.due[at];
        due.next = match &went {
            Ok(()) => {
                due.failures.worked(now);
                began + due.every
            }
            // How long it waits is in the waits: a command can end those.
            Err(_) if is_refused && due.earlier.is_none() => now + due.every.min(SOON),
            Err(wrong) => {
                due.failures.failed(now);
                let pause = due.failures.wait(now);
                let pause = if wrong.is_away() {
                    pause.min(AWAY)
                } else {
                    pause
                };
                due.tries = due.tries.saturating_add(1);
                match due.earlier {
                    Some(_) => now + earlier::again(due.tries),
                    None => now + pause.max(due.every.min(SOON)),
                }
            }
        };
        due.went = Some(went);
        self.say();
    }

    /// Keeps the older readings that the script made, once.
    fn hand_over(&mut self, name: &str, outcome: Outcome, holds: Duration) -> Result<(), Wrong> {
        for line in outcome.log {
            self.write(format!("says {line}"));
        }
        let kept = self.one.hand_over(name, outcome.value, holds);
        let (is_done, dropped) = kept.map_err(|why| Wrong::unkept(&why))?;
        dropped.into_iter().for_each(|line| self.write(line));
        match is_done {
            true => Ok(()),
            false => Err(Wrong::unusable()),
        }
    }

    /// Hands over what the script made for an ask.
    fn keep(&mut self, at: usize, outcome: Outcome) {
        let due = &self.due[at];
        let keep = match self.instead(due) {
            // A message has it done, and until the next one nothing else is so.
            Some(open) if open.works() => due.keep.max(open::ALIVE),
            Some(open) if open.rests() => due.keep.max(UNSEEN * 5 / 2),
            _ => due.keep,
        };
        let is_live = self.instead(due).is_some_and(Open::works);
        let (names, is_full) = self.take_in(outcome, keep);
        let due = &mut self.due[at];
        let before = std::mem::replace(&mut due.names, names);
        if is_live {
            // Those were to last until the next message, and they aren't brought any more.
            let gone = before.difference(&due.names).cloned().collect();
            let keep = due.keep;
            self.lose(&gone, keep);
        }
        if is_full {
            self.due[at].note = Some(TOO_MUCH.into());
        }
    }

    /// Hands over what the script made, as far as plugin.json declares it. The names of that, and whether some was too much.
    fn take_in(&mut self, outcome: Outcome, keep: Duration) -> (BTreeSet<String>, bool) {
        for line in outcome.log {
            self.write(format!("says {line}"));
        }
        let one = Arc::clone(&self.one);
        let plugin = &one.brought.plugin;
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
        self.left_out |= !dropped.is_empty();
        dropped.into_iter().for_each(|line| self.write(line));
        let names = kept.iter().map(|(name, _)| name.clone()).collect();
        let whole = |(name, value)| Reading::new(format!("{}.{name}", one.source), value);
        let readings: Vec<_> = kept.into_iter().map(whole).collect();
        one.links.come(
            &readings.iter().map(|r| r.name.to_string()).collect(),
            found,
        );
        one.publish(readings, keep);
        (names, is_full)
    }

    /// Nobody brings these any more: they grow old from now on.
    fn lose(&mut self, names: &BTreeSet<String>, keep: Duration) {
        if !names.is_empty() {
            self.room.still(names, Instant::now() + keep);
            self.one.lose(names, keep);
        }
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
        self.all_fall(&why);
    }

    /// Says how the connection is doing: well when any ask works, with what doesn't as a note.
    fn say(&self) {
        // Older readings say nothing of how it is now, so what is wrong with them is said last.
        let (now, older): (Vec<_>, Vec<_>) = self.due.iter().partition(|due| due.earlier.is_none());
        let went = || now.iter().filter_map(|due| due.went.as_ref());
        let wrong = went().find_map(|went| went.as_ref().err());
        let of_older = || {
            let mut went = older.iter().filter_map(|due| due.went.as_ref());
            went.find_map(|went| went.as_ref().err())
        };
        let is_open = self.opens.iter().any(Open::works);
        // What stands in for a lost one is done in a moment.
        let is_soon = wrong.is_none() && self.is_stood_in_for();
        let works = is_open || is_soon || went().any(Result::is_ok);
        let (lost, lost_shows) = self.down().unzip();
        let lost_shows = lost_shows.flatten();
        let note = || {
            let note = self.due.iter().find_map(|due| due.note.clone());
            note.or(self.left_out.then(|| LEFT_OUT.into()))
        };
        let plain = |wrong: &Wrong| match wrong.is_refused {
            true => self.one.waits.plain().to_string(),
            false => wrong.say.clone(),
        };
        // Then nothing is read, whatever worked before, unless what stands in needs no key.
        let goes_on = |due: &Due| {
            due.when_down.is_some()
                && !self.one.waits.sends(&due.name)
                && !matches!(due.went, Some(Err(_)))
        };
        let all_wait =
            self.one.door.sends_key() && self.one.waits.all_wait() && !self.due.iter().any(goes_on);
        let state = match wrong {
            _ if all_wait && !is_open => State::Stopped {
                code: "asked".into(),
                say: KEY_REFUSED.into(),
            },
            Some(wrong) if !works => State::Stopped {
                code: wrong.code.into(),
                say: plain(wrong),
            },
            None if !works && lost.is_some() => State::Stopped {
                code: "asked".into(),
                say: lost.unwrap_or_default(),
            },
            wrong => State::Ok {
                note: wrong
                    .map(plain)
                    .or(lost)
                    .or_else(note)
                    .or_else(|| of_older().map(plain)),
            },
        };
        let shows = wrong.and_then(|wrong| wrong.shows.as_deref());
        self.one.say(state, shows.or(lost_shows));
    }
}

/// Whether what pages show of these names is all known to whom it was told as `watched`.
fn is_told(one: &One, watches: &[String], watched: &Watched) -> bool {
    let is_known = |(name, all): (&String, &BTreeSet<String>)| {
        let told = watched.get(name);
        all.is_empty() || told.is_some_and(|told| all.is_subset(told))
    };
    one.watched(watches).iter().all(is_known)
}

/// Waits until then, unless the connection is over, something is to be done at once or the PC woke up.
async fn wait(
    one: &One,
    pages: &mut Option<watch::Receiver<()>>,
    wakes: &mut Wakes,
    until: Instant,
) {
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
        () = wakes.seen() => {}
        () = sleep(until.saturating_duration_since(Instant::now())) => {}
    }
}
