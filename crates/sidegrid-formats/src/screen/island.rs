//! The island of a screen: what it shows while idle, and the rules that open it.
use super::{Run, items, text};
use crate::explain::join;
use crate::finding::Rule;
use crate::widget;
use serde_json::Value;

impl Run<'_> {
    pub(super) fn island(&mut self) {
        let Some(island) = self.doc.get("island") else {
            return;
        };
        let shows_values = items(island.get("idle"))
            .iter()
            .any(|w| w.as_str() == Some("values"));
        let values = items(island.get("values"));
        if island.get("values").is_some() && !shows_values {
            self.sink.error(
                Rule::Meaning,
                "island.values",
                "the island is told which values to show, but \"idle\" does not ask for them",
                "add \"values\" to \"idle\", or remove \"values\"",
            );
        }
        if shows_values && values.is_empty() {
            self.sink.error(
                Rule::Complete,
                "island",
                "\"idle\" asks for values, and none are named",
                "add \"values\": the ones to show, at most 3",
            );
        }
        let named: Vec<(String, String)> = values
            .iter()
            .enumerate()
            .map(|(i, v)| (format!("island.values[{i}]"), text(v, "value").to_string()))
            .collect();
        for (i, (at, word)) in named.iter().enumerate() {
            if let Some((first, _)) = named[..i].iter().find(|(_, other)| other == word) {
                self.sink.warning(
                    Rule::Meaning,
                    at,
                    format!("\"{word}\" is in the island's values twice, first at {first}"),
                    "take one of them out",
                );
            }
        }
        for (i, value) in values.iter().enumerate() {
            if let Some(levels) = value.get("levels") {
                crate::levels::check(levels, &format!("island.values[{i}].levels"), self.sink);
            }
            widget::island_value(
                text(value, "value"),
                self.scope,
                self.scene,
                &format!("island.values[{i}].value"),
                self.used,
                self.sink,
            );
        }
        let mut ids = Vec::new();
        for (i, rule) in items(island.get("rules")).iter().enumerate() {
            let at = format!("island.rules[{i}]");
            ids.push((join(&at, "id"), text(rule, "id").to_string()));
            if let Some(when) = rule.get("when") {
                if asks_for_a_moment(when) && rule.get("seconds").is_none() {
                    self.sink.error(
                        Rule::Complete,
                        &at,
                        "it asks what has just changed, which is over at once, and doesn't say how long to show it",
                        "add \"seconds\"",
                    );
                }
                widget::moment_condition(
                    when,
                    self.scope,
                    self.scene,
                    &join(&at, "when"),
                    self.used,
                    self.sink,
                );
            }
            if let Some(show) = rule.get("show").and_then(Value::as_str) {
                widget::template(
                    show,
                    self.scope,
                    self.scene,
                    &join(&at, "show"),
                    self.used,
                    self.sink,
                );
            }
            if let Some(open) = rule.get("open") {
                widget::element(
                    open,
                    self.scope,
                    self.scene,
                    &join(&at, "open"),
                    self.used,
                    self.sink,
                );
            }
            for key in ["tap", "hold"] {
                if let Some(action) = rule.get(key) {
                    widget::action(
                        action,
                        self.scope,
                        self.scene,
                        &join(&at, key),
                        self.used,
                        self.sink,
                    );
                }
            }
        }
        self.unique("island rule", &ids);
    }
}

/// Whether a condition asks what has just changed, anywhere in it.
fn asks_for_a_moment(condition: &Value) -> bool {
    match condition {
        Value::Object(parts) => {
            parts.contains_key("changes")
                || ["all", "any"]
                    .iter()
                    .any(|key| items(parts.get(*key)).iter().any(asks_for_a_moment))
        }
        _ => false,
    }
}
