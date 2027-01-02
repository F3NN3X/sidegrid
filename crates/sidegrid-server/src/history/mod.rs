//! What the values were: every reading for a quarter of an hour, ten seconds as one for a day, and five minutes as one for thirty
//! days, each with its lowest and highest.
//!
//! The readings themselves are in memory, and only written when the server stops: on the disk they would be most of what is
//! written. The rest is written once a minute. A clock that was put back, or a PC that slept, leaves a gap.
mod db;
mod earlier;
mod points;
mod recent;
#[cfg(test)]
mod tests;

pub use earlier::{Earlier, Handed, OLDEST};
pub use recent::NOT_SET;

use crate::store::{Store, disk};
use crate::{clock, lock, log};
use db::{Db, FIVE, Reader, TENS_FOR, Trouble};
use points::Read;
use recent::{MINUTE, READINGS, Recent, SECOND, STEP, Step, Track};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;

const FILE: &str = "state/history.db";
/// Of the databases that were set aside, as many stay.
const ASIDE: usize = 3;
/// A broken one that can't be moved is tried again after this.
const STUCK: Duration = Duration::from_secs(3600);
/// How many minutes there are between two looks at the oldest rows, and at the names.
const TIDY: u32 = 10;
const TIDY_NAMES: u32 = 24 * 60;
/// A clock that is this far from where it should be was set.
const UNEVEN: u64 = MINUTE;
/// A clock that went on evenly for this long is right: what lies after it never was.
const RIGHT: Duration = Duration::from_secs(24 * 3600);
/// At once. A third one waits.
const READERS: usize = 2;

/// What only the thread that writes needs.
#[derive(Default)]
struct Kept {
    /// None when it can't be used now.
    db: Option<Db>,
    /// When a broken one could not be moved, and why.
    stuck: Option<(Duration, String)>,
    /// How often it was written.
    minutes: u32,
    /// The clock when it was last written, beside one that nobody can set, and since when they go on alike.
    clock: Option<(u64, Duration)>,
    even: Duration,
}

pub struct History {
    store: Arc<Store>,
    recent: Mutex<Recent>,
    kept: Mutex<Kept>,
    began: Instant,
    /// For who asks for a span.
    pub readers: Semaphore,
}

impl History {
    pub fn open(store: Arc<Store>) -> Self {
        let history = Self {
            store,
            recent: Mutex::default(),
            kept: Mutex::default(),
            began: Instant::now(),
            readers: Semaphore::new(READERS),
        };
        let opened = history.usable(&mut lock(&history.kept), Duration::ZERO);
        history.say(opened);
        history
    }

    fn file(&self) -> PathBuf {
        self.store.root().join(FILE)
    }

    /// Keeps readings of this time, in milliseconds since 1970. None for a value that is empty.
    pub fn record(&self, at: u64, readings: &[(Arc<str>, Option<f64>)]) {
        lock(&self.recent).record(at, readings);
    }

    /// Opens the database unless it is. One that is broken makes room for a new one.
    fn usable(&self, kept: &mut Kept, went: Duration) -> Result<(), Trouble> {
        if kept.db.is_some() {
            return Ok(());
        }
        if let Some((when, why)) = &kept.stuck
            && went.saturating_sub(*when) < STUCK
        {
            return Err(Trouble::Not(why.clone()));
        }
        kept.stuck = None;
        let opened = match self.open_db() {
            Err(Trouble::Broken(why)) => {
                if let Err(why) = self.put_aside(&why) {
                    kept.stuck = Some((went, why.clone()));
                    return Err(Trouble::Not(why));
                }
                self.open_db()?
            }
            opened => opened?,
        };
        kept.db = Some(opened);
        Ok(())
    }

    fn open_db(&self) -> Result<Db, Trouble> {
        let file = self.file();
        if disk::has_link(self.store.root(), &file) {
            return Err(Trouble::Not("a link leads to its file".into()));
        }
        let mut db = Db::open(&file)?;
        let (last, readings) = (db.last()?, db.take_readings()?);
        let mut recent = lock(&self.recent);
        recent.go_on_from(last);
        for (name, ring) in readings {
            recent.go_on_from(ring.last());
            recent.put(&name, ring);
        }
        Ok(db)
    }

