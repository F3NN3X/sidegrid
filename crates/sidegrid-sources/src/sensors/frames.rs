//! How long the frames of a game took, for the last minutes.
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// What can be asked for: the name of the value, and how far back it goes.
pub const SPANS: [(&str, Duration); 4] = [
    ("game.spread", Duration::from_secs(60)),
    ("game.spread.10s", Duration::from_secs(10)),
    ("game.spread.1m", Duration::from_secs(60)),
    ("game.spread.5m", LONGEST),
];
const LONGEST: Duration = Duration::from_secs(300);
/// The value with the frames one after the other: how far back it goes, and into how many stretches that is cut.
pub const EACH: &str = "game.frames";
const LAST: f64 = 10.0;
const STRETCHES: usize = 240;
/// Seconds between two frames that are no pause: the plugin's table can end a little before now, or be too short for a second.
const PAUSE: f64 = 1.0;
/// Five minutes at 660 frames a second. Of a game that is faster than that, the oldest go sooner.
const MOST: usize = 200_000;
/// So many frames have to be the same for two answers to be known to overlap.
const SURE: usize = 8;
/// Where each bar begins, in ms. Slower than 60 a second is worth a look, and than 30 a second it is bad.
const BARS: [f64; 19] = [
    0.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 25.0, 35.0,
    50.0, 100.0,
];
const SLOW: f64 = 18.0;
const BAD: f64 = 35.0;

#[derive(Debug, Default)]
pub struct Frames {
    /// When each came, and how long it took in ms.
    kept: VecDeque<(Instant, f64)>,
    /// The table of the last answer, and when that was.
    last: Option<(Vec<f64>, Instant)>,
}

impl Frames {
    /// The plugin's table of the newest frames, the oldest first. Most of them were in the last answer too, and count once.
    pub fn table(&mut self, table: &[f64], now: Instant) {
        let new = self.last.take().map_or(table.len(), |(last, at)| {
            let took = table.iter().sum::<f64>() / table.len().max(1) as f64;
            let since = now.duration_since(at).as_secs_f64() * 1000.0;
            new_in(&last, table, since / took)
        });
        let mut at = now;
        let mut fresh: Vec<(Instant, f64)> = Vec::with_capacity(new);
        for took in table[table.len() - new..].iter().rev() {
            fresh.push((at, *took));
            at = at
                .checked_sub(Duration::from_secs_f64(took / 1000.0))
                .unwrap_or(at);
        }
        self.kept.extend(fresh.into_iter().rev());
        self.last = Some((table.to_vec(), now));
        self.cut(now);
    }

    /// One reading of how long frames take now, for a program that doesn't give each: it stands for all of its second.
    pub fn reading(&mut self, took: f64, now: Instant) {
        self.kept.push_back((now, took));
        self.cut(now);
    }

    fn cut(&mut self, now: Instant) {
        let is_old = |(at, _): &(Instant, f64)| now.duration_since(*at) > LONGEST;
        while self.kept.len() > MOST || self.kept.front().is_some_and(is_old) {
            self.kept.pop_front();
        }
    }

