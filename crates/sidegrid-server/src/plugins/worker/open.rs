//! What a connection's thread does with those that stay open: when each is opened, its script reads what came, and what is so when it is
//! lost. An ask that stands in for one rests as long as it works, which it does once its values came.
use super::super::live::{End, Line, hold};
use super::super::one::One;
use super::super::run::{Runs, Wrong, extras};
use super::super::session::{DAY, QUIET, REFUSED};
use super::super::waits;
use super::{Watched, Worker, is_told, names, seconds};
use serde_json::{Map, Value};
use sidegrid_scripts::{MOST_OF_CALL, Script, Size, Trouble};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::task::AbortHandle;

/// How long until a lost one is opened again, by how often that went wrong.
const WAITS: [u64; 6] = [1, 2, 5, 15, 30, 60];
/// After so long it went well, and the first wait is a short one again.
const GOOD: Duration = Duration::from_secs(60);
/// One of which the script keeps too much isn't tried again for so long: it will again.
const TOO_MUCH: Duration = Duration::from_secs(3600);
/// Nobody looks for so long, and it is closed.
const UNSEEN: Duration = Duration::from_secs(5 * 60);

/// A test doesn't wait for that.
fn unseen() -> Duration {
    let set = std::env::var("SIDEGRID_UNSEEN").ok();
    let set = set.filter(|_| cfg!(debug_assertions));
    set.and_then(|set| set.parse().ok())
        .map_or(UNSEEN, Duration::from_secs)
}
/// A script reads at most this often, and takes no more than a fifth of the time.
const APART: Duration = Duration::from_millis(250);
const REST: u32 = 4;
/// While nobody waits for it, a slow one takes no more than a twentieth, as long as nothing is seen more than this later for it.
const CALM_REST: u32 = 19;
const CALM: Duration = Duration::from_secs(1);
/// An ask that a message has done again isn't done sooner than this after the last time.
const REFRESHED: Duration = Duration::from_secs(1);
/// How often it is said that its values are still so, and how long they last when that isn't said any more.
const STILL: Duration = Duration::from_secs(10);
pub(super) const ALIVE: Duration = Duration::from_secs(5 * 60);
/// How soon it is looked again whether one may go that waits for another to say whether the key is right, and how long it waits for that.
pub(super) const HELD: Duration = Duration::from_millis(100);
const PROVING: Duration = Duration::from_secs(15);
/// Until its values are too old, from when it was lost, when plugin.json doesn't say.
const KEEP: Duration = Duration::from_secs(60);

enum Stage {
    /// To be opened then.
    Closed(Instant),
    /// Nobody looks.
    Rests,
    On(Arc<Line>, AbortHandle),
}

/// Why one was closed.
enum Why {
    End(End),
    Script(Trouble),
}

/// What is said of one that doesn't work.
struct Down {
    say: String,
    /// The certificate that nobody accepted.
    shows: Option<String>,
}

pub(super) struct Open {
    pub name: String,
    /// What it is called among those that send the key.
    who: String,
    /// When it was opened, until it is known whether the key was taken.
    proves: Option<Instant>,
    keep: Duration,
    after: Option<String>,
    refresh: Option<String>,
    watches: Vec<String>,
    watched: Watched,
    /// A value has a history that would get a hole when it was closed.
    stays: bool,
    stage: Stage,
    looked: Instant,
    has_function: bool,
    /// Since when its values come.
    works: Option<Instant>,
    /// What the script remembers of it, and the names of the values that came.
    kept: Value,
    names: BTreeSet<String>,
    stilled: Instant,
    /// The ask in `refresh` is to be done again, and when it was the last time.
    is_stale: bool,
    /// Nobody was there the last time, so nothing but time stands in the way of the next.
    is_lost: bool,
    refreshed: Option<Instant>,
    /// The script reads nothing of it before this while nobody waits. Its own: else one that is read often would keep the others waiting.
    calm_call: Instant,
    tries: usize,
    refused: Duration,
    quiet: Duration,
    /// It isn't opened sooner, also when nobody looked for a while and somebody does again.
    not_before: Instant,
    down: Option<Down>,
}

