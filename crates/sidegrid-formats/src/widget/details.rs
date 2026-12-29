//! The parts of a widget beside its view: the script, the arrangement picks, and what opens for one item of a list.
use super::Check;
use super::info::Kind;
use super::resolve::Frame;
use crate::explain::join;
use crate::finding::Rule;
use crate::names::{Slot, slots};
use crate::theme_files::LARGEST_SCRIPT;
use serde_json::Value;
use std::path::Path;

impl Check<'_> {
    /// A widget has a view or a script, and a script is read from a file and says what it reads.
    pub(super) fn script(&mut self, doc: &Value, dir: &Path) {
        let (view, script) = (doc.get("view").is_some(), doc.get("script").is_some());
        match (view, script) {
            (false, false) => self.sink.error(
                Rule::Complete,
                "",
                "a widget needs a \"view\" or a \"script\"",
                "add \"view\": what to show",
            ),
            (true, true) => self.sink.error(
                Rule::Meaning,
                "script",
                "a widget has a \"view\" or a \"script\", not both",
                "keep one of them",
            ),
            _ => {}
        }
        if !script {
            return;
        }
        if !crate::package::exact_file(dir, "view.js") {
            self.sink.error(
                Rule::Complete,
                "script",
                "the widget's folder has no view.js",
                "add view.js beside widget.json",
            );
        }
        if dir
            .join("view.js")
            .metadata()
            .is_ok_and(|m| m.len() > LARGEST_SCRIPT)
        {
            self.sink.error(
                Rule::Fast,
                "script",
                format!(
                    "view.js exceeds the {} KB limit and won't load",
                    LARGEST_SCRIPT / 1024
                ),
                "make it smaller",
            );
        }
        if doc.get("reads").is_none() {
            self.sink.error(
                Rule::Complete,
                "",
                "a script needs \"reads\": every value it reads",
                "add \"reads\"",
            );
        }
        for (i, name) in doc
            .get("reads")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .enumerate()
        {
            self.name(name, &format!("reads[{i}]"));
        }
    }

    /// Which arrangement is used when: a layout or the view, by a setting or by the size of the card.
    pub(super) fn picks(&mut self, doc: &Value) {
        let layouts: Vec<&str> = doc
            .get("layouts")
            .and_then(Value::as_object)
            .map_or_else(Vec::new, |l| l.keys().map(String::as_str).collect());
        for (i, pick) in doc
            .get("pick")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            let at = format!("pick[{i}]");
            if let Some(name) = pick.get("use").and_then(Value::as_str) {
                let view = name == "view" && doc.get("view").is_some();
                if !view && !layouts.contains(&name) {
                    let mut known = layouts.clone();
                    known.push("view");
                    self.sink.error(
                        Rule::Names,
                        &join(&at, "use"),
                        format!("no layout called \"{name}\""),
                        Self::fix_for(name, &known),
                    );
                }
            }
            if let Some(condition) = pick.get("if") {
                self.only_settings(condition, &join(&at, "if"));
                self.condition(condition, &join(&at, "if"));
            }
        }
    }

    /// A condition that reads anything but settings would make the layout jump.
    fn only_settings(&mut self, condition: &Value, at: &str) {
        let mut names: Vec<String> = Vec::new();
        collect(condition, &mut names);
        for name in names {
            let Some(id) = name.strip_prefix("set.") else {
                self.sink.error(
                    Rule::Meaning,
                    at,
                    format!("\"{name}\" is not a setting, and a pick reads settings only"),
                    "a value that changes would make the layout jump: use a setting",
                );
                continue;
            };
            if self.autos.contains(id) {
                self.sink.error(
                    Rule::Meaning,
                    at,
                    format!("Auto of \"{name}\" is the row that a value names, and a pick reads settings only"),
                    "a value that changes would make the layout jump: use another setting",
                );
            }
            if let Some((_, _, kind)) = self.settings.get(id)
                && matches!(kind.as_str(), "value" | "values" | "list")
            {
                self.sink.error(
                    Rule::Meaning,
                    at,
                    format!("pick cannot read \"{name}\" settings of type {kind}"),
                    "use a setting of type switch, number, choice, text or time",
                );
            }
        }
    }

    /// What it works out by itself: each has to be something it remembers, and words.
    pub(super) fn decides(&mut self, doc: &Value) {
        let all = doc.get("decides").and_then(Value::as_object);
        for (id, one) in all.into_iter().flatten() {
            let at = join("decides", id);
            if !doc["my"][id].is_string() {
                self.sink.error(
                    Rule::Names,
                    &at,
                    format!("\"my\" has no text called \"{id}\" to remember it as"),
                    format!("add \"{id}\": \"\" to \"my\""),
                );
            }
            let first = one.get("first").and_then(Value::as_array);
            for (i, word) in first.into_iter().flatten().enumerate() {
                if let Some(condition) = word.get("if") {
                    self.condition(condition, &format!("{at}.first[{i}].if"));
                }
            }
            if let Some(name) = one.get("lasts").and_then(Value::as_str) {
                self.number_name(name, &join(&at, "lasts"));
            }
        }
    }

    /// Counts over lists: each is a number in `my`, and nothing else is remembered by its name.
    pub(super) fn counts(&mut self, doc: &Value) {
        let all = doc.get("counts").and_then(Value::as_object);
        for (id, one) in all.into_iter().flatten() {
            let at = join("counts", id);
            if doc["my"].get(id).is_some() {
                self.sink.error(
                    Rule::Names,
                    &at,
                    format!("\"{id}\" is in \"my\" too"),
                    "take it out of \"my\": a count has no start",
                );
            }
            for key in ["means", "well"] {
                if one.get(key).is_some() && one.get("value").is_none() {
                    self.sink.error(
                        Rule::Meaning,
                        &join(&at, key),
                        format!("\"{key}\" is about the value of each item, and there is none"),
                        "add \"value\", such as \"item.load\"",
                    );
                }
            }
            let Some(of) = one.get("of").and_then(Value::as_str) else {
                continue;
            };
            let place = join(&at, "of");
            let Some(list) = self.name(of, &place) else {
                continue;
            };
            if !self.require(&list, &[Kind::List], "counts items", "a count", of, &place) {
                continue;
            }
            self.frames.push(Frame::of(&list, ""));
            if let Some(condition) = one.get("where") {
                self.condition(condition, &join(&at, "where"));
            }
            if let Some(value) = one.get("value").and_then(Value::as_str) {
                self.name(value, &join(&at, "value"));
            }
            if let Some(well) = one.get("well").and_then(Value::as_str) {
                self.template(well, &join(&at, "well"));
            }
            self.frames.pop();
        }
    }

    /// More about one item of a list.
    pub(super) fn details(&mut self, doc: &Value) {
        let Some(details) = doc.get("details") else {
            return;
        };
        if let Some(of) = details.get("open").and_then(Value::as_str) {
            let id = of.strip_prefix("my.").unwrap_or(of);
            if self.my.contains_key(id) {
                self.used.insert(format!("my.{id}"));
            } else {
                let known: Vec<String> = self.my.keys().map(|k| format!("my.{k}")).collect();
                let known: Vec<&str> = known.iter().map(String::as_str).collect();
                self.sink.error(
                    Rule::Names,
                    "details.open",
                    format!("the widget remembers nothing called \"{of}\""),
                    Self::fix_for(of, &known),
                );
            }
        }
        let list = details
            .get("from")
            .and_then(Value::as_str)
            .and_then(|from| {
                let info = self.name(from, "details.from")?;
                self.require(
                    &info,
                    &[Kind::List],
                    "opens one item of a list",
                    "details",
                    from,
                    "details.from",
                )
                .then_some(info)
            });
        let Some(list) = list else { return };
        self.frames.push(Frame::of(&list, ""));
        if let Some(title) = details.get("title").and_then(Value::as_str) {
            self.template(title, "details.title");
        }
        if let Some(view) = details.get("view") {
            self.arrangement(view, "details.view");
        }
        for (i, opening) in details
            .get("opens")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            if let Some(when) = opening.get("when") {
                self.condition(when, &format!("details.opens[{i}].when"));
            }
        }
        self.frames.pop();
    }
}

