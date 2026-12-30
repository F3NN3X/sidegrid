//! Settings and presets: ids that are their own, defaults that fit, and presets that only choose what can be chosen.
use super::Check;
use super::info::{Info, Kind};
use crate::explain::join;
use crate::finding::Rule;
use crate::foreign::is_personal;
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
            if setting.get("of").is_some() {
                self.sink.error(
                    Rule::Meaning,
                    &join(&at, "of"),
                    "\"of\" is only for a field of a list",
                    "take it out, or put the number in a list beside its value",
                );
            }
            self.setting(setting, &at);
        }
    }

    fn setting(&mut self, setting: &Value, at: &str) {
        if let Some(condition) = setting.get("if") {
            self.condition(condition, &join(at, "if"));
        }
        let (wholes, names) = (self.reach.wholes.clone(), self.reach.names.clone());
        if let Some(from) = setting.get("from").and_then(Value::as_str)
            && let Some(info) = self.chosen_name(from, &join(at, "from"))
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
        if let Some(says) = setting.get("says").and_then(Value::as_str)
            && let Some(info) = self.chosen_name(says, &join(at, "says"))
        {
            let here = join(at, "says");
            self.require(&info, &[Kind::Text], "shows a text", "choice", says, &here);
        }
        if setting.get("auto").is_none() {
            // Only who chooses reads what there is to choose from.
            self.reach.wholes = wholes;
            let from = setting.get("from").and_then(Value::as_str);
            if self.chosen.is_some() && from.is_some_and(is_personal) {
                // On a card only what was chosen is shown: a display isn't told which servers the user is on.
                self.reach.names = names;
            }
        }
        if let Some(auto) = setting.get("auto").and_then(Value::as_str) {
            self.auto_row(setting, auto, &join(at, "auto"));
        } else if setting.get("stays") == Some(&Value::Bool(true)) {
            self.sink.error(
                Rule::Meaning,
                &join(at, "stays"),
                "\"stays\" is only for a choice whose Auto is a row of a list",
                "take it out, or name a value with the key of a row under \"auto\"",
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
            if let Err(why) = fits(setting, default, false) {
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
                && let Some(info) = self.chosen_name(name, &here)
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
                    self.chosen_name(name, &format!("{here}[{i}]"));
                }
            }
        }
        if kind == "list" {
            self.list_setting(setting, at);
        }
    }

    /// Auto as one row of the list: a value holds its key.
    fn auto_row(&mut self, setting: &Value, auto: &str, at: &str) {
        if setting.get("from").is_none() || setting.get("many") == Some(&Value::Bool(true)) {
            self.sink.error(
                Rule::Meaning,
                at,
                format!("\"{auto}\" requires a single list row selection"),
                "add \"from\": the list, and leave out \"many\"; or write \"auto\": true",
            );
        }
        // It could come back to the setting itself.
        if auto.contains('{') || auto.starts_with("set.") || auto.starts_with("my.") {
            self.sink.error(
                Rule::Meaning,
                at,
                format!("Auto requires a source value. \"{auto}\" is unavailable"),
                "name a value that holds the key of a row, such as gpu.id",
            );
        } else if let Some(info) = self.chosen_name(auto, at) {
            let keys = [Kind::Id, Kind::Text, Kind::Word, Kind::Number];
            self.require(&info, &keys, "takes a key for Auto", "choice", auto, at);
        }
    }

    /// The field that names the rows is one of theirs, and something that can be a name.
    fn list_key(&mut self, setting: &Value, ids: &[&str], at: &str) {
        let Some(key) = setting.get("key").and_then(Value::as_str) else {
            return;
        };
        let here = join(at, "key");
        let info = Info::of_setting(setting);
        match info.field(key) {
            None => self.sink.error(
                Rule::Names,
                &here,
                format!("the list has no field called \"{key}\""),
                Self::fix_for(key, ids),
            ),
            Some(field) => {
                let keys = [Kind::Text, Kind::Number];
                self.require(field, &keys, "is found by a key", "row", key, &here);
            }
        }
    }

    /// A number in the unit of a value: that value is a field beside it.
    fn number_of(&mut self, field: &Value, beside: &[Value], ids: &[&str], at: &str) {
        let Some(of) = field.get("of").and_then(Value::as_str) else {
            return;
        };
        let here = join(at, "of");
        match beside.iter().find(|f| f["id"] == of) {
            None => self.sink.error(
                Rule::Names,
                &here,
                format!("the list has no field called \"{of}\""),
                Self::fix_for(of, ids),
            ),
            Some(other) if other["type"] != "value" => self.sink.error(
                Rule::Meaning,
                &here,
                format!("\"{of}\" is no value, so it has no unit"),
                "name a field of type value",
            ),
            Some(_) => {}
        }
    }

    /// The fields of a list setting are settings too, and the default has an item of them per entry.
    fn list_setting(&mut self, setting: &Value, at: &str) {
        let fields: &[Value] = setting
            .get("fields")
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice);
        fn id_of(field: &Value) -> Option<&str> {
            field.get("id")?.as_str()
        }
        let ids: Vec<&str> = fields.iter().filter_map(id_of).collect();
        for (i, field) in fields.iter().enumerate() {
            let here = format!("{}[{i}]", join(at, "fields"));
            if let Some(id) = id_of(field)
                && fields[..i].iter().any(|before| id_of(before) == Some(id))
            {
                self.sink.error(
                    Rule::Names,
                    &join(&here, "id"),
                    format!("\"{id}\" is used twice in this list"),
                    "give each field its own id",
                );
            }
            self.setting(field, &here);
            self.number_of(field, fields, &ids, &here);
        }
        self.list_key(setting, &ids, at);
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
                        self.no_picture(Some(field), value, &join(&here, key));
                        if fits(field, value, true).is_ok() {
                            self.content(field, value, &join(&here, key));
                        }
                        if let Err(why) = fits(field, value, true) {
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
            let set: &Map<String, Value> = match preset.get("settings").and_then(Value::as_object) {
                Some(set) => set,
                None => continue,
            };
            for (id, value) in set {
                let here = format!("presets[{i}].settings.{id}");
                self.chosen(all, id, value, &here);
                let setting = all
                    .iter()
                    .find(|s| s.get("id").and_then(Value::as_str) == Some(id));
                self.no_picture(setting, value, &here);
            }
        }
    }

    /// A picture setting is for the user's own picture: a widget that chose one could show it from anywhere, unasked.
    fn no_picture(&mut self, setting: Option<&Value>, value: &Value, here: &str) {
        let mut found = Vec::new();
        if let Some(setting) = setting {
            super::card::pictured(setting, value, here, &mut found);
        }
        for (at, text) in found {
            if !text.is_empty() && !is("IconName", &Value::String(text)) {
                self.sink.error(
                    Rule::Meaning,
                    &at,
                    "a widget cannot choose the picture: the setting is for the user's own",
                    "leave it out",
                );
            }
        }
    }

    /// One setting given a value, by a preset or by a card: the widget has the setting, and it can have the value.
    pub(super) fn chosen(&mut self, all: &[Value], id: &str, value: &Value, here: &str) {
        match all
            .iter()
            .find(|s| s.get("id").and_then(Value::as_str) == Some(id))
        {
            None => {
                let known: Vec<&str> = all.iter().filter_map(|s| s.get("id")?.as_str()).collect();
                self.sink.error(
                    Rule::Names,
                    here,
                    format!("the widget has no setting called \"{id}\""),
                    Self::fix_for(id, &known),
                );
            }
            Some(setting) => {
                if fits(setting, value, true).is_ok() {
                    self.content(setting, value, here);
                }
                if let Err(why) = fits(setting, value, true) {
                    self.sink.error(
                        Rule::Meaning,
                        here,
                        format!("\"{id}\" {why}"),
                        "choose what the setting can have",
                    );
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
                    self.chosen_name(name, at);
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
                    self.chosen_name(name, &format!("{at}[{i}]"));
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
}

/// Whether a value is one the setting can have, or why not.
/// The schema has said already when a default is of another shape: `shaped` says it again for what it does not see.
pub(super) fn fits(setting: &Value, value: &Value, shaped: bool) -> Result<(), String> {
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
            if let Some(most) = number("most").filter(|most| picks.len() as f64 > *most) {
                return Err(format!("has more than {most} choices"));
            }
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
        ("picture" | "icon" | "time", Value::String(text)) if text.is_empty() => Ok(()),
        ("picture", Value::String(text)) if !is("Picture", value) => {
            Err(format!("\"{text}\" is not a picture"))
        }
        ("icon", Value::String(text)) if !is("IconName", value) => Err(format!(
            "\"{text}\" is not an icon that comes with Sidegrid"
        )),
        ("time", Value::String(text)) if shaped && !is_time(text) => Err(format!(
            "\"{text}\" is not a date and a time, such as 2027-01-01T00:00"
        )),
        ("text" | "value" | "icon" | "picture" | "time", Value::String(_)) => Ok(()),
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

/// Whether a value is what the definition with this title says.
fn is(title: &str, value: &Value) -> bool {
    crate::bundle::validator(title).is_some_and(|v| v.is_valid(value))
}

/// Whether a text is written as `2027-01-01T00:00`.
fn is_time(text: &str) -> bool {
    text.len() == 16
        && text.bytes().zip(b"0000-00-00T00:00").all(|(c, &like)| {
            if like == b'0' {
                c.is_ascii_digit()
            } else {
                c == like
            }
        })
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
