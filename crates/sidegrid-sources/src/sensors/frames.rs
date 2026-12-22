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

    /// One reading of the frame time, from a plugin that has no table.
    pub fn one(&mut self, took: f64, now: Instant) {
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
}
