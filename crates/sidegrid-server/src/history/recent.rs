//! The last quarter of an hour in memory: every reading, and what of it isn't in the database yet.
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

pub const SECOND: u64 = 1000;
pub const MINUTE: u64 = 60 * SECOND;
/// What the readings are joined into first.
pub const STEP: u64 = 10 * SECOND;
/// Every reading is kept this long.
pub const READINGS: u64 = 15 * MINUTE;
/// As many steps wait for a database that can't be written to: as far back as the readings go.
const WAITING: usize = (READINGS / STEP) as usize;
/// A clock that was put back by less than this has the history wait until it is past where it was. By more, it goes on from there.
pub const PUT_BACK: u64 = 10 * MINUTE;
/// The first of January 2026. A clock that says it is before that isn't set.
pub const NOT_SET: u64 = 1_767_225_600_000;
/// As many names have a history.
const MOST: usize = 2000;
/// A name that had no reading for this many minutes leaves the memory.
const QUIET: u32 = 15;

/// The readings of some time as three numbers.
#[derive(Debug, Clone, Copy)]
pub struct Step {
    pub start: u64,
    pub low: f32,
    pub mean: f32,
    pub high: f32,
    /// How many steps of ten seconds are in it.
    pub weight: u32,
    /// What was written of it when the server stopped in the middle of it: this one has that too, and takes its place.
    pub was: Option<[f32; 3]>,
}

impl Step {
    pub fn numbers(&self) -> [f32; 3] {
        [self.low, self.mean, self.high]
    }
}

/// Readings in the order of time, of the last quarter of an hour. A number that is none is where the value became empty.
#[derive(Default, Clone)]
pub struct Ring {
    last: u64,
    /// The time by its lower half, which is enough for so short a while.
    readings: VecDeque<(u32, f32)>,
}

impl Ring {
    pub fn push(&mut self, at: u64, number: f32) {
        if self.last >= at && !self.readings.is_empty() {
            return;
        }
        let from = at.saturating_sub(READINGS);
        while self.iter().next().is_some_and(|(when, _)| when < from) {
            self.readings.pop_front();
        }
        self.last = at;
        self.readings.push_back((at as u32, number));
    }

    pub fn iter(&self) -> impl Iterator<Item = (u64, f32)> {
        let last = self.last;
        let whole = move |low: u32| last - u64::from((last as u32).wrapping_sub(low));
        self.readings.iter().map(move |(low, n)| (whole(*low), *n))
    }

    pub fn last(&self) -> u64 {
        self.last
    }

    fn is_empty(&self) -> bool {
        self.readings.back().is_none_or(|(_, n)| n.is_nan())
    }
}

#[derive(Default, Clone)]
pub struct Track {
    pub readings: Ring,
    /// What isn't written yet, and gets no more readings.
    steps: VecDeque<Step>,
    open: Option<(Step, u32)>,
    /// The minute of its last reading.
    heard: u32,
}

impl Track {
    fn record(&mut self, at: u64, number: f32, minute: u32) {
        if number.is_nan() {
            if !self.readings.is_empty() {
                self.readings.push(at, number);
            }
            return;
        }
        self.heard = minute;
        self.readings.push(at, number);
        self.add(at, number);
    }

    fn add(&mut self, at: u64, number: f32) {
        let start = at / STEP * STEP;
        self.close(|open| open != start);
        let first = Step {
            start,
            low: number,
            mean: number,
            high: number,
            weight: 1,
            was: None,
        };
        let (step, count) = self.open.get_or_insert((first, 0));
        *count += 1;
        step.low = step.low.min(number);
        step.high = step.high.max(number);
        step.mean += (number - step.mean) / *count as f32;
    }

    /// Goes on with the last step of the readings from before, which can have ended in the middle.
    fn go_on(&mut self) {
        let start = self.readings.last() / STEP * STEP;
        let own: Vec<_> = self
            .readings
            .iter()
            .filter(|(at, n)| *at >= start && !n.is_nan())
            .collect();
        own.into_iter()
            .for_each(|(at, number)| self.add(at, number));
        if let Some((step, _)) = &mut self.open {
            step.was = Some(step.numbers());
        }
    }

    fn close(&mut self, is_over: impl Fn(u64) -> bool) {
        if let Some((step, _)) = self.open.take_if(|(open, _)| is_over(open.start)) {
            self.steps.push_back(step);
            if self.steps.len() > WAITING {
                self.steps.pop_front();
            }
        }
    }

    /// When the first of its readings was that are still here.
    pub fn first(&self) -> Option<u64> {
        let readings = self.readings.iter().find(|(_, n)| !n.is_nan());
        let step = self.all_steps().next().map(|step| step.start);
        [readings.map(|(at, _)| at), step]
            .into_iter()
            .flatten()
            .min()
    }