    fn put_aside(&self, why: &str) -> Result<(), String> {
        let file = self.file();
        for end in ["-wal", "-shm"] {
            let mut beside = file.clone().into_os_string();
            beside.push(end);
            let _ = std::fs::remove_file(beside);
        }
        let why = format!("Started fresh history because previous data was damaged ({why}).");
        let moved = self.store.put_aside(&file, &why, ASIDE);
        moved.map_err(|e| format!("its file is damaged, and can't be put aside ({e})"))
    }

    /// The user hears of it in the status, and the log once.
    fn say(&self, done: Result<(), Trouble>) {
        let why = done.err().map(|trouble| match trouble {
            Trouble::Broken(why) | Trouble::Not(why) => {
                format!("History isn't being saved. Check that the disk has space. Sidegrid tries again by itself. Details: {why}.")
            }
        });
        if let Some(why) = &why
            && !self.store.notes().contains(why)
        {
            log::say(why);
        }
        self.store.note("history", why.as_deref());
        let too_many = lock(&self.recent).too_many;
        let too_many = too_many.then_some("There are more values than Sidegrid can keep history for, so some have none. To make room, remove connections you don't need in Data sources.");
        self.store.note("history-names", too_many);
    }

    /// Writes what is whole. At the end also what isn't, and the readings themselves. `went` is the time by a clock that can't be set.
    fn write(&self, now: u64, went: Duration, end: bool) {
        let mut kept = lock(&self.kept);
        let done = self.try_write(&mut kept, now, went, end);
        if done.is_err() {
            // The next minute tries it from the start.
            kept.db = None;
        }
        self.say(done);
    }

    fn try_write(
        &self,
        kept: &mut Kept,
        now: u64,
        went: Duration,
        end: bool,
    ) -> Result<(), Trouble> {
        let should = kept
            .clock
            .replace((now, went))
            .map(|(clock, before)| clock + went.saturating_sub(before).as_millis() as u64);
        if should.is_some_and(|should| should.abs_diff(now) > UNEVEN) {
            kept.even = went;
        }
        self.usable(kept, went)?;
        let is_right = went.saturating_sub(kept.even) >= RIGHT;
        let Some(db) = &mut kept.db else {
            return Ok(());
        };
        let steps = lock(&self.recent).steps(now, end);
        db.write(&steps, now)?;
        lock(&self.recent).written(&steps);
        if end {
            let recent = lock(&self.recent);
            let all = recent.tracks().map(|(name, track)| (name, &track.readings));
            return db.keep_readings(all);
        }
        kept.minutes += 1;
        if kept.minutes % TIDY == 1 {
            db.tidy(now, is_right)?;
        }
        if kept.minutes % TIDY_NAMES == TIDY {
            db.tidy_names()?;
        }
        Ok(())
    }

    /// Closes the database, which puts everything in the one file.
    pub fn close(&self) {
        lock(&self.kept).db = None;
    }

    /// The readings of a value over the time until now. `keep` is how long one lasts: after that there is a gap.
    /// `above` asks for how long it was more than that.
    pub fn read(
        &self,
        name: &str,
        span: Duration,
        keep: Option<Duration>,
        above: Option<f64>,
    ) -> Read {
        let (span, now) = (span.as_millis() as u64, clock::millis());
        let mut read = self.read_at(name, span, now, keep);
        read.above = above.and_then(|limit| self.above_at(name, (span, now), keep, limit));
        read
    }

    /// For how many seconds a value was above a limit, by its steps of ten seconds. None without any reading, and for a span that is
    /// longer than those are kept for. What nobody read, as while the PC was off, counts for nothing.
    fn above_at(
        &self,
        name: &str,
        (span, now): (u64, u64),
        keep: Option<Duration>,
        limit: f64,
    ) -> Option<u64> {
        if span > TENS_FOR {
            return None;
        }
        let steps = self.tens(name, now.saturating_sub(span), now);
        if steps.is_empty() {
            return None;
        }
        // A reading holds until the next one, but no longer than it is believed.
        let lasts = keep.map_or(FIVE, |keep| keep.as_millis() as u64).max(STEP);
        let ends = steps.iter().skip(1).map(|s| s.start).chain([now]);
        let of = steps.iter().zip(ends);
        let of = of.filter(|(step, _)| f64::from(step.mean) > limit);
        let all: u64 = of
            .map(|(step, end)| end.saturating_sub(step.start).min(lasts))
            .sum();
        Some(all / SECOND)
    }