/// Whether one of the plugin's values has a history that goes on when no page shows it.
fn has_history(plugin: &Value, watches: &[String]) -> bool {
    let mut all = plugin["values"].as_object().into_iter().flatten();
    all.any(|(name, def)| {
        let mut fields = def["fields"].as_object().into_iter().flatten();
        let is_kept = def["history"] == true || fields.any(|(_, field)| field["history"] == true);
        is_kept && !watches.contains(name)
    })
}

/// Those for this kind of connection.
pub(super) fn all(plugin: &Value, kind: &str, now: Instant) -> Vec<Open> {
    let live = plugin["live"].as_object().into_iter().flatten();
    let is_its = |live: &Value| live["connection"].as_str().is_none_or(|own| own == kind);
    let text = |live: &Value, key: &str| live[key].as_str().map(str::to_string);
    let one = |(name, live): (&String, &Value)| {
        let watches = names(&live["watches"]);
        Open {
            name: name.clone(),
            who: waits::live(name),
            proves: None,
            keep: seconds(live, "keep").unwrap_or(KEEP),
            after: text(live, "after"),
            refresh: text(live, "refresh"),
            stays: has_history(plugin, &watches),
            watches,
            watched: Watched::new(),
            stage: Stage::Closed(now),
            looked: now,
            has_function: false,
            works: None,
            kept: Value::Null,
            names: BTreeSet::new(),
            stilled: now,
            is_stale: false,
            is_lost: false,
            refreshed: None,
            calm_call: now,
            tries: 0,
            refused: REFUSED,
            quiet: QUIET,
            not_before: now,
            down: None,
        }
    };
    live.filter(|(_, live)| is_its(live)).map(one).collect()
}

/// A fifth more or less, so that not all come back at once when a server does.
fn about(wait: Duration) -> Duration {
    let mut bits = [0; 2];
    let _ = getrandom::fill(&mut bits);
    wait.mul_f32(0.8 + 0.4 * f32::from(u16::from_le_bytes(bits)) / f32::from(u16::MAX))
}

impl Open {
    pub fn works(&self) -> bool {
        self.works.is_some()
    }

    pub fn rests(&self) -> bool {
        matches!(self.stage, Stage::Rests)
    }

    /// Why it doesn't work, unless it isn't to: nobody looks.
    fn is_down(&self) -> Option<&Down> {
        self.down.as_ref().filter(|_| !self.rests())
    }

    /// How long it stays closed after this, and what counts for the next time.
    fn wait(&mut self, why: &Why, now: Instant) -> Duration {
        if self.works.is_some_and(|since| now - since >= GOOD) {
            self.tries = 0;
        }
        let last = WAITS.len() - 1;
        let next = Duration::from_secs(WAITS[self.tries.min(last)]);
        self.tries += 1;
        let longest = Duration::from_secs(WAITS[last]);
        match why {
            Why::End(End::Refused | End::Forbidden) => {
                let wait = self.refused;
                self.refused = (wait * 2).min(DAY);
                wait
            }
            Why::End(End::Unsure) => {
                let wait = self.quiet;
                self.quiet = (wait * 2).min(REFUSED);
                wait
            }
            Why::Script(Trouble::Kept(_)) => TOO_MUCH,
            Why::Script(_) | Why::End(End::Key(_) | End::Large | End::Form) => longest,
            Why::End(end) => about(next).max(end.wait().unwrap_or_default()),
        }
    }

    /// Whether it is opened again when the PC wakes up. One that has just ended is too, unless it did so because of a key or its own
    /// mistake: that is still to be read, and how long it waits then.
    fn goes_again(&self) -> bool {
        match &self.stage {
            Stage::On(line, _) => line.look().end.is_none_or(|end| end.is_loss()),
            Stage::Closed(_) => self.is_lost,
            Stage::Rests => false,
        }
    }

    /// Whether pages show something that it wasn't told of.
    fn has_new_names(&self, one: &One) -> bool {
        !self.watches.is_empty() && !is_told(one, &self.watches, &self.watched)
    }
}