    /// Nobody looks at them any more, so the next table is not held against the last.
    pub fn rest(&mut self) {
        self.last = None;
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The frames of the last `span`, by how long they took: from the fastest bar that has one to the slowest.
    pub fn spread(&self, span: Duration, now: Instant) -> Vec<Value> {
        let mut counts = [0_u32; BARS.len()];
        let own = self.kept.iter().rev();
        for (_, took) in own.take_while(|(at, _)| now.duration_since(*at) <= span) {
            counts[BARS.iter().rposition(|from| took >= from).unwrap_or(0)] += 1;
        }
        let all: u32 = counts.iter().sum();
        let first = counts.iter().position(|n| *n > 0);
        let last = counts.iter().rposition(|n| *n > 0);
        let (Some(first), Some(last)) = (first, last) else {
            return Vec::new();
        };
        (first..=last)
            .map(|i| {
                let share = f64::from(counts[i]) / f64::from(all) * 100.0;
                let mut row = json!({ "from": BARS[i], "share": (share * 100.0).round() / 100.0 });
                if BARS[i] >= SLOW {
                    row["state"] = if BARS[i] >= BAD { "danger" } else { "warning" }.into();
                }
                row
            })
            .collect()
    }

    /// The last ten seconds from the oldest, cut into stretches, each with its slowest frame in ms: so one slow frame always shows.
    /// Null where no frame was.
    pub fn each(&self, now: Instant) -> Vec<Value> {
        let ago = |at: Instant| now.duration_since(at).as_secs_f64();
        let mut slowest = [0.0_f64; STRETCHES];
        let place = |ago: f64| (LAST - ago) / LAST * STRETCHES as f64;
        let mut own = self.kept.iter().rev().peekable();
        while let Some((at, took)) = own.next_if(|(at, _)| ago(*at) < LAST) {
            let end = ago(*at);
            let mut start = end + took / 1000.0;
            if let Some(before) = own.peek().map(|(at, _)| ago(*at)) {
                start = if before - start < PAUSE {
                    start.max(before)
                } else {
                    start
                };
            }
            let last = (place(end).ceil() as usize).clamp(1, STRETCHES) - 1;
            let first = (place(start).max(0.0) as usize).min(last);
            for one in &mut slowest[first..=last] {
                *one = one.max(*took);
            }
        }
        if slowest.iter().all(|ms| *ms == 0.0) {
            return Vec::new();
        }
        let said = |ms: &f64| (*ms > 0.0).then(|| (ms * 100.0).round() / 100.0);
        slowest.iter().map(|ms| json!(said(ms))).collect()
    }
}

/// How many frames of a table were not in the last one. The end of the last is the beginning of this one. Where that is so in several
/// ways, because the frames are all alike, it is the one that is nearest to how many the time was enough for.
fn new_in(last: &[f64], table: &[f64], expected: f64) -> usize {
    let most = last.len().min(table.len());
    (SURE.min(most).max(1)..=most)
        .filter(|same| last[last.len() - same..] == table[..*same])
        .map(|same| table.len() - same)
        .min_by(|a, b| {
            let off = |n: usize| (n as f64 - expected).abs();
            off(*a).total_cmp(&off(*b))
        })
        .unwrap_or(table.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_that_comes_in_two_answers_counts_once() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let took: Vec<f64> = (0..200)
            .map(|n| 8.0 + f64::from(n * 7919 % 1009) / 100.0)
            .collect();
        let mut frames = Frames::default();
        frames.table(&took[..100], at(0));
        // The same again, with thirty new ones, and then nothing of the last any more.
        frames.table(&took[..100], at(500));
        frames.table(&took[30..130], at(1000));
        assert_eq!(frames.kept.len(), 130);
        // All alike: the time says how many are new.
        let mut frames = Frames::default();
        frames.table(&[10.0; 300], at(0));
        frames.table(&[10.0; 300], at(1000));
        assert_eq!(frames.kept.len(), 400);
        // All in one bar, and 10 ms is where a bar begins.
        let spread = frames.spread(Duration::from_secs(10), at(1000));
        assert_eq!(spread, [json!({ "from": 10.0, "share": 100.0 })]);
        assert!(frames.spread(LONGEST, at(400_000)).is_empty());
    }

    #[test]
    fn one_slow_frame_shows_among_the_quick_ones() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut frames = Frames::default();
        // Two thousand frames in eight seconds, and one of them took 60 ms.
        for second in 0..8_u64 {
            let mut table: Vec<f64> = (0..250).map(|n| 3.9 + f64::from(n % 7) / 100.0).collect();
            if second == 5 {
                table[100] = 60.0;
            }
            frames.last = None;
            frames.table(&table, at(second * 1000));
        }
        let each = frames.each(at(7000));
        assert_eq!(each.len(), STRETCHES);
        let slow = each.iter().filter(|ms| **ms == json!(60.0)).count();
        // As wide as it was long.
        assert!((1..=3).contains(&slow), "{slow} stretches");
        // Two seconds before the first frame there was none, and between them there is no hole.
        assert_eq!((&each[0], &each[40]), (&Value::Null, &Value::Null));
        assert!(each[60..].iter().all(Value::is_number));
        // It stands still since.
        let still = frames.each(at(12_000));
        assert!(still[239].is_null() && still[0].is_number());
        assert!(frames.each(at(17_000)).is_empty());
    }

    #[test]
    fn each_span_has_the_shares_of_its_own_frames() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut frames = Frames::default();
        // Four frames each time: a slow one long ago, a bad one half a minute ago, and now only good ones.
        frames.table(&[8.5, 8.6, 8.7, 20.5], at(0));
        frames.table(&[8.1, 8.2, 8.3, 60.0], at(170));
        frames.table(&[8.0, 8.4, 9.1, 9.9], at(200));
        let shares = |name: &str| {
            let (_, span) = SPANS.into_iter().find(|(one, _)| *one == name).unwrap();
            let rows = frames.spread(span, at(200));
            let some = rows.into_iter().filter(|row| row["share"] != 0.0);
            some.collect::<Vec<_>>()
        };
        let good = |eight: f64, nine: f64| {
            [
                json!({ "from": 8.0, "share": eight }),
                json!({ "from": 9.0, "share": nine }),
            ]
        };
        let bad = |share: f64| json!({ "from": 50.0, "share": share, "state": "danger" });
        assert_eq!(shares("game.spread.10s"), good(50.0, 50.0));
        let minute = [good(62.5, 25.0).as_slice(), &[bad(12.5)]].concat();
        assert_eq!(shares("game.spread.1m"), minute);
        assert_eq!(shares("game.spread"), minute);
        let slow = json!({ "from": 20.0, "share": 8.33, "state": "warning" });
        let all = [good(66.67, 16.67).as_slice(), &[slow, bad(8.33)]].concat();
        assert_eq!(shares("game.spread.5m"), all);
    }
}