    /// The steps of ten seconds from then on: what is written, and what isn't yet.
    fn tens(&self, name: &str, from: u64, now: u64) -> Vec<Step> {
        // First, or what is written meanwhile would be in neither.
        let recent = lock(&self.recent).track(name).cloned().unwrap_or_default();
        let reader = self.reader();
        let tens = reader.as_ref().map(|r| r.tens(name, from, now));
        let mut tens = tens.and_then(Result::ok).unwrap_or_default();
        join_recent(&mut tens, &recent, from, now);
        before(reader.as_ref(), name, (from, now), STEP, tens)
    }

    fn reader(&self) -> Option<Reader> {
        let file = self.file();
        let is_ours = !disk::has_link(self.store.root(), &file) && file.is_file();
        is_ours.then(|| Reader::open(&file).ok()).flatten()
    }

    fn read_at(&self, name: &str, span: u64, now: u64, keep: Option<Duration>) -> Read {
        let from = now.saturating_sub(span);
        // First, or what is written meanwhile would be in neither.
        let recent = lock(&self.recent).track(name).cloned();
        let recent = recent.unwrap_or_default();
        let reader = self.reader();
        let mut steps = Vec::new();
        let each = if span <= READINGS {
            1
        } else if span <= TENS_FOR {
            STEP
        } else {
            FIVE
        };
        // Where the coarser steps end, the finer ones go on.
        let mut from_tens = from;
        if each == FIVE {
            let fives = reader.as_ref().map(|r| r.fives(name, from, now));
            steps = fives.and_then(Result::ok).unwrap_or_default();
            from_tens = steps.last().map_or(from, |s| s.start + FIVE);
        }
        let tens = reader.as_ref().map(|r| r.tens(name, from_tens, now));
        let mut tens = tens.and_then(Result::ok).unwrap_or_default();
        join_recent(&mut tens, &recent, from_tens, now);
        if each != FIVE {
            tens = before(reader.as_ref(), name, (from, now), STEP, tens);
        }
        if span <= READINGS {
            let own = recent.readings.iter();
            let own = own.filter(|(at, _)| (from..=now).contains(at));
            let own = own.map(|(at, n)| Step {
                start: at,
                low: n,
                mean: n,
                high: n,
                weight: 1,
                was: None,
            });
            let own: Vec<Step> = own.collect();
            let first = own.first().map_or(now + STEP, |s| s.start);
            let before = tens.into_iter().filter(|s| s.start + STEP <= first);
            steps.extend(before.map(|s| Step {
                weight: (STEP / SECOND) as u32,
                ..s
            }));
            steps.extend(own);
        } else {
            steps.extend(tens);
        }
        if each == FIVE {
            steps = before(reader.as_ref(), name, (from, now), FIVE, steps);
        }
        let keep = keep.map(|keep| keep.as_millis() as u64);
        points::read(name, (from, now), each, keep, &steps)
    }

    /// Every reading of a value that is still in memory, in the order of time. None where it became empty.
    pub fn readings(&self, name: &str) -> Vec<(u64, Option<f64>)> {
        let recent = lock(&self.recent);
        let all = recent.track(name).map(|track| track.readings.iter());
        // 80.1 is kept as the nearest there is in half the room: its shortest text gives it back.
        let whole = |n: f32| n.to_string().parse().ok().filter(|n: &f64| !n.is_nan());
        all.into_iter()
            .flatten()
            .map(|(at, n)| (at, whole(n)))
            .collect()
    }

    /// Takes everything away, in memory and on the disk.
    pub fn clear(&self) -> Result<(), String> {
        self.take_away(Db::clear, Recent::clear)
    }

    /// The same for the values with these names. All others keep theirs.
    pub fn forget(&self, is_it: &dyn Fn(&str) -> bool) -> Result<(), String> {
        self.take_away(|db| db.forget(is_it), |recent| recent.forget(is_it))
    }

    /// Keeps readings from before Sidegrid measured: see [`earlier`]. Only of values that are measured now, which has an end already.
    /// `may` is asked when nobody else can write any more.
    pub fn hand_over(
        &self,
        source: &str,
        all: &[Earlier],
        holds: Duration,
        may: &dyn Fn() -> bool,
    ) -> Result<Handed, String> {
        self.hand_over_at(source, all, holds, (clock::millis(), may))
    }

