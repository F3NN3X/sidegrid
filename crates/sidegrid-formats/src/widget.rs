//! What a widget.json says that the schema cannot: that every name is a value there is, and the element can use it.
use crate::bundle;
use crate::explain::{join, suggest};
use crate::finding::{Rule, Sink};
use crate::levels;
use crate::names::{Scope, Slot, list, nearest, slots};
use serde_json::Value;
use std::collections::HashMap;

const ELEMENTS: [&str; 10] = [
    "col", "row", "heading", "text", "number", "stat", "gauge", "bar", "trend", "divider",
];
const STATES: [&str; 6] = ["ok", "info", "warning", "danger", "on", "off"];

pub fn check(doc: &Value, scope: &Scope<'_>, sink: &mut Sink) {
    let mut check = Check {
        scope,
        sink,
        ids: HashMap::new(),
    };
    if let Some(needs) = doc.get("needs") {
        check.condition(needs, "needs");
        if doc.get("idle").is_none() {
            check.sink.error(
                Rule::Complete,
                "needs",
                "\"needs\" has nothing to show while it doesn't hold",
                "add \"idle\": what to say then",
            );
        }
    }
    for key in ["idle", "hint"] {
        if let Some(text) = doc.get(key).and_then(Value::as_str) {
            check.template(text, key);
        }
    }
    if let Some(view) = doc.get("view") {
        check.element(view, "view");
    }
}

struct Check<'a, 'b> {
    scope: &'a Scope<'b>,
    sink: &'a mut Sink,
    /// Where each element id was first used.
    ids: HashMap<String, String>,
}

