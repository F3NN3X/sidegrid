//! What a counter grew by in a second, of two readings. The time between them is the device's own, so a slow answer changes nothing.
use super::Found;
use super::ber::Value;
use std::collections::HashMap;

/// Two readings nearer to each other than this say little, so the last figure stays.
const SHORTEST: f64 = 1.0;

struct Before {
    value: Value,
    /// Hundredths of a second since the device was started.
    at: u32,
    rate: Option<f64>,
}

/// Two readings further from each other than so many turns, and a little for a turn that took long, say nothing: while the PC slept the
/// device can have been started again, and have counted further than before.
const TURNS: f64 = 3.0;
const LATE: f64 = 30.0;

/// The counters of one question, by what each is called there.
#[derive(Default)]
pub struct Rates {
    before: HashMap<String, Before>,
    now: HashMap<String, Before>,
}

/// None: it went back, or it is another kind of counter now. A short one that was full begins again at nothing, which isn't that.
fn grew(before: &Value, now: &Value) -> Option<u64> {
    match (before, now) {
        (Value::LargeCounter(before), Value::LargeCounter(now)) => now.checked_sub(*before),
        (Value::Counter(before), Value::Counter(now)) => {
            let grew = now.wrapping_sub(*before);
            (now >= before || grew < u32::MAX / 2).then_some(u64::from(grew))
        }
        _ => None,
    }
}

impl Rates {
    /// How much it is in a second, of what is read every so many seconds. None the first time, after the device was started again, after
    /// long without a reading, and whenever nobody can tell.
    pub fn of(&mut self, name: String, found: &Found, every: f64) -> Option<f64> {
        let (Value::Counter(_) | Value::LargeCounter(_)) = found.value else {
            return None;
        };
        let at = found.at?;
        let mut own = Before {
            value: found.value.clone(),
            at,
            rate: None,
        };
        if let Some(before) = self.before.remove(&name)
            && let Some(since) = at.checked_sub(before.at)
        {
            let seconds = f64::from(since) / 100.0;
            if seconds < SHORTEST {
                own = before;
            } else if seconds <= every * TURNS + LATE {
                own.rate = grew(&before.value, &own.value).map(|grew| grew as f64 / seconds);
            }
        }
        let rate = own.rate;
        self.now.insert(name, own);
        rate
    }

    /// All of an answer was looked at. A row that wasn't in it is forgotten: another one can have its number later.
    pub fn turn(&mut self) {
        self.before = std::mem::take(&mut self.now);
    }
}

#[test]
fn a_rate_needs_two_readings_of_the_same_counter_without_a_start_between() {
    use Value::{Counter, Gauge, LargeCounter};
    let rate = |before: Value, now: Value, times: (u32, u32)| {
        let mut rates = Rates::default();
        let found = |value: Value, at| Found {
            value,
            at: Some(at),
        };
        assert_eq!(rates.of("in".into(), &found(before, times.0), 10.0), None);
        rates.turn();
        rates.of("in".into(), &found(now, times.1), 10.0)
    };
    let later = (1000, 2000);
    assert_eq!(
        rate(LargeCounter(5000), LargeCounter(6000), later),
        Some(100.0)
    );
    assert_eq!(
        rate(LargeCounter(5000), LargeCounter(5000), later),
        Some(0.0)
    );
    assert_eq!(
        rate(Counter(u32::MAX - 499), Counter(500), later),
        Some(100.0)
    );
    for (before, now, times) in [
        (LargeCounter(5000), LargeCounter(10), later),
        (Counter(5000), Counter(10), later),
        (LargeCounter(5000), Counter(6000), later),
        (Gauge(1), Gauge(2), later),
        (LargeCounter(5000), LargeCounter(6000), (2000, 1000)),
        (LargeCounter(5000), LargeCounter(6000), (1000, 1050)),
        // The PC slept for an hour.
        (LargeCounter(5000), LargeCounter(6000), (1000, 361_000)),
    ] {
        assert_eq!(
            rate(before.clone(), now.clone(), times),
            None,
            "{before:?} {now:?}"
        );
    }
}