/// The names a condition reads, also those written into what it is compared with.
fn collect(condition: &Value, names: &mut Vec<String>) {
    match condition {
        Value::String(name) => names.push(name.strip_prefix('!').unwrap_or(name).to_string()),
        Value::Object(parts) => {
            if let Some(name) = parts.get("value").and_then(Value::as_str) {
                names.push(name.to_string());
            }
            for key in ["above", "below"] {
                if let Some(name) = parts
                    .get(key)
                    .and_then(Value::as_str)
                    .filter(|n| *n != "auto")
                {
                    names.push(name.to_string());
                }
            }
            for key in ["is", "not", "has"] {
                let compared = match parts.get(key) {
                    Some(Value::Array(items)) => items.iter().collect(),
                    Some(one) => vec![one],
                    None => Vec::new(),
                };
                for text in compared.into_iter().filter_map(Value::as_str) {
                    for slot in slots(text).into_iter().flatten() {
                        match slot {
                            Slot::Value { name, .. } => names.push(name),
                            Slot::Of(a, b) => names.extend([a, b]),
                        }
                    }
                }
            }
            for part in ["all", "any"]
                .iter()
                .filter_map(|k| parts.get(*k).and_then(Value::as_array))
                .flatten()
            {
                collect(part, names);
            }
        }
        _ => {}
    }
}
