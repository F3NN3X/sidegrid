//! How loud a device is on average. Windows says only its peaks, and its samples are not read for a meter: that would open every
//! device. So it is the squares of the peaks over the last moments, and lies a little over what the samples themselves would give.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_millis(300);

/// The squared peaks of the last moments.
#[derive(Default)]
pub struct Average(VecDeque<(Instant, f64)>);

impl Average {
    /// Adds the left and right peak, each an amplitude from 0 to 1, and gives the average amplitude.
    pub fn add(&mut self, left: f64, right: f64, at: Instant) -> f64 {
        self.0.push_back((at, (left * left + right * right) / 2.0));
        while self
            .0
            .front()
            .is_some_and(|(was, _)| at.duration_since(*was) >= WINDOW)
        {
            self.0.pop_front();
        }
        (self.0.iter().map(|(_, square)| square).sum::<f64>() / self.0.len() as f64).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_peak_counts_for_a_moment_and_is_gone_after_it() {
        let (mut average, start) = (Average::default(), Instant::now());
        let at = |ms| start + Duration::from_millis(ms);
        assert_eq!(average.add(1.0, 1.0, at(0)), 1.0);
        assert_eq!(average.add(0.0, 0.0, at(50)), 0.5f64.sqrt());
        assert_eq!(average.add(0.0, 0.0, at(300)), 0.0);
    }
}
