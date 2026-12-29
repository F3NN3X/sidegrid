//! The readings of a span as at most 600 points, with a gap where there were none.
use super::recent::Step;
use serde::Serialize;

/// As many steps there are, which leaves room for the one that is cut off at each end.
const MOST: u64 = 598;

/// When a point begins, and its lowest, mean and highest: null in a gap.
type Point = (u64, f32, f32, f32);

/// `WireHistory`. What is no number is written as null.
#[derive(Debug, Serialize)]
pub struct Read {
    pub name: String,
    pub from: u64,
    pub to: u64,
    pub step: u64,
    pub points: Vec<Point>,
    pub min: f32,
    pub mean: f32,
    pub max: f32,
    /// For how many seconds it was above what was asked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub above: Option<u64>,
}

/// Several steps as one, each as much of it as it weighs.
struct Sum {
    low: f32,
    high: f32,
    sum: f64,
    weight: u64,
}

impl Sum {
    const NONE: Self = Self {
        low: f32::NAN,
        high: f32::NAN,
        sum: 0.0,
        weight: 0,
    };

    fn add(&mut self, step: &Step) {
        if !step.mean.is_nan() {
            self.low = self.low.min(step.low);
            self.high = self.high.max(step.high);
            self.sum += f64::from(step.mean) * f64::from(step.weight);
            self.weight += u64::from(step.weight);
        }
    }

    /// No number when there was none.
    fn mean(&self) -> f32 {
        (self.sum / self.weight as f64) as f32
    }
}

/// Joins steps, in the order of time. `each` is how long the longest of them is. Without a reading for longer than `keep` there is a
/// gap; a value that has none lasts until the next.
pub fn read(
    name: &str,
    (from, to): (u64, u64),
    each: u64,
    keep: Option<u64>,
    steps: &[Step],
) -> Read {
    let length = (to - from).div_ceil(MOST).next_multiple_of(each);
    let gap = keep.map_or(u64::MAX, |keep| keep.max(length + length / 2));
    let mut points = Vec::<Point>::new();
    let mut whole = Sum::NONE;
    for steps in steps.chunk_by(|a, b| a.start / length == b.start / length) {
        let start = steps[0].start / length * length;
        let mut sum = Sum::NONE;
        for step in steps {
            sum.add(step);
            whole.add(step);
        }
        gap_before(&mut points, start, length, gap);
        let in_gap = points.last().is_none_or(|p| p.2.is_nan());
        if sum.weight > 0 || !in_gap {
            points.push((start, sum.low, sum.mean(), sum.high));
        }
    }
    gap_before(&mut points, to, length, gap);
    Read {
        name: name.to_string(),
        from,
        to,
        step: length,
        points,
        min: whole.low,
        mean: whole.mean(),
        max: whole.high,
        above: None,
    }
}

fn gap_before(points: &mut Vec<Point>, start: u64, length: u64, gap: u64) {
    if let Some((last, _, mean, _)) = points.last()
        && !mean.is_nan()
        && start.saturating_sub(*last) > gap
    {
        points.push((last + length, f32::NAN, f32::NAN, f32::NAN));
    }
}
