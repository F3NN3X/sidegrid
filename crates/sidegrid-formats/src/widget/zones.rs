//! Time zones by their names in the IANA database, which are the ones a browser knows: written out, or what a setting can be.
use super::Check;
use super::card::objects;
use crate::finding::Rule;
use jiff::tz::TimeZoneDatabase;
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::sync::OnceLock;

fn all() -> &'static TimeZoneDatabase {
    static ALL: OnceLock<TimeZoneDatabase> = OnceLock::new();
    ALL.get_or_init(TimeZoneDatabase::bundled)
}

/// The setting that a text is as a whole.
fn setting(text: &str) -> Option<&str> {
    text.strip_prefix("{set.")?.strip_suffix('}')
}

impl Check<'_> {
    /// The zone of an element. An empty one is that of this PC.
    pub(super) fn zone(&mut self, object: &Map<String, Value>, at: &str) {
        let Some(text) = object.get("zone").and_then(Value::as_str) else {
            return;
        };
        if let Some(id) = setting(text) {
            let written = [self.choices.get(id), self.set_values.get(id)];
            let can_be: BTreeSet<String> =
                written.into_iter().flatten().flatten().cloned().collect();
            for zone in can_be {
                self.is_zone(&zone, at);
            }
        } else if !text.contains('{') {
            self.is_zone(text, at);
        }
    }

    /// The zones a card gives its widget by its settings.
    pub(super) fn zones_by_card(&mut self, widget: &Value, card: &Value, at: &str) {
        let mut ids = BTreeSet::new();
        objects(widget, &mut |o| {
            let zone = o.get("zone").and_then(Value::as_str);
            ids.extend(zone.and_then(setting).map(str::to_string));
        });
        for id in ids {
            // What a choice can't be is said by its options.
            if self.choices.contains_key(&id) {
                continue;
            }
            let chosen = card.get("settings").and_then(|all| all.get(&id));
            if let Some(zone) = chosen.and_then(Value::as_str) {
                self.is_zone(zone, &format!("{at}.settings.{id}"));
            }
        }
    }

    fn is_zone(&mut self, zone: &str, at: &str) {
        if zone.is_empty() || zone.contains('{') || all().get(zone).is_ok() {
            return;
        }
        let known: Vec<String> = all().available().map(|name| name.to_string()).collect();
        // A city alone, or a slip of the pen.
        let city = |name: &&String| {
            let last = name.rsplit('/').next().unwrap_or(name);
            last.replace('_', " ")
                .eq_ignore_ascii_case(&zone.replace('_', " "))
        };
        let near = known.iter().find(city).map(String::as_str);
        let near = near.or_else(|| crate::names::nearest(zone, known.iter().map(String::as_str)));
        let fix = match near {
            Some(near) => format!("did you mean \"{near}\"?"),
            None => "use a name of the IANA database, such as Europe/Oslo".to_string(),
        };
        self.sink.error(
            Rule::Meaning,
            at,
            format!("there is no time zone called \"{zone}\""),
            fix,
        );
    }
}
