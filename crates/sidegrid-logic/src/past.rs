//! When an alert would have come: the machine of the alerts, run over what the values were.
use crate::alerts::{Clock, Event, Machine};
use serde_json::Value;
use sidegrid_formats::types::{Alert, Alerts};
use std::collections::BTreeMap;

/// Milliseconds between two looks because of a value, at least: as in the server.
const APART: u64 = 100;

/// So long before what is asked for it is begun with, where there are readings: what an alert waited for, and that it is on already,
/// can be from then.
const BEFORE: u64 = 10 * 60_000;

/// What each value was, by its name, from when on, in the order of time.
pub type Readings = BTreeMap<String, Vec<(u64, Value)>>;

/// Each time the alert would have come from `from` to `to`, also when it is off. `usual` is what the file says of all of them: only its
/// look counts. Quiet hours don't, and nobody has seen any.
pub fn times(alert: Alert, usual: &Alerts, readings: &Readings, from: u64, to: u64) -> Vec<u64> {
    let alert = Alert { off: None, ..alert };
    let mut machine = Machine::new(Alerts {
        alerts: vec![alert],
        off: None,
        quiet: None,
        ..usual.clone()
    });
    let mut left: Vec<_> = readings
        .iter()
        .map(|(name, all)| (name, all.iter().peekable()))
        .collect();
    let mut values = BTreeMap::new();
    let first = readings.values().filter_map(|all| all.first());
    let begin = first.map(|(at, _)| (*at).max(from.saturating_sub(BEFORE)));
    let (mut now, mut times) = (begin.min().unwrap_or(from).min(from), Vec::new());
    loop {
        let mut news: Option<u64> = None;
        for (name, all) in &mut left {
            while let Some((_, value)) = all.next_if(|(at, _)| *at <= now) {
                values.insert((*name).clone(), value.clone());
            }
            news = news.into_iter().chain(all.peek().map(|(at, _)| *at)).min();
        }
        let out = machine.look(Clock::new(now, 0), &values);
        let begun = out.events.iter().filter(|e| matches!(e, Event::Began(_)));
        times.extend(begun.filter(|_| now >= from).map(|_| now));
        let news = news.map(|at| at.max(now + APART));
        match news.into_iter().chain(out.next).min() {
            Some(at) if at <= to => now = at,
            _ => return times,
        }
    }
}
