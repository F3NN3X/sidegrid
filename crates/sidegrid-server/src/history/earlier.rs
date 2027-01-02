//! Readings from before Sidegrid measured, as a server kept them and a plugin handed them over once. They go only where nothing was
//! measured: before the first own reading of each value, and never after it, also not into a time in which the PC was off. Each holds
//! until the next one, and no longer than it is said to, so what is missing between two stays a gap.
use super::db::{FIVE, TENS_FOR, Three};
use super::recent::{MINUTE, STEP};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// Older ones than this are not kept.
pub const OLDEST: u64 = 30 * 24 * 60 * MINUTE;

/// The readings of one value, in the order of time. None: from there on nothing is known.
pub struct Earlier {
    pub name: Arc<str>,
    pub readings: Vec<(u64, Option<f32>)>,
}

/// What is to be written, by the beginning of each row. A value is there by its place among the names.
#[derive(Default)]
pub struct Rows {
    pub names: Vec<Arc<str>>,
    /// Which of the six steps of the minute it is.
    pub tens: BTreeMap<u64, Vec<(usize, usize, Three)>>,
    /// Of how many steps of ten seconds it is made.
    pub fives: BTreeMap<u64, Vec<(usize, u8, Three)>>,
}

/// What of one step is known.
struct Part {
    low: f32,
    high: f32,
    sum: f64,
    /// For how many milliseconds.
    lasts: u64,
}

/// The steps of this length between two times, each from the readings that hold in it.
fn steps(
    readings: &[(u64, Option<f32>)],
    (from, to): (u64, u64),
    holds: u64,
    length: u64,
) -> BTreeMap<u64, Part> {
    let mut steps = BTreeMap::<u64, Part>::new();
    let ends = readings.iter().skip(1).map(|(at, _)| *at).chain([to]);
    for ((at, number), next) in readings.iter().zip(ends) {
        let Some(number) = *number else {
            continue;
        };
        let end = next.min(at + holds).min(to);
        let mut start = (*at).max(from);
        while start < end {
            let step = start / length * length;
            let until = end.min(step + length);
            let lasts = until - start;
            let part = steps.entry(step).or_insert(Part {
                low: number,
                high: number,
                sum: 0.0,
                lasts: 0,
            });
            part.low = part.low.min(number);
            part.high = part.high.max(number);
            part.sum += f64::from(number) * lasts as f64;
            part.lasts += lasts;
            start = until;
        }
    }
    steps
}

impl Part {
    fn numbers(&self) -> Three {
        [self.low, (self.sum / self.lasts as f64) as f32, self.high]
    }
}

/// `first`: when the first own reading of a value was. The last day goes in steps of ten seconds, and what is older in steps of five
/// minutes, as that of Sidegrid itself.
pub fn rows(all: &[Earlier], holds: u64, now: u64, first: &HashMap<String, u64>) -> Rows {
    let mut rows = Rows::default();
    let oldest = (now - OLDEST).next_multiple_of(FIVE);
    let day = (now - TENS_FOR).next_multiple_of(FIVE);
    for (place, own) in all.iter().enumerate() {
        rows.names.push(Arc::clone(&own.name));
        // The step that goes on now is Sidegrid's own, also when its first reading comes a moment later.
        let end = first.get(&*own.name).map_or(now, |first| now.min(*first)) / STEP * STEP;
        let end = end.min(now - STEP);
        let fives = (oldest, day.min(end / FIVE * FIVE));
        for (start, part) in steps(&own.readings, fives, holds, FIVE) {
            let count = part.lasts.div_ceil(STEP) as u8;
            let row = rows.fives.entry(start).or_default();
            row.push((place, count, part.numbers()));
        }
        for (start, part) in steps(&own.readings, (day, end), holds, STEP) {
            let row = start / MINUTE * MINUTE;
            let at = ((start - row) / STEP) as usize;
            let row = rows.tens.entry(row).or_default();
            row.push((place, at, part.numbers()));
        }
    }
    rows
}
