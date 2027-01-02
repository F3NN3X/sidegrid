//! Readings from before Sidegrid measured, as a server kept them and a plugin handed them over once. They are kept as they came, in a row
//! of their own for each value, and become steps only when somebody reads them: as steps they would be in every row of the history, beside
//! all other values. They end where the first own reading of their value is, also when the PC was off after it. Each holds until the next
//! one, and no longer than it is said to, so what is missing between two stays a gap.
use super::recent::{STEP, Step};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Older ones than this are not kept.
pub const OLDEST: u64 = 30 * 24 * 3600 * 1000;
/// So many values of one connection can have some, and so many of them can there be. Each takes 12 bytes.
pub const NAMES: usize = 100;
pub const READINGS: usize = 30_000;

/// The readings of one value, in the order of time. None: from there on nothing is known.
pub struct Earlier {
    pub name: Arc<str>,
    pub readings: Vec<(u64, Option<f32>)>,
}

/// What came of handing some over.
#[derive(Debug, Default, PartialEq)]
pub struct Handed {
    /// So many were of a value that is measured.
    pub known: usize,
    /// Why the others, or some of these, were left out.
    pub left: Vec<&'static str>,
}

/// As they are in their row: how long each holds, and where all of them end.
pub struct Kept {
    pub holds: u64,
    pub until: u64,
    pub readings: Vec<(u64, Option<f32>)>,
}

pub fn packed(readings: &[(u64, Option<f32>)]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(readings.len() * 12);
    for (at, number) in readings {
        bytes.extend_from_slice(&at.to_le_bytes());
        bytes.extend_from_slice(&number.unwrap_or(f32::NAN).to_le_bytes());
    }
    bytes
}

pub fn unpacked(bytes: &[u8]) -> Vec<(u64, Option<f32>)> {
    let one = |bytes: &[u8; 12]| {
        let (at, number) = bytes.split_at(8);
        let at = u64::from_le_bytes(at.try_into().unwrap_or_default());
        let number = f32::from_le_bytes(number.try_into().unwrap_or_default());
        (at, Some(number).filter(|n| !n.is_nan()))
    };
    bytes.as_chunks::<12>().0.iter().map(one).collect()
}

/// What of one step is known.
struct Part {
    low: f32,
    high: f32,
    sum: f64,
    /// For how many milliseconds.
    lasts: u64,
}

impl Kept {
    /// The steps of this length that begin from then on, each from the readings that hold in it.
    pub fn steps(&self, from: u64, now: u64, length: u64) -> Vec<Step> {
        let (from, to) = (from.next_multiple_of(length), self.until.min(now));
        let mut steps = BTreeMap::<u64, Part>::new();
        let ends = self.readings.iter().skip(1).map(|(at, _)| *at).chain([to]);
        for ((at, number), next) in self.readings.iter().zip(ends) {
            let Some(number) = *number else {
                continue;
            };
            let end = next.min(at + self.holds).min(to);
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
        let one = |(start, part): (u64, Part)| Step {
            start,
            low: part.low,
            mean: (part.sum / part.lasts as f64) as f32,
            high: part.high,
            weight: part.lasts.div_ceil(STEP) as u32,
            was: None,
        };
        steps.into_iter().map(one).collect()
    }
}