impl Worker {
    /// Does what there is to do for those that stay open. When there is more to do, at the latest.
    /// Whose turn it was to be read comes last the next time.
    pub(super) fn tend(&mut self, runs: &mut Runs<'_>) -> Option<Instant> {
        let mut soon: Option<Instant> = None;
        let many = self.opens.len();
        let first = self.turn;
        for at in (0..many).map(|at| (first + at) % many) {
            if self.one.is_over() {
                return None;
            }
            let next = self.tend_one(at, runs);
            soon = soon.into_iter().chain(next).min();
        }
        soon
    }

    fn tend_one(&mut self, at: usize, runs: &mut Runs<'_>) -> Option<Instant> {
        let now = Instant::now();
        let is_seen = self.opens[at].stays || self.one.is_looked_at();
        let open = &mut self.opens[at];
        if is_seen {
            open.looked = now;
        }
        let is_unseen = now - open.looked >= unseen();
        match &open.stage {
            Stage::Rests if is_unseen => None,
            Stage::Rests => {
                let next = open.not_before.max(now);
                open.stage = Stage::Closed(next);
                self.stand_in(at, now);
                self.say();
                Some(next)
            }
            _ if is_unseen => {
                self.close(at, now, Stage::Rests);
                self.say();
                None
            }
            Stage::Closed(next) if *next > now => Some(*next),
            Stage::Closed(_) => {
                let until = self.one.waits.until(&open.who);
                if let Some(until) = until.filter(|until| *until > now) {
                    return Some(until);
                }
                if self.is_open_held(at) {
                    return Some(now + HELD);
                }
                self.open(at, runs);
                Some(Instant::now())
            }
            Stage::On(line, _) => {
                let line = Arc::clone(line);
                self.read(at, &line, runs)
            }
        }
    }

    /// Whether one that is open now is about to say whether the key is right, and nobody knows it else.
    fn is_proven_soon(&self) -> bool {
        let is_soon = |open: &Open| {
            open.proves.is_some_and(|since| since.elapsed() < PROVING)
                && self.one.waits.sends(&open.who)
        };
        self.one.waits.doubt().is_some() && self.opens.iter().any(is_soon)
    }

    /// Whether an ask that is due waits for that.
    pub(super) fn is_held(&self, ask: usize) -> bool {
        self.one.waits.sends(&self.due[ask].name) && self.is_proven_soon()
    }

    /// Whether this one isn't opened yet: while nobody knows whether the key is right the asks go first, and then one by one.
    fn is_open_held(&self, at: usize) -> bool {
        let waits = &self.one.waits;
        let who = &self.opens[at].who;
        let Some(since) = waits.doubt().filter(|_| waits.sends(who)) else {
            return false;
        };
        let now = Instant::now();
        let goes_first = self.next().is_some_and(|(ask, next)| {
            let due = &self.due[ask];
            let is_new = due.began.is_none_or(|began| began < since);
            next <= now
                && is_new
                && waits.sends(&due.name)
                && waits.rank(&due.name) <= waits.rank(who)
        });
        let is_before = |open: &Open| {
            let is_due = matches!(open.stage, Stage::Closed(next) if next <= now);
            let waits_still = waits.until(&open.who).is_some_and(|until| until > now);
            is_due
                && !waits_still
                && waits.sends(&open.who)
                && waits.rank(&open.who) < waits.rank(who)
        };
        goes_first || self.is_proven_soon() || self.opens.iter().any(is_before)
    }

    /// Has what stands in for it be done right away.
    fn stand_in(&mut self, at: usize, now: Instant) {
        let name = &self.opens[at].name;
        let own = |when: &Option<String>| when.as_ref() == Some(name);
        for due in self.due.iter_mut().filter(|due| own(&due.when_down)) {
            // Also where nobody looks, though it was done a moment ago.
            (due.next, due.began) = (now, None);
        }
    }

    /// The ask of this name.
    fn named(&self, ask: Option<&String>) -> Option<usize> {
        let ask = ask?;
        self.due.iter().position(|due| due.name == *ask)
    }

