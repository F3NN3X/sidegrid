//! The alerts that were there when the logic broke. It begins again without knowing them, and one that still holds is not to come a
//! second time: it goes on, and one that somebody has seen stays away until it was over once.
use sidegrid_formats::types::{Alert, Alerts};
use sidegrid_logic::{Values, holds, names_in, reads_changes};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Was {
    Open,
    Seen,
}

/// As long as the logic itself waits for a value that isn't known any more.
const UNKNOWN: u64 = 60_000;

/// By the id of the alert.
#[derive(Default)]
pub struct Carried {
    pub was: BTreeMap<String, Was>,
    /// Since when a value isn't known without which nobody can tell whether it is over.
    unknown: BTreeMap<String, u64>,
}

/// Whether it only looks over because a value isn't known. An `until` is what somebody said, and is enough by itself.
fn is_unsure(alert: &Alert, values: &dyn Values) -> bool {
    let when = alert.when.as_ref().filter(|_| alert.until.is_none());
    let when = when.filter(|when| alert.off != Some(true) && !reads_changes(when));
    let is_unknown = |name: &String| values.get(name).is_none_or(serde_json::Value::is_null);
    when.is_some_and(|when| names_in(when).iter().any(is_unknown))
}

/// Whether it is over by now, as far as one look can tell. One that says what has just happened always is.
fn is_over(alert: &Alert, values: &dyn Values) -> bool {
    let when = alert.when.as_ref().filter(|when| !reads_changes(when));
    let when = when.filter(|_| alert.off != Some(true));
    when.is_none_or(|when| match &alert.until {
        Some(until) => holds(until, values, None),
        None => !holds(when, values, None),
    })
}

impl Carried {
    /// Those that are over, which are not carried any more, and when to look again without anything new.
    pub fn over(
        &mut self,
        alerts: &Alerts,
        values: &dyn Values,
        now: u64,
    ) -> (Vec<String>, Option<u64>) {
        let (mut over, unknown) = (Vec::new(), &mut self.unknown);
        self.was.retain(|id, _| {
            let alert = alerts.alerts.iter().find(|a| a.id.as_str() == id);
            let alert = alert.filter(|_| alerts.off != Some(true));
            let stays = alert.is_some_and(|alert| {
                if is_over(alert, values) && is_unsure(alert, values) {
                    return now < *unknown.entry(id.clone()).or_insert(now) + UNKNOWN;
                }
                unknown.remove(id);
                !is_over(alert, values)
            });
            if !stays {
                over.push(id.clone());
            }
            stays
        });
        unknown.retain(|id, _| self.was.contains_key(id));
        (over, unknown.values().min().map(|since| since + UNKNOWN))
    }

    /// This alert is there again: what it was.
    pub fn take(&mut self, alert: &str) -> Option<Was> {
        self.unknown.remove(alert);
        self.was.remove(alert)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn a_value_that_is_missing_for_a_moment_ends_nothing() {
        let alerts: Alerts = serde_json::from_value(json!({ "format": 1, "alerts": [
            { "id": "runs", "title": "Runs", "severity": "info", "when": { "value": "timer.state", "is": "running" } },
        ] }))
        .expect("alerts");
        let mut carried = Carried::default();
        carried.was.insert("runs".into(), Was::Seen);
        let mut look = |state: Value, now| {
            let values = BTreeMap::from([("timer.state".to_string(), state)]);
            carried.over(&alerts, &values, now)
        };
        assert_eq!(look(json!(null), 1_000), (vec![], Some(61_000)));
        assert_eq!(look(json!("running"), 30_000), (vec![], None));
        assert_eq!(look(json!(null), 40_000), (vec![], Some(100_000)));
        assert_eq!(look(json!(null), 100_000), (vec!["runs".into()], None));
    }
}
