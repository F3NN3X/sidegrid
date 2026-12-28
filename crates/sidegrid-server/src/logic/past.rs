//! When an alert would have come in the last minutes, by what the values were.
use super::files::{counts_down, is_undecided};
use super::judged::{Waits, judged_alerts};
use crate::clock;
use crate::history::History;
use crate::values::Values;
use crate::values::known::Known;
use serde_json::{Value, json};
use sidegrid_formats::types::{Alert, Alerts, Condition};
use sidegrid_logic::names_in;
use sidegrid_logic::past::{Readings, times};
use std::collections::BTreeSet;
use std::time::Duration;

/// So far back it is looked, in milliseconds.
const SPAN: u64 = 5 * 60_000;

/// `usual` is the file of the alerts, for the look that they have when they say nothing. As `WireAlertPast`.
pub fn past(alert: Alert, usual: &Value, values: &Values, history: &History) -> Value {
    let to = clock::millis();
    let asks: Vec<Condition> = alert.clone().asks();
    let as_asked = |_: &Value| Some(asks.clone());
    let mut told = judged_alerts(&[Value::Null], values, as_asked).remove(0);
    let names: BTreeSet<String> = asks.iter().flat_map(names_in).collect();
    let is_never = |when: &Condition| is_undecided(when) || counts_down(when);
    let can = !asks.is_empty() && !asks.iter().any(is_never);
    let without = names.iter().filter(|name| !values.has_history(name));
    let without: Vec<&String> = without.filter(|_| can).collect();
    let mut from = to - SPAN;
    if !without.is_empty() {
        told["without"] = json!(without);
    } else if can {
        let known = Known::once(names.iter().cloned().collect(), values);
        let mut readings = Readings::new();
        for name in names {
            let now = known.get(&name).cloned().unwrap_or_default();
            let of = Of {
                keep: values.keep(&name),
                is_bool: values.is_bool(&name),
                now,
            };
            let all = of.line(&history.readings(&name), to);
            from = from.max(all.first().map_or(to, |(at, _)| *at));
            readings.insert(name, all);
        }
        let none = json!({ "format": 1, "alerts": [] });
        let usual = serde_json::from_value::<Alerts>(usual.clone());
        let usual = usual.or_else(|_| serde_json::from_value(none));
        let usual = usual.expect("no alerts have their shape");
        told["times"] = json!(times(alert, &usual, &readings, to - SPAN, to));
    }
    told["from"] = from.into();
    told["to"] = to.into();
    told
}

/// A value whose readings are looked through.
struct Of {
    /// How long a reading lasts.
    keep: Option<Duration>,
    is_bool: bool,
    now: Value,
}

impl Of {
    /// What it was, from when on. It is not known where a reading was past its time before the next one came: the server didn't run.
    fn line(&self, readings: &[(u64, Option<f64>)], to: u64) -> Vec<(u64, Value)> {
        if readings.is_empty() && self.keep.is_none() && !self.now.is_null() {
            // It is only said when it changes, and hasn't for longer than readings are kept.
            return vec![(0, self.now.clone())];
        }
        let mut line = Vec::new();
        for (i, (at, number)) in readings.iter().enumerate() {
            let value = match number {
                Some(n) if self.is_bool => (*n != 0.0).into(),
                number => json!(number),
            };
            line.push((*at, value));
            let next = readings.get(i + 1).map_or(to, |(at, _)| *at);
            let ends = self.keep.map(|keep| at + keep.as_millis() as u64);
            if let Some(ends) = ends.filter(|ends| *ends < next) {
                line.push((ends, Value::Null));
            }
        }
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_lasts_as_long_as_its_source_says() {
        let of = |keep: Option<u64>, is_bool| Of {
            keep: keep.map(Duration::from_millis),
            is_bool,
            now: 1.into(),
        };
        let readings = [(100, Some(1.0)), (150, Some(0.0)), (900, None)];
        let gone = |at: u64| (at, Value::Null);
        assert_eq!(
            of(Some(200), false).line(&readings, 1000),
            [(100, json!(1.0)), (150, json!(0.0)), gone(350), gone(900)]
        );
        let line = of(None, true).line(&readings, 1000);
        assert_eq!(line, [(100, true.into()), (150, false.into()), gone(900)]);
        assert_eq!(of(None, false).line(&[], 1000), [(0, json!(1))]);
        assert_eq!(of(Some(200), false).line(&[], 1000), []);
    }
}
