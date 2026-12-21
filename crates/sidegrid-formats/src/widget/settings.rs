//! Settings and presets: ids that are their own, defaults that fit, and presets that only choose what can be chosen.
use super::Check;
use super::info::Kind;
use crate::explain::join;
use crate::finding::Rule;
use serde_json::{Map, Value};
use std::collections::HashMap;

impl Check<'_> {
    pub(super) fn settings(&mut self, doc: &Value) {
        let all: &[Value] = doc
            .get("settings")
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice);
        let mut first: HashMap<&str, usize> = HashMap::new();
        for (i, setting) in all.iter().enumerate() {
            let at = format!("settings[{i}]");
            if let Some(id) = setting.get("id").and_then(Value::as_str) {
                match first.get(id) {
                    Some(was) => self.sink.error(
                        Rule::Names,
                        &join(&at, "id"),
                        format!("\"{id}\" is used twice, first at settings[{was}]"),
                        "give each setting its own id",
                    ),
                    None => {
                        first.insert(id, i);
                    }
                }
            }
            self.setting(setting, &at);
        }
    }

    fn setting(&mut self, setting: &Value, at: &str) {
        if let Some(condition) = setting.get("if") {
            self.condition(condition, &join(at, "if"));
        }
        if let Some(from) = setting.get("from").and_then(Value::as_str)
            && let Some(info) = self.name(from, &join(at, "from"))
        {
            self.require(
                &info,
                &[Kind::List],
                "takes its options from a list",
                "choice",
                from,
                &join(at, "from"),
            );
        }
        let kind = setting
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        self.options(setting, at);
        if let Some(default) = setting.get("default") {
            if kind == "action" {
                self.action(default, &join(at, "default"));
            }
            let here = join(at, "default");
            if let Err(why) = self.fits(setting, default, false) {
                self.sink.error(
                    Rule::Meaning,
                    &here,
                    format!("the default {why}"),
                    "choose a default the setting can have",
                );
            }
            if let Some(name) = default
                .as_str()
                .filter(|n| kind == "value" && !n.is_empty())
                && let Some(info) = self.name(name, &here)
                && let Some(only) = setting.get("only").and_then(Value::as_array)
            {
                {
                    let kinds: Vec<&str> = only.iter().filter_map(Value::as_str).collect();
                    if info.kind != Kind::Any && !kinds.contains(&info.kind.word()) {
                        self.sink.error(
                            Rule::Meaning,
                            &here,
                            format!(
                                "\"{name}\" is of type {}, and the setting is only for {}",
                                info.kind.word(),
                                kinds.join(", ")
                            ),
                            "choose a value of one of those types",
                        );
                    }
                }
            }
            if kind == "values" {
                for (i, name) in default
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .enumerate()
                {
                    self.name(name, &format!("{here}[{i}]"));
                }
            }
        }
        if kind == "list" {
            self.list_setting(setting, at);
        }
    }

    /// The fields of a list setting are settings too, and the default has an item of them per entry.
    fn list_setting(&mut self, setting: &Value, at: &str) {
        let fields: &[Value] = setting
            .get("fields")
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice);
        let mut ids: Vec<&str> = Vec::new();
        for (i, field) in fields.iter().enumerate() {
            let here = format!("{}[{i}]", join(at, "fields"));
            if let Some(id) = field.get("id").and_then(Value::as_str) {
                if ids.contains(&id) {
                    self.sink.error(
                        Rule::Names,
                        &join(&here, "id"),
                        format!("\"{id}\" is used twice in this list"),
                        "give each field its own id",
                    );
                }
                ids.push(id);
            }
            self.setting(field, &here);
        }
        let size = setting
            .get("default")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        if let Some(max) = setting.get("max").and_then(Value::as_u64)
            && size as u64 > max
        {
            self.sink.error(
                Rule::Meaning,
                &join(at, "default"),
                format!("the default has {size} items, and the list takes at most {max}"),
                "remove some, or raise \"max\"",
            );
        }
        for (i, item) in setting
            .get("default")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            let here = format!("{}[{i}]", join(at, "default"));
            for (key, value) in item.as_object().into_iter().flatten() {
                match fields
                    .iter()
                    .find(|f| f.get("id").and_then(Value::as_str) == Some(key))
                {
                    None => self.sink.error(
                        Rule::Names,
                        &join(&here, key),
                        format!("the list has no field called \"{key}\""),
                        Self::fix_for(key, &ids),
                    ),
                    Some(field) => {
                        if self.fits(field, value, true).is_ok() {
                            self.content(field, value, &join(&here, key));
                        }
                        if let Err(why) = self.fits(field, value, true) {
                            self.sink.error(
                                Rule::Meaning,
                                &join(&here, key),
                                format!("\"{key}\" {why}"),
                                "write it as the field is",
                            );
                        }
                    }
                }
            }
        }
    }

    pub(super) fn presets(&mut self, doc: &Value) {
        let all: &[Value] = doc
            .get("settings")
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice);
        for (i, preset) in doc
            .get("presets")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            let set: &Map<String, Value> = match preset.get("set").and_then(Value::as_object) {
                Some(set) => set,
                None => continue,
            };
            for (id, value) in set {
                let here = format!("presets[{i}].set.{id}");
                match all
                    .iter()
                    .find(|s| s.get("id").and_then(Value::as_str) == Some(id))
                {
                    None => {
                        let known: Vec<&str> =
                            all.iter().filter_map(|s| s.get("id")?.as_str()).collect();
                        self.sink.error(
                            Rule::Names,
                            &here,
                            format!("the widget has no setting called \"{id}\""),
                            Self::fix_for(id, &known),
                        );
                    }
                    Some(setting) => {
                        if self.fits(setting, value, true).is_ok() {
                            self.content(setting, value, &here);
                        }
                        if let Err(why) = self.fits(setting, value, true) {
                            self.sink.error(
                                Rule::Meaning,
                                &here,
                                format!("\"{id}\" {why}"),
                                "choose what the setting can have",
                            );
                        }
                    }
                }
            }
        }
    }

    /// What a value of a setting holds that has to be right: an action is walked like a touch, a value has to exist.
    fn content(&mut self, setting: &Value, value: &Value, at: &str) {
        match setting.get("type").and_then(Value::as_str) {
            Some("action") => self.action(value, at),
            Some("value") => {
                if let Some(name) = value.as_str().filter(|n| !n.is_empty()) {
                    self.name(name, at);
                }
            }
            Some("values") => {
                for (i, name) in value
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .enumerate()
                {
                    self.name(name, &format!("{at}[{i}]"));
                }
            }
            Some("list") => {
                let fields = setting.get("fields").and_then(Value::as_array);
                for (i, item) in value.as_array().into_iter().flatten().enumerate() {
                    for field in fields.into_iter().flatten() {
                        let id = field.get("id").and_then(Value::as_str).unwrap_or_default();
                        if let Some(held) = item.get(id) {
                            self.content(field, held, &format!("{at}[{i}].{id}"));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// No option twice.
    fn options(&mut self, setting: &Value, at: &str) {
        let mut seen: Vec<&Value> = Vec::new();
        for (i, option) in setting
            .get("options")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            let Some(value) = option.get("value") else {
                continue;
            };
            if seen.contains(&value) {
                self.sink.error(
                    Rule::Names,
                    &format!("{}[{i}].value", join(at, "options")),
                    format!("\"{}\" is an option twice", super::plain(value)),
                    "give each option its own value",
                );
            }
            seen.push(value);
        }
    }

    /// Whether a value is one the setting can have, or why not.
    /// The schema has said already when a default is of another shape: `shaped` says it again for what it does not see.
    fn fits(&self, setting: &Value, value: &Value, shaped: bool) -> Result<(), String> {
        let kind = setting
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let many = setting.get("many") == Some(&Value::Bool(true));
        let number = |key: &str| setting.get(key).and_then(Value::as_f64);
        match (kind, value) {
            ("switch", Value::Bool(_)) => Ok(()),
            ("number", Value::Number(n)) => {
                let n = n.as_f64().unwrap_or_default();
                match (number("min"), number("max")) {
                    (Some(min), _) if n < min => Err(format!("{n} is below the lowest, {min}")),
                    (_, Some(max)) if n > max => Err(format!("{n} is above the highest, {max}")),
                    _ => Ok(()),
                }
            }
            ("choice", _) => {
                let picks: Vec<&Value> = match (many, value) {
                    (true, Value::Array(items)) => items.iter().collect(),
                    (true, _) => return Err("has to be a list: the setting takes many".into()),
                    (false, Value::Array(_)) => {
                        return Err("has to be one choice: the setting doesn't take many".into());
                    }
                    (false, one) => vec![one],
                };
                let options = setting.get("options").and_then(Value::as_array);
                for pick in picks {
                    if !pick.is_string() && !pick.is_number() {
                        return Err("has to be text or a number".into());
                    }
                    if let Some(options) = options
                        && !options.iter().any(|o| o.get("value") == Some(pick))
                    {
                        let shown = super::plain(pick);
                        return Err(format!("\"{shown}\" is not one of the options"));
                    }
                }
                Ok(())
            }
            ("text" | "value" | "icon" | "picture", Value::String(_)) => Ok(()),
            ("time", Value::String(_)) => Ok(()),
            ("values", Value::Array(items)) if items.iter().all(Value::is_string) => Ok(()),
            ("action", Value::Object(_) | Value::Array(_)) => Ok(()),
            ("list", Value::Array(items)) if items.iter().all(Value::is_object) => Ok(()),
            _ if !shaped => Ok(()),
            _ => Err(format!(
                "is {}, and a setting of type {kind} cannot have that",
                what(value)
            )),
        }
    }
}

fn what(value: &Value) -> &'static str {
    match value {
        Value::Null => "nothing",
        Value::Bool(_) => "true or false",
        Value::Number(_) => "a number",
        Value::String(_) => "text",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    }
}
