//! How long to leave a script alone after it has failed, so that one that hangs at every call does not cost a second of a
//! processor each time.
use std::time::{Duration, Instant};

/// The longest pause.
const LONGEST: Duration = Duration::from_secs(10 * 60);
/// After this long with nothing but calls that worked, the failures are forgotten.
const GOOD: Duration = Duration::from_secs(10 * 60);

/// The pause after this many failures: 1 second after the first, twice as long after each one more, at most ten minutes.
pub fn pause_after(failures: u32) -> Duration {
    match failures {
        0 => Duration::ZERO,
        n => Duration::from_secs(1u64.checked_shl(n - 1).unwrap_or(u64::MAX)).min(LONGEST),
    }
}

/// What to remember of a script's calls to know its pause. It looks at no clock: every time is handed in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Failures {
    count: u32,
    last: Option<Instant>,
    /// When the calls began to work again.
    good_since: Option<Instant>,
}

impl Failures {
    pub fn failed(&mut self, now: Instant) {
        self.count = self.count.saturating_add(1);
        self.last = Some(now);
        self.good_since = None;
    }

    pub fn worked(&mut self, now: Instant) {
        let since = *self.good_since.get_or_insert(now);
        if now.saturating_duration_since(since) >= GOOD {
            *self = Self::default();
        }
    }

    /// How long to wait still before the next call. Nothing when it may be made.
    pub fn wait(&self, now: Instant) -> Duration {
        self.last.map_or(Duration::ZERO, |last| {
            pause_after(self.count).saturating_sub(now.saturating_duration_since(last))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pause_grows_to_ten_minutes_and_ends_after_ten_good_ones() {
        let seconds = |n| pause_after(n).as_secs();
        assert_eq!([0, 1, 2, 3, 10].map(seconds), [0, 1, 2, 4, 512]);
        assert_eq!([11, 64, 65, u32::MAX].map(seconds), [600; 4]);

        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut failures = Failures::default();
        assert_eq!(failures.wait(at(0)), Duration::ZERO);
        failures.failed(at(0));
        failures.failed(at(1));
        assert_eq!(failures.wait(at(2)), Duration::from_secs(1));
        assert_eq!(failures.wait(at(3)), Duration::ZERO);
        // Nine good minutes are not enough, and a failure starts the count of them again.
        failures.worked(at(10));
        failures.worked(at(550));
        failures.failed(at(560));
        assert_eq!(failures.wait(at(560)), Duration::from_secs(4));
        failures.worked(at(570));
        failures.worked(at(1169));
        failures.failed(at(1170));
        assert_eq!(failures.wait(at(1170)), Duration::from_secs(8));
        failures.worked(at(1180));
        failures.worked(at(1780));
        failures.failed(at(1781));
        assert_eq!(failures.wait(at(1781)), Duration::from_secs(1));
    }
}