    fn open(&mut self, at: usize, runs: &mut Runs<'_>) {
        if let Some(ask) = self.named(self.opens[at].after.as_ref()) {
            let due = &self.due[ask];
            // It is done again in its own time, and not sooner because of this one: it carries the key too.
            let next = self.due_at(due);
            if matches!(due.went, Some(Err(_))) && next > Instant::now() {
                self.opens[at].stage = Stage::Closed(next);
                return;
            }
            let is_new = due.began.is_some_and(|began| began.elapsed() < REFRESHED);
            if !(is_new && matches!(due.went, Some(Ok(())))) {
                self.ask(ask, runs);
            }
            if self.one.is_over() {
                return;
            }
            if !matches!(self.due[ask].went, Some(Ok(()))) {
                // What there is to say of it is said of the ask.
                self.opens[at].stage = Stage::Closed(self.due[ask].next);
                return;
            }
        }
        let has_function = runs.has(&self.opens[at].name);
        let open = &mut self.opens[at];
        match has_function {
            Ok(has) => open.has_function = has,
            Err(wrong) => {
                open.down = Some(Down {
                    say: wrong.say,
                    shows: None,
                });
                open.not_before = Instant::now() + Duration::from_secs(60);
                open.stage = Stage::Closed(open.not_before);
                wrong.log.into_iter().for_each(|line| self.write(line));
                self.say();
                return;
            }
        }
        open.kept = Map::new().into();
        open.is_stale = open.refresh.is_some();
        let line = Arc::new(Line::default());
        let task = hold(Arc::clone(&self.one), open.name.clone(), Arc::clone(&line));
        let task = runs.net.spawn(task).abort_handle();
        open.stage = Stage::On(line, task);
        open.proves = Some(Instant::now());
    }

    /// Reads what came over one that is open, and sees whether it still is. When there is something to do again.
    fn read(&mut self, at: usize, line: &Line, runs: &mut Runs<'_>) -> Option<Instant> {
        let seen = line.look();
        if seen.is_ready {
            (self.opens[at].refused, self.opens[at].quiet) = (REFUSED, QUIET);
            if self.opens[at].proves.take().is_some() {
                self.one.waits.worked(&self.opens[at].who);
            }
        }
        if seen.has_binary {
            let name = &self.opens[at].name;
            self.write(format!("{name}: a message that isn't text is left out"));
        }
        // What came before it was lost is still so, unless one is missing.
        let is_whole = !matches!(seen.end, Some(End::Key(_) | End::Large | End::Form));
        if let Some(end) = seen.end.filter(|_| !is_whole || !seen.has_messages) {
            self.fall(at, Why::End(end));
            return Some(Instant::now());
        }
        if !seen.is_ready {
            return None;
        }
        let now = Instant::now();
        let open = &mut self.opens[at];
        let mut soon = Vec::new();
        if !open.has_function {
            open.is_stale |= line.clear();
            if !open.works() {
                self.begins_to_work(at);
            }
        } else if seen.has_messages || (open.works() && open.has_new_names(&self.one)) {
            let next = self.next_read(at);
            if next > now {
                soon.push(next);
            } else if let Err(why) = self.call(at, line, runs) {
                self.fall(at, Why::Script(why));
                return Some(Instant::now());
            } else {
                self.turn = at + 1;
                soon.push(self.next_read(at));
            }
        }
        if self.one.is_over() {
            return None;
        }
        soon.extend(self.refresh(at, runs));
        let now = Instant::now();
        let open = &mut self.opens[at];
        if open.works() {
            if now - open.stilled >= STILL {
                open.stilled = now;
                self.are_still(at, now);
            }
            soon.push(self.opens[at].stilled + STILL);
        }
        soon.into_iter().min()
    }

    /// When the script may read what came. Sooner when somebody waits: for its first values, a page for its own, or for what a command does.
    fn next_read(&self, at: usize) -> Instant {
        let open = &self.opens[at];
        let is_waited_for =
            !open.works() || open.has_new_names(&self.one) || self.one.has_just_acted();
        match is_waited_for {
            true => self.next_call,
            false => self.next_call.max(open.calm_call),
        }
    }