impl<'b> Check<'_, 'b> {
    fn element(&mut self, element: &Value, at: &str) {
        let Some(object) = element.as_object() else {
            return;
        };
        let Some(kind) = ELEMENTS.iter().copied().find(|k| object.contains_key(*k)) else {
            return;
        };

        for key in ["col", "row"] {
            for (i, child) in object
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .enumerate()
            {
                self.element(child, &format!("{}[{i}]", join(at, key)));
            }
        }

        let mut values: Vec<(&'b Value, String)> = Vec::new();
        match object.get(kind) {
            Some(Value::String(name))
                if matches!(kind, "number" | "stat" | "gauge" | "bar" | "trend") =>
            {
                values.extend(self.name(name, &join(at, kind)).map(|d| (d, name.clone())));
            }
            Some(Value::Array(names)) if kind == "trend" => {
                for (i, name) in names.iter().filter_map(Value::as_str).enumerate() {
                    values.extend(
                        self.name(name, &format!("{}[{i}]", join(at, kind)))
                            .map(|d| (d, name.to_string())),
                    );
                }
            }
            Some(Value::String(text)) if matches!(kind, "heading" | "text") => {
                self.template(text, &join(at, kind))
            }
            _ => {}
        }
        for key in ["note", "label", "icon"] {
            if let Some(text) = object
                .get(key)
                .and_then(Value::as_str)
                .filter(|t| t.contains('{'))
            {
                self.template(text, &join(at, key));
            }
        }
        for (i, text) in object
            .get("names")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .enumerate()
        {
            self.template(text, &format!("{}[{i}]", join(at, "names")));
        }
        for key in ["min", "max"] {
            if let Some(bound) = object.get(key) {
                self.bound(bound, &join(at, key));
            }
        }
        if let Some(levels) = object.get("levels") {
            levels::check(levels, &join(at, "levels"), self.sink);
        }
        for key in ["tap", "hold"] {
            if let Some(action) = object.get(key) {
                self.action(action, &join(at, key));
            }
        }
        if let Some(Value::String(name)) = object.get("minutes") {
            self.name(name, &join(at, "minutes"));
        }
        if let Some(condition) = object.get("if") {
            self.condition(condition, &join(at, "if"));
        }
        match object.get("state") {
            Some(Value::String(word)) if !STATES.contains(&word.as_str()) => {
                self.name_in(word, &join(at, "state"), &STATES);
            }
            Some(Value::Object(by_word)) => {
                for (word, condition) in by_word {
                    self.condition(condition, &join(&join(at, "state"), word));
                }
            }
            _ => {}
        }

        if matches!(kind, "gauge" | "bar") {
            for (def, name) in &values {
                let shown = def.get("type").and_then(Value::as_str).unwrap_or("number");
                if shown != "number" {
                    self.sink.error(
                        Rule::Meaning,
                        &join(at, kind),
                        format!("a {kind} shows a number, and \"{name}\" is of type {shown}"),
                        "use a value that is a number",
                    );
                }
            }
            values.retain(|(def, _)| {
                def.get("type").and_then(Value::as_str).unwrap_or("number") == "number"
            });
            let top =
                object.contains_key("max") || values.iter().any(|(d, _)| d.get("max").is_some());
            if !top && !values.is_empty() {
                self.sink.error(
                    Rule::Meaning,
                    &join(at, kind),
                    format!("a {kind} needs a top, and \"{}\" has none", values[0].1),
                    "add \"max\" to the element, or to the value in its source",
                );
            }
        }
        if kind == "trend" {
            for (def, name) in &values {
                if def.get("history") != Some(&Value::Bool(true)) {
                    self.sink.error(
                        Rule::Meaning,
                        &join(at, kind),
                        format!(
                            "a trend needs a value that keeps its history, and \"{name}\" doesn't"
                        ),
                        "add \"history\": true to the value in its source",
                    );
                }
            }
        }

        if (object.contains_key("tap") || object.contains_key("hold"))
            && object.get("box").and_then(Value::as_str) != Some("tile")
        {
            let fix = if matches!(kind, "col" | "row") {
                "add \"box\": \"tile\""
            } else {
                "put it in a col or row that has \"box\": \"tile\""
            };
            self.sink.error(
                Rule::Meaning,
                at,
                "something that can be touched needs \"box\": \"tile\", for now",
                fix,
            );
        }
        if object.contains_key("optional") && !object.contains_key("id") {
            self.sink.error(
                Rule::Complete,
                &join(at, "optional"),
                "\"optional\" needs an \"id\", so a card can remember whether it's hidden",
                "add an \"id\"",
            );
        }
        if let Some(id) = object.get("id").and_then(Value::as_str) {
            match self.ids.get(id) {
                Some(first) => {
                    let problem = format!("\"{id}\" is used twice in this view, first at {first}");
                    self.sink.error(
                        Rule::Names,
                        &join(at, "id"),
                        problem,
                        "give each element its own id",
                    );
                }
                None => {
                    self.ids.insert(id.to_string(), at.to_string());
                }
            }
        }
    }

    /// What a touch does: the words and names it holds. Commands and targets are not known yet.
    fn action(&mut self, action: &Value, at: &str) {
        match action {
            Value::Array(steps) => {
                for (i, step) in steps.iter().enumerate() {
                    self.action(step, &format!("{at}[{i}]"));
                }
            }
            Value::Object(parts) => {
                for key in ["page", "screen"] {
                    if let Some(text) = parts.get(key).and_then(Value::as_str) {
                        self.template(text, &join(at, key));
                    }
                }
                for (key, value) in parts
                    .get("with")
                    .and_then(Value::as_object)
                    .into_iter()
                    .flatten()
                {
                    if let Some(text) = value.as_str() {
                        self.template(text, &join(&join(at, "with"), key));
                    }
                }
                for (i, key) in parts
                    .get("keys")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .enumerate()
                {
                    let here = format!("{}[{i}]", join(at, "keys"));
                    if let Some(text) = key.get("title").and_then(Value::as_str) {
                        self.template(text, &join(&here, "title"));
                    }
                    if let Some(tap) = key.get("tap") {
                        self.action(tap, &join(&here, "tap"));
                    }
                }
            }
            _ => {}
        }
    }

    fn bound(&mut self, bound: &Value, at: &str) {
        if let Some(name) = bound.as_str().filter(|n| *n != "auto") {
            self.name(name, at);
        }
    }

    fn condition(&mut self, condition: &Value, at: &str) {
        match condition {
            Value::String(name) => {
                self.name(name.strip_prefix('!').unwrap_or(name), at);
            }
            Value::Object(parts) => {
                if let Some(name) = parts.get("value").and_then(Value::as_str) {
                    self.name(name, &join(at, "value"));
                }
                for key in ["above", "below"] {
                    if let Some(bound) = parts.get(key) {
                        self.bound(bound, &join(at, key));
                    }
                }
                for key in ["all", "any"] {
                    for (i, part) in parts
                        .get(key)
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .enumerate()
                    {
                        self.condition(part, &format!("{}[{i}]", join(at, key)));
                    }
                }
            }
            _ => {}
        }
    }

    fn template(&mut self, text: &str, at: &str) {
        let found = match slots(text) {
            Ok(found) => found,
            Err(why) => {
                self.sink.error(
                    Rule::Format,
                    at,
                    format!("the braces of this text don't fit: {why}"),
                    "a value goes in braces as {name}, {name:format} or {a of b}",
                );
                return;
            }
        };
        let formats: Vec<&str> = bundle::at("/$defs/ValueFormat/enum")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .chain(["count", "label"])
                    .collect()
            })
            .unwrap_or_default();
        for found in found {
            match found {
                Slot::Value { name, format } => {
                    self.name(&name, at);
                    if let Some(format) = format.filter(|f| !formats.contains(&f.as_str())) {
                        self.sink.error(
                            Rule::Format,
                            at,
                            format!("\"{format}\" is not a way to write a value"),
                            suggest(&format, &formats),
                        );
                    }
                }
                Slot::Of(a, b) => {
                    self.name(&a, at);
                    self.name(&b, at);
                }
            }
        }
    }

    /// The value a name stands for, or none after saying there is no such value.
    fn name(&mut self, raw: &str, at: &str) -> Option<&'b Value> {
        self.name_in(raw, at, &[])
    }

    /// As `name`, where a few other words are also fine and are suggested too.
    fn name_in(&mut self, raw: &str, at: &str, words: &[&str]) -> Option<&'b Value> {
        // A part filled in by something else, as in this.games.{set.league}, is only known when it runs.
        if raw.contains('{') {
            return None;
        }
        let (name, summary) = match raw.split_once('@') {
            Some((name, suffix)) => (name, Some(suffix)),
            None => (raw, None),
        };
        let Some(def) = self.scope.resolve(name) else {
            let wanted: Vec<&str> = self.scope.names().chain(words.iter().copied()).collect();
            let fix = match nearest(name, wanted.iter().copied()) {
                Some(near) => format!("did you mean \"{near}\"?"),
                None if words.is_empty() => format!("use one of: {}", list(wanted.iter().copied())),
                None => format!(
                    "use a word for a state ({}), or one of: {}",
                    list(words.iter().copied()),
                    list(self.scope.names())
                ),
            };
            self.sink
                .error(Rule::Names, at, format!("no value called \"{name}\""), fix);
            return None;
        };
        if let Some(summary) = summary {
            if !matches!(summary, "min" | "mean" | "max") {
                self.sink.error(
                    Rule::Names,
                    at,
                    format!("\"@{summary}\" is not a summary of the readings"),
                    "use @min, @mean or @max",
                );
            } else if def.get("history") != Some(&Value::Bool(true)) {
                self.sink.error(
                    Rule::Meaning,
                    at,
                    format!("\"{raw}\" needs readings kept, and \"{name}\" keeps none"),
                    "add \"history\": true to the value in its source",
                );
            }
        }
        Some(def)
    }
}