    /// With the one that is still open.
    pub fn all_steps(&self) -> impl Iterator<Item = Step> {
        let open = self.open.map(|(step, _)| step);
        self.steps.iter().copied().chain(open)
    }
}

pub type Steps = Vec<(Arc<str>, Vec<Step>)>;

#[derive(Default)]
pub struct Recent {
    tracks: HashMap<Arc<str>, Track>,
    /// Nothing is recorded for a time before this, unless the clock was put back by much.
    last: u64,
    /// Since when the clock went on evenly.
    since: u64,
    /// The readings from before it jumped, for when it jumps back again soon.
    before: Option<(u64, HashMap<Arc<str>, Ring>)>,
    /// How often it was written.
    minute: u32,
    /// There were more names than can have a history.
    pub too_many: bool,
}

impl Recent {
    /// Goes on from what the database has.
    pub fn go_on_from(&mut self, last: u64) {
        self.last = self.last.max(last);
    }

    /// Takes back the readings from before the server was started again.
    pub fn put(&mut self, name: &str, readings: Ring) {
        let minute = self.minute;
        let track = self.tracks.entry(name.into()).or_insert_with(|| Track {
            heard: minute,
            ..Track::default()
        });
        if track.readings.readings.is_empty() {
            track.readings = readings;
            if track.open.is_none() {
                track.go_on();
            }
        }
    }

    pub fn record(&mut self, at: u64, readings: &[(Arc<str>, Option<f64>)]) {
        if at < NOT_SET {
            return;
        }
        if at + PUT_BACK <= self.last || at >= self.last + READINGS {
            self.jump(at);
        } else if at < self.last {
            return;
        }
        self.last = at;
        self.before.take_if(|_| at - self.since > READINGS);
        for (name, number) in readings {
            let number = number.map_or(f32::NAN, |n| n as f32);
            if let Some(track) = self.tracks.get_mut(name) {
                track.record(at, number, self.minute);
            } else if number.is_nan() {
                continue;
            } else if self.tracks.len() >= MOST {
                self.too_many = true;
            } else {
                let track = self.tracks.entry(Arc::clone(name)).or_default();
                track.record(at, number, self.minute);
            }
        }
    }

    /// The clock is somewhere else. Nothing that was is lost: a clock that was wrong for some minutes finds its readings again.
    fn jump(&mut self, at: u64) {
        let old = self.tracks.iter_mut().map(|(name, track)| {
            track.close(|_| true);
            (Arc::clone(name), std::mem::take(&mut track.readings))
        });
        let old = (self.last, old.collect());
        let before = self.before.replace(old);
        if let Some((last, rings)) = before
            && (last..last + READINGS).contains(&at)
        {
            for (name, ring) in rings {
                if let Some(track) = self.tracks.get_mut(&name) {
                    track.readings = ring;
                }
            }
        }
        self.since = at;
    }

    /// The steps that get no more readings, and at the end of the server all of them.
    pub fn steps(&mut self, now: u64, end: bool) -> Steps {
        let of = self.tracks.iter_mut().map(|(name, track)| {
            track.close(|open| end || open + STEP <= now || open > now);
            (Arc::clone(name), track.steps.iter().copied().collect())
        });
        of.filter(|(_, steps): &(_, Vec<_>)| !steps.is_empty())
            .collect()
    }

    /// The database has these now. What said nothing for long isn't needed any more.
    pub fn written(&mut self, steps: &Steps) {
        for (name, steps) in steps {
            let starts: HashSet<u64> = steps.iter().map(|s| s.start).collect();
            if let Some(track) = self.tracks.get_mut(name) {
                track.steps.retain(|s| !starts.contains(&s.start));
            }
        }
        self.minute += 1;
        let quiet =
            |t: &Track| t.steps.is_empty() && t.open.is_none() && self.minute - t.heard > QUIET;
        self.tracks.retain(|_, track| !quiet(track));
        self.too_many &= self.tracks.len() >= MOST;
    }

    pub fn track(&self, name: &str) -> Option<&Track> {
        self.tracks.get(name)
    }

    pub fn tracks(&self) -> impl Iterator<Item = (&Arc<str>, &Track)> {
        self.tracks.iter()
    }

    /// Takes away what is known of these.
    pub fn forget(&mut self, is_it: &dyn Fn(&str) -> bool) {
        self.tracks.retain(|name, _| !is_it(name));
        if let Some((_, before)) = &mut self.before {
            before.retain(|name, _| !is_it(name));
        }
    }

    pub fn clear(&mut self) {
        self.tracks.clear();
        self.before = None;
    }
}