    /// Does the ask in `refresh` again when something came. When to look at that again.
    fn refresh(&mut self, at: usize, runs: &mut Runs<'_>) -> Option<Instant> {
        let open = &self.opens[at];
        let ask = self
            .named(open.refresh.as_ref())
            .filter(|_| open.is_stale)?;
        let due = &self.due[ask];
        let failed = matches!(due.went, Some(Err(_))).then_some(due.next);
        let next = open.refreshed.map(|last| last + REFRESHED).max(failed);
        let next = next.max(self.one.waits.until(&due.name));
        if let Some(next) = next.filter(|next| *next > Instant::now()) {
            return Some(next);
        }
        self.opens[at].is_stale = false;
        self.ask(ask, runs);
        let open = &mut self.opens[at];
        open.refreshed = Some(Instant::now());
        // One that failed is done again: nothing else says that its values are old.
        open.is_stale = !matches!(self.due[ask].went, Some(Ok(())));
        open.is_stale.then(Instant::now)
    }

    fn call(&mut self, at: usize, line: &Line, runs: &mut Runs<'_>) -> Result<(), Trouble> {
        let began = Instant::now();
        let open = &mut self.opens[at];
        open.watched = match open.watches.is_empty() {
            true => Watched::new(),
            false => self.one.watched(&open.watches),
        };
        let last = open
            .after
            .as_ref()
            .and_then(|ask| self.last.get_key_value(ask));
        let last = last.map(|(ask, got)| (ask.clone(), got.clone()));
        let mut given = extras(&self.one, last.into_iter().collect(), &open.watched);
        given.kept = open.kept.take();
        let beside = [
            Size::of(&given.kept),
            Size::of(&Value::Object(given.last.clone())),
            Size::of(&Value::Object(given.fields.clone())),
        ];
        // What can't be counted leaves room for nothing, and then the call says so.
        let beside = beside.into_iter().map(|own| own.unwrap_or(MOST_OF_CALL));
        let beside = beside.fold(Size::default(), Size::and);
        let done = runs.hear(&open.name, line.take(beside), &given);
        // What it waited for a processor was no work, and would have it rest four times as long on a PC with too much to do.
        let waited = runs.script.as_ref().map(Script::waited);
        let took = began.elapsed().saturating_sub(waited.unwrap_or_default());
        let now = Instant::now();
        self.next_call = now + (took * REST).max(APART.saturating_sub(took));
        open.calm_call = now + (took * CALM_REST).min(CALM);
        if self.one.is_over() {
            return Ok(());
        }
        let mut outcome = done?;
        open.kept = outcome.kept.take();
        open.is_stale |= open.refresh.is_some();
        if let Some(script) = &runs.script {
            self.one.note(script.notes());
        }
        let brought = outcome.value.as_object();
        let brought: BTreeSet<String> = brought
            .map(|all| all.keys().cloned().collect())
            .unwrap_or_default();
        let has_values = !brought.is_empty();
        let keep = open.keep.max(ALIVE);
        let (came, _) = self.take_in(outcome, keep);
        if has_values {
            let open = &mut self.opens[at];
            // Of those it is told to bring, only the ones that it still brings are still so.
            let is_watched = |name: &String| {
                let mut all = open.watches.iter();
                all.any(|own| crate::values::about::fits(own, name))
            };
            // Nor is one that didn't fit what plugin.json says of it.
            let is_gone = |name: &String| {
                !came.contains(name) && (is_watched(name) || brought.contains(name))
            };
            let gone: BTreeSet<_> = open.names.extract_if(.., |name| is_gone(name)).collect();
            // With nothing that can be shown, what stands in for it goes on.
            let is_shown = !came.is_empty();
            open.names.extend(came);
            let keep = open.keep;
            self.lose(&gone, keep);
            if is_shown && !self.opens[at].works() {
                self.begins_to_work(at);
            }
        }
        Ok(())
    }

    fn begins_to_work(&mut self, at: usize) {
        let now = Instant::now();
        let open = &mut self.opens[at];
        (open.works, open.stilled, open.down) = (Some(now), now, None);
        let name = &open.name;
        let own = |when: &Option<String>| when.as_ref() == Some(name);
        for due in self.due.iter_mut().filter(|due| own(&due.when_down)) {
            (due.went, due.note) = (None, None);
        }
        self.say();
    }

