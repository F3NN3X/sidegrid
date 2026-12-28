//! The program that uses the most of what an alert is about: a line more on a card, a banner or the full screen. Like the alert's own
//! text it goes to every display that shows the alert so, and only that name and its number: not the list. That is only read meanwhile.
use crate::values::known::Known;
use serde_json::{Value, json};
use sidegrid_logic::alerts::Shown;
use std::collections::BTreeMap;

pub const PROGRAMS: &str = "programs";
/// Milliseconds between two of its changes, at least.
const FOLLOWS: u64 = 1000;
/// The one that is named stays as long as it uses this share of what the first one does: two that are about equal don't take turns.
const STAYS: f64 = 0.9;

struct Named {
    field: &'static str,
    program: String,
    uses: f64,
    at: u64,
}

/// By the id of the alert.
#[derive(Default)]
pub struct Most(BTreeMap<String, Named>);

/// What a program has of the first thing that is wrong and that a program can use, by its name in the list.
pub fn field_of(alert: &Shown) -> Option<&'static str> {
    alert.causes.iter().find_map(|cause| match cause.as_str() {
        "cpu.load" => Some("cpu"),
        "mem.load" | "mem.used" => Some("memory"),
        _ => None,
    })
}

impl Most {
    /// Looks at the programs for the alerts that are open.
    pub fn look(&mut self, open: &[Shown], known: &Known, now: u64) {
        self.0.retain(|id, _| open.iter().any(|a| a.id == *id));
        let rows = known.get(PROGRAMS).and_then(Value::as_array);
        for alert in open {
            let Some(field) = field_of(alert) else {
                self.0.remove(&alert.id);
                continue;
            };
            let all = rows.into_iter().flatten();
            let all = all.filter_map(|row| Some((row["name"].as_str()?, row[field].as_f64()?)));
            let first = all.clone().max_by(|a, b| a.1.total_cmp(&b.1));
            let Some(first) = first.filter(|(_, uses)| *uses > 0.0) else {
                self.0.remove(&alert.id);
                continue;
            };
            let last = self.0.get(&alert.id).filter(|last| last.field == field);
            if last.is_some_and(|last| now < last.at + FOLLOWS) {
                continue;
            }
            let still = last.and_then(|last| all.clone().find(|(name, _)| *name == last.program));
            let (program, uses) = still
                .filter(|(_, uses)| *uses >= first.1 * STAYS)
                .unwrap_or(first);
            let named = Named {
                field,
                program: program.to_string(),
                uses,
                at: now,
            };
            self.0.insert(alert.id.clone(), named);
        }
    }

    /// The line, as `WireText`. None when nobody knows.
    pub fn line(&self, alert: &str) -> Option<Value> {
        let named = self.0.get(alert)?;
        let (uses, unit) = match named.field {
            "cpu" => ("programs.cpu", "%"),
            _ => ("programs.memory", "iB"),
        };
        Some(json!({
            "template": format!("Most: {{programs.name}} {{{uses}}}"),
            "values": [
                { "name": "programs.name", "value": named.program },
                { "name": uses, "value": named.uses, "unit": unit },
            ],
        }))
    }
}