    fn hand_over_at(
        &self,
        source: &str,
        all: &[Earlier],
        holds: Duration,
        (now, may): (u64, &dyn Fn() -> bool),
    ) -> Result<Handed, String> {
        let why = |trouble: Trouble| match trouble {
            Trouble::Broken(why) | Trouble::Not(why) => why,
        };
        // Before what is written, or what is written meanwhile would be in neither.
        let mut first: HashMap<&str, u64> = {
            let recent = lock(&self.recent);
            let of = |own: &Earlier| recent.track(&own.name).and_then(Track::first);
            let of = all.iter().map(|own| (&*own.name, of(own)));
            of.filter_map(|(name, at)| Some((name, at?))).collect()
        };
        // A large history takes a while to look through, and nobody has to wait for that.
        let reader = self.reader().ok_or("its file can't be read")?;
        let written = reader.first(first.keys().copied()).map_err(why)?;
        drop(reader);
        for (name, at) in written {
            first.entry(name).and_modify(|own| *own = at.min(*own));
        }
        let mut kept = lock(&self.kept);
        if !may() {
            return Err("the connection is over".into());
        }
        self.usable(&mut kept, self.began.elapsed()).map_err(why)?;
        let Some(db) = &mut kept.db else {
            return Err("its file can't be used".into());
        };
        let handed = db.hand_over(source, all, (holds.as_millis() as u64, now), &first);
        handed.map_err(|trouble| {
            // The next minute tries it from the start.
            kept.db = None;
            why(trouble)
        })
    }

    fn take_away(
        &self,
        on_disk: impl FnOnce(&mut Db) -> Result<(), Trouble>,
        in_memory: impl FnOnce(&mut Recent),
    ) -> Result<(), String> {
        let mut kept = lock(&self.kept);
        let usable = self.usable(&mut kept, self.began.elapsed());
        let done = usable.and_then(|()| kept.db.as_mut().map_or(Ok(()), on_disk));
        done.map_err(|trouble| match trouble {
            Trouble::Broken(why) | Trouble::Not(why) => why,
        })?;
        in_memory(&mut lock(&self.recent));
        Ok(())
    }
}

/// The steps, with what was handed over from before the first of them.
fn before(
    reader: Option<&Reader>,
    name: &str,
    (from, now): (u64, u64),
    length: u64,
    own: Vec<Step>,
) -> Vec<Step> {
    let kept = reader.and_then(|reader| reader.earlier(name).ok().flatten());
    let Some(kept) = kept else {
        return own;
    };
    let mut steps = kept.steps(from, now, length);
    steps.extend(own);
    // Five minutes in which the own readings begin are there twice, each with its part.
    steps.sort_by_key(|step| step.start);
    steps
}

/// Puts what isn't written yet to the steps that are.
fn join_recent(tens: &mut Vec<Step>, recent: &Track, from: u64, now: u64) {
    let own = recent.all_steps();
    let own: Vec<_> = own.filter(|s| (from..=now).contains(&s.start)).collect();
    // One that went on after a new start is instead of its first half.
    let half = |s: &Step| {
        own.iter()
            .any(|o| o.start == s.start && o.was == Some(s.numbers()))
    };
    tens.retain(|s| !half(s));
    tens.extend(own);
    // What was written first stays the first.
    tens.sort_by_key(|s| s.start);
    tens.dedup_by_key(|s| s.start);
}

/// The thread that writes. There is no other.
pub struct Writer {
    stop: Sender<()>,
    thread: JoinHandle<()>,
}

impl Writer {
    pub fn start(history: Arc<History>) -> Self {
        let (stop, stopped) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            loop {
                // A second into each minute, when the last one is whole.
                let wait = MINUTE - clock::millis() % MINUTE + SECOND;
                let waited = stopped.recv_timeout(Duration::from_millis(wait));
                let end = !matches!(waited, Err(RecvTimeoutError::Timeout));
                let write = || history.write(clock::millis(), history.began.elapsed(), end);
                // The log has why already.
                if catch_unwind(AssertUnwindSafe(write)).is_err() {
                    history.close();
                    let why =
                        "Saving history stopped for a moment. Sidegrid starts it again by itself.";
                    history.store.note("history", Some(why));
                }
                if end {
                    history.close();
                    return;
                }
            }
        });
        Self { stop, thread }
    }

    /// Writes the last of it.
    pub fn stop(self) {
        drop(self.stop);
        let _ = self.thread.join();
    }
}