    /// The ask whose values are those of this one too: it is only done when a message came, and rests else.
    fn refreshed_by(&self, at: usize) -> Option<usize> {
        let open = &self.opens[at];
        let ask = self.named(open.refresh.as_ref())?;
        (self.due[ask].when_down.as_ref() == Some(&open.name)).then_some(ask)
    }

    fn are_still(&mut self, at: usize, now: Instant) {
        let mut all = self.opens[at].names.clone();
        if let Some(ask) = self.refreshed_by(at) {
            all.extend(self.due[ask].names.iter().cloned());
        }
        self.room.still(&all, now + ALIVE.max(self.opens[at].keep));
        self.one.still(&all);
    }

    /// Closes it, and has its values grow old from now on.
    fn close(&mut self, at: usize, now: Instant, stage: Stage) {
        let ask = self.refreshed_by(at);
        let open = &mut self.opens[at];
        open.proves = None;
        if let Stage::On(_, task) = std::mem::replace(&mut open.stage, stage) {
            task.abort();
        }
        open.kept = Value::Null;
        if open.works.take().is_none() {
            return;
        }
        let (names, keep) = (std::mem::take(&mut open.names), open.keep);
        self.lose(&names, keep);
        if let Some(due) = ask.map(|ask| &self.due[ask]) {
            let (names, keep) = (due.names.clone(), due.keep);
            self.lose(&names, keep);
        }
        self.stand_in(at, now);
    }

    fn fall(&mut self, at: usize, why: Why) {
        let now = Instant::now();
        let open = &mut self.opens[at];
        open.proves = None;
        // One that waits with the others: a command can end that.
        let is_key = matches!(why, Why::End(End::Refused)) && self.one.waits.sends(&open.who);
        let wait = if is_key {
            self.one.waits.refused(&open.who);
            Duration::ZERO
        } else {
            open.wait(&why, now)
        };
        self.opens[at].is_lost = matches!(&why, Why::End(end) if end.is_loss());
        self.opens[at].not_before = now + wait;
        self.close(at, now, Stage::Closed(now + wait));
        let (down, line) = match why {
            Why::End(end) => {
                let shows = match &end {
                    End::No(no) => no.certificate().map(str::to_string),
                    _ => None,
                };
                let say = end.plain();
                (Down { say, shows }, end.log())
            }
            Why::Script(why) => {
                let Wrong { mut say, log, .. } = Wrong::script(&why);
                if matches!(why, Trouble::Kept(_)) {
                    say = "Too much data for a live connection.".into();
                }
                (Down { say, shows: None }, log)
            }
        };
        let open = &mut self.opens[at];
        open.down = Some(down);
        if let Some(line) = line.map(|line| format!("{}: {line}", open.name)) {
            self.write(line);
        }
        self.say();
    }

    /// The PC woke up. The other side let go of what was open long ago, and that isn't always heard here: some would wait for it without an
    /// end. So each is opened again, but for those that wait because of a key or their own mistake.
    pub(super) fn open_again(&mut self, now: Instant) {
        // A call that it slept through seems to have taken hours, and the next one would wait for four times as long.
        self.next_call = now;
        for at in 0..self.opens.len() {
            let open = &mut self.opens[at];
            open.calm_call = now;
            if !open.goes_again() {
                continue;
            }
            (open.tries, open.not_before) = (0, now);
            self.close(at, now, Stage::Closed(now));
        }
    }

    /// The helper did something by itself: what the script had of any of them can't be trusted.
    pub(super) fn all_fall(&mut self, why: &Trouble) {
        for at in 0..self.opens.len() {
            if matches!(self.opens[at].stage, Stage::On(..)) {
                self.fall(at, Why::Script(why.clone()));
            }
        }
    }

