//! What was used on which day. Only time between two readings that are close together counts: what nobody measured isn't guessed.
use serde_json::{Value, json};
use time::{Date, Month};

/// So many days are kept: this month and the one before it.
const KEPT: usize = 62;
/// Two readings that are further apart than this, in seconds, have a gap between them.
pub(super) const GAP: f64 = 10.0;
/// No PC takes more than this, in W. What says so is wrong.
const MOST: f64 = 20_000.0;

/// What was measured in some time.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Used {
    pub wh: f64,
    /// For how long it was measured, in seconds, and for how much of that the whole PC was.
    pub seconds: f64,
    pub whole: f64,
}

impl Used {
    fn add(&mut self, other: Self) {
        self.wh += other.wh;
        self.seconds += other.seconds;
        self.whole += other.whole;
    }

    /// What was measured: a word of `energy.of`.
    pub fn of(&self) -> &'static str {
        // Rounding is no other reading.
        if self.whole < 1.0 {
            "parts"
        } else if self.seconds - self.whole < 1.0 {
            "whole"
        } else {
            "both"
        }
    }
}

/// One reading.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Taken {
    pub watts: f64,
    pub is_whole: bool,
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Days(Vec<(Date, Used)>);

impl Days {
    /// What isn't a day with good numbers is left out.
    pub fn read(kept: Option<&Value>) -> Self {
        let one = |of: &Value| {
            let number = |i: usize| of[i].as_f64().filter(|n| n.is_finite() && *n >= 0.0);
            let mut day = of[0].as_str()?.splitn(3, '-');
            let mut part = || day.next()?.parse::<u16>().ok();
            let (year, month, day) = (part()?, part()?, part()?);
            let month = Month::try_from(u8::try_from(month).ok()?).ok()?;
            let date =
                Date::from_calendar_date(year.into(), month, u8::try_from(day).ok()?).ok()?;
            let (wh, seconds) = (number(1)?, number(2)?);
            let whole = number(3)?.min(seconds);
            Some((date, Used { wh, seconds, whole }))
        };
        let all = kept.and_then(|kept| kept["days"].as_array());
        let mut days: Vec<_> = all.into_iter().flatten().filter_map(one).collect();
        days.sort_by_key(|(date, _)| *date);
        days.dedup_by_key(|(date, _)| *date);
        Self(days)
    }

    pub fn told(&self) -> Value {
        let one = |(date, used): &(Date, Used)| {
            let day = format!(
                "{}-{:02}-{:02}",
                date.year(),
                u8::from(date.month()),
                date.day()
            );
            let tenth = |n: f64| (n * 10.0).round() / 10.0;
            json!([
                day,
                (used.wh * 1000.0).round() / 1000.0,
                tenth(used.seconds),
                tenth(used.whole)
            ])
        };
        json!({ "format": 1, "days": self.0.iter().map(one).collect::<Vec<_>>() })
    }

    /// From one reading to the next, which was `seconds` later. It counts for the day of the second one.
    pub fn count(&mut self, today: Date, from: Taken, to: Taken, seconds: f64) {
        let is_good = |taken: Taken| (0.0..=MOST).contains(&taken.watts);
        // Another sensor is another curve: nothing is known of what is between them.
        if !(is_good(from) && is_good(to) && from.is_whole == to.is_whole) {
            return;
        }
        if !(seconds > 0.0 && seconds <= GAP) {
            return;
        }
        let used = Used {
            wh: (from.watts + to.watts) / 2.0 * seconds / 3600.0,
            seconds,
            whole: if to.is_whole { seconds } else { 0.0 },
        };
        match self.0.iter_mut().find(|(date, _)| *date == today) {
            Some((_, day)) => day.add(used),
            None => {
                self.0.push((today, used));
                self.0.sort_by_key(|(date, _)| *date);
                let old = self.0.len().saturating_sub(KEPT);
                self.0.drain(..old);
            }
        }
    }

    /// Of one day. None: nothing was measured.
    pub fn on(&self, day: Option<Date>) -> Option<Used> {
        let (_, used) = self.0.iter().find(|(date, _)| Some(*date) == day)?;
        Some(*used)
    }

    /// Of the month of this day.
    pub fn month(&self, today: Date) -> Option<Used> {
        let is_in = |date: &Date| (date.year(), date.month()) == (today.year(), today.month());
        let mut all = self.0.iter().filter(|(date, _)| is_in(date)).peekable();
        all.peek()?;
        let mut sum = Used::default();
        all.for_each(|(_, used)| sum.add(*used));
        Some(sum)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_was_measured_counts_and_it_is_the_same_after_a_restart() {
        let day = |month, day| Date::from_calendar_date(2026, month, day).unwrap();
        let (last, first) = (day(Month::September, 30), day(Month::October, 1));
        let parts = |watts| Taken {
            watts,
            is_whole: false,
        };
        let whole = |watts| Taken {
            watts,
            is_whole: true,
        };
        let mut days = Days::default();
        assert_eq!((days.on(Some(first)), days.month(first)), (None, None));
        for _ in 0..1800 {
            days.count(last, parts(100.0), parts(300.0), 2.0);
        }
        // Asleep, set back, broken, and from one sensor to another.
        days.count(last, parts(100.0), parts(100.0), 3600.0);
        days.count(last, parts(100.0), parts(100.0), -1.0);
        days.count(last, parts(f64::NAN), parts(100.0), 1.0);
        days.count(last, parts(1e9), parts(100.0), 1.0);
        days.count(last, parts(100.0), whole(400.0), 1.0);
        let used = days.on(Some(last)).unwrap();
        assert!(
            (used.wh - 200.0).abs() < 1e-6 && used.seconds == 3600.0,
            "{used:?}"
        );
        assert_eq!((used.of(), days.month(first)), ("parts", None));

        for _ in 0..360 {
            days.count(first, whole(500.0), whole(500.0), 10.0);
        }
        assert_eq!(days.on(Some(first)).unwrap().of(), "whole");
        assert_eq!(days.on(first.previous_day()), Some(used));
        days.count(first, parts(100.0), parts(100.0), 10.0);
        assert_eq!(days.month(first).unwrap().of(), "both");
        let kept = days.told();
        assert_eq!(Days::read(Some(&kept)).told(), kept);
        let odd = json!({ "days": [["2026-13-01", 1, 1, 0], ["x"], 7, ["2026-10-01", -5, 1, 0]] });
        assert_eq!(Days::read(Some(&odd)), Days::default());
    }

    #[test]
    fn it_stays_small() {
        let (mut days, mut day) = (Days::default(), Date::from_ordinal_date(2026, 1).unwrap());
        let one = Taken {
            watts: 123.456,
            is_whole: false,
        };
        for _ in 0..400 {
            days.count(day, one, one, 1.0);
            day = day.next_day().unwrap();
        }
        assert_eq!(days.0.len(), KEPT);
        assert!(days.told().to_string().len() < 4000);
    }
}
