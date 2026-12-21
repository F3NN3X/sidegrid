//! YouTube gives a Google project only so many units a day, and they start again at midnight in California. When Google says that they
//! are used up, nothing is asked until then. What was asked is counted too, so that the chat can go slower, and that count is
//! kept over a restart. That they are used up isn't: the user can have another project by then, and the first call finds out again.
use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde_json::{Value, json};

/// What a project has for a day, unless Google gave it more.
const UNITS: u32 = 10_000;
const DAY: i64 = 24 * 3600 * 1000;
/// A day with the change from summer time in it, and a little more.
const LONGEST: i64 = 26 * 3600 * 1000;

/// The next midnight in Los Angeles after `now`, both in milliseconds since 1970.
fn next_start(now: i64) -> i64 {
    let next = || {
        let there = TimeZone::get("America/Los_Angeles").ok()?;
        let today = there.to_datetime(Timestamp::from_millisecond(now).ok()?);
        let tomorrow = today.date().tomorrow().ok()?;
        let at = tomorrow.to_zoned(there).ok()?;
        Some(at.timestamp().as_millisecond())
    };
    next().unwrap_or(now + DAY)
}

#[derive(Debug, Default)]
pub(crate) struct Quota {
    /// When it starts again, once it is used up.
    starts: Option<i64>,
    /// The units of the day that ends then.
    used: u32,
    ends: i64,
}

impl Quota {
    /// What is kept for the next start.
    pub fn told(&self) -> Value {
        json!({ "used": self.used, "ends": self.ends })
    }

    /// Takes what was kept, beside what was asked since the start. A day that is over counts for nothing.
    pub fn read(&mut self, kept: &Value) {
        let ends = kept["ends"].as_i64().unwrap_or_default();
        if self.ends != 0 && self.ends != ends {
            return;
        }
        self.ends = ends;
        let used = kept["used"].as_u64().unwrap_or_default();
        let used = u32::try_from(used).unwrap_or(u32::MAX);
        self.used = self.used.saturating_add(used);
    }

    pub fn used_up(&mut self, now: i64) {
        self.starts = Some(next_start(now));
    }

    pub fn spend(&mut self, units: u32, now: i64) {
        if !(1..=LONGEST).contains(&(self.ends - now)) {
            (self.used, self.ends) = (0, next_start(now));
        }
        self.used = self.used.saturating_add(units);
    }

    /// Whether half of today's is used.
    pub fn is_half(&self, now: i64) -> bool {
        self.ends > now && self.used >= UNITS / 2
    }

    /// Until when nothing is asked. A clock that was ahead and is right again doesn't make it longer than a day.
    pub fn until(&mut self, now: i64) -> Option<i64> {
        self.starts = self
            .starts
            .filter(|starts| *starts > now && *starts - now <= LONGEST);
        self.starts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 15 July 2026, 12:00 in UTC, which is 05:00 in Los Angeles.
    const NOON: i64 = 1_784_116_800_000;
    const HOUR: i64 = 3600 * 1000;

    #[test]
    fn it_starts_again_at_midnight_in_california() {
        let mut quota = Quota::default();
        assert_eq!(quota.until(NOON), None);
        quota.used_up(NOON);
        let starts = NOON + 19 * HOUR;
        assert_eq!(quota.until(NOON + 18 * HOUR), Some(starts));
        assert_eq!(quota.until(starts), None);
        // In winter it is an hour later in UTC.
        assert_eq!(next_start(1_768_478_400_000), 1_768_478_400_000 + 20 * HOUR);
        // Found out while the clock was days ahead.
        quota.used_up(NOON + 72 * HOUR);
        assert_eq!(quota.until(NOON), None);
    }

    #[test]
    fn what_is_used_counts_for_its_day() {
        let mut quota = Quota::default();
        quota.spend(UNITS / 2 - 1, NOON);
        assert!(!quota.is_half(NOON));
        quota.spend(1, NOON + HOUR);
        assert!(quota.is_half(NOON + 2 * HOUR) && !quota.is_half(NOON + 19 * HOUR));
        quota.spend(1, NOON + 19 * HOUR);
        assert!(!quota.is_half(NOON + 20 * HOUR));
        let mut after = Quota::default();
        quota.spend(UNITS / 2, NOON + 20 * HOUR);
        after.read(&quota.told());
        assert!(after.is_half(NOON + 21 * HOUR));
    }
}