    /// What there is to say of one that doesn't work, with what is done instead, and the certificate that nobody accepted. One that
    /// nothing stands in for comes first.
    pub(super) fn down(&self) -> Option<(String, Option<&str>)> {
        let all = self.opens.iter();
        let all = all.filter_map(|open| Some((open.is_down()?, self.every(open))));
        let (down, every) = all.min_by_key(|(_, every)| every.is_some())?;
        let instead = match every.map(|every| every.as_secs()) {
            None => "Retrying automatically.".into(),
            Some(0 | 1) => "Reading every second.".into(),
            Some(seconds @ 2..=119) => format!("Reading every {seconds} seconds."),
            Some(seconds) => format!("Reading every {} minutes.", seconds / 60),
        };
        let say = format!("{} {instead}", down.say);
        Some((say, down.shows.as_deref()))
    }

    /// Whether something stands in for one that doesn't work.
    pub(super) fn is_stood_in_for(&self) -> bool {
        let mut down = self.opens.iter().filter(|open| open.is_down().is_some());
        down.any(|open| self.every(open).is_some())
    }

    /// How often what stands in for it is done, when something does.
    fn every(&self, open: &Open) -> Option<Duration> {
        let own = self.due.iter();
        let own = own.filter(|due| due.when_down.as_ref() == Some(&open.name));
        own.map(|due| due.every).min()
    }
}

#[test]
fn a_lost_one_is_opened_again_later_each_time_and_a_refused_key_much_later() {
    let plugin = serde_json::json!({ "live": { "changes": { "kind": "websocket" } } });
    let now = Instant::now();
    let mut open = all(&plugin, "box", now).remove(0);
    let is_about = |wait: Duration, seconds: u64| {
        let share = wait.as_secs_f32() / Duration::from_secs(seconds).as_secs_f32();
        (0.79..1.21).contains(&share)
    };
    let lost = || Why::End(End::Lost);
    for seconds in [1, 2, 5, 15, 30, 60, 60] {
        assert!(is_about(open.wait(&lost(), now), seconds), "{seconds}");
    }
    // It went well for a while, and then not for long enough.
    open.works = Some(now);
    assert!(is_about(open.wait(&lost(), now + GOOD), 1));
    assert!(is_about(open.wait(&lost(), now + GOOD / 2), 2));
    let refused = || Why::End(End::Refused);
    let waits: Vec<_> = (0..8).map(|_| open.wait(&refused(), now)).collect();
    assert_eq!(waits[..3], [REFUSED, REFUSED * 2, REFUSED * 4]);
    assert_eq!(waits[7], DAY);
    let unsure = || Why::End(End::Unsure);
    let waits: Vec<_> = (0..7).map(|_| open.wait(&unsure(), now)).collect();
    assert_eq!(waits[..3], [QUIET, QUIET * 2, QUIET * 4]);
    assert_eq!(waits[6], REFUSED);
}

#[tokio::test]
async fn a_wake_opens_what_is_open_or_lost_and_forgets_no_refusal() {
    let plugin = serde_json::json!({ "live": { "changes": { "kind": "websocket" } } });
    let now = Instant::now();
    let mut open = all(&plugin, "box", now).remove(0);
    let on = |line| Stage::On(Arc::new(line), tokio::spawn(async {}).abort_handle());
    open.stage = on(Line::default());
    assert!(open.goes_again());
    // It has come, and nobody has read it yet.
    for (end, goes) in [
        (End::Lost, true),
        (End::Refused, false),
        (End::Forbidden, false),
        (End::Unsure, false),
        (End::Large, false),
    ] {
        open.stage = on(Line::ended(end.clone()));
        assert_eq!(open.goes_again(), goes, "{end:?}");
    }
    open.stage = Stage::Closed(now + REFUSED);
    assert!(!open.goes_again());
    open.is_lost = true;
    assert!(open.goes_again());
}

#[test]
fn it_stays_open_for_a_history_that_goes_on_unseen() {
    let plugin = |values: Value| serde_json::json!({ "values": values });
    let watched = ["reading.*".to_string()];
    let is_open = |values| has_history(&plugin(values), &watched);
    assert!(is_open(serde_json::json!({ "load": { "history": true } })));
    assert!(is_open(
        serde_json::json!({ "rooms": { "fields": { "temp": { "history": true } } } })
    ));
    assert!(!is_open(
        serde_json::json!({ "load": {}, "reading.*": { "history": true } })
    ));
}
