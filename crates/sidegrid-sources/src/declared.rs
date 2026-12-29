//! What the source.json files say a value is, and a check that a reading is that.
use crate::reading::Kind;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// The source.json of every source that is written here. `app` comes with the server.
const BUILTIN: [(&str, &str); 35] = [
    (
        "agents",
        include_str!("../../../builtin/sources/agents/source.json"),
    ),
    (
        "audio",
        include_str!("../../../builtin/sources/audio/source.json"),
    ),
    (
        "batteries",
        include_str!("../../../builtin/sources/batteries/source.json"),
    ),
    (
        "calendar",
        include_str!("../../../builtin/sources/calendar/source.json"),
    ),
    (
        "chat",
        include_str!("../../../builtin/sources/chat/source.json"),
    ),
    (
        "clock",
        include_str!("../../../builtin/sources/clock/source.json"),
    ),
    (
        "deck",
        include_str!("../../../builtin/sources/deck/source.json"),
    ),
    (
        "discord",
        include_str!("../../../builtin/sources/discord/source.json"),
    ),
    (
        "game",
        include_str!("../../../builtin/sources/game/source.json"),
    ),
    (
        "games",
        include_str!("../../../builtin/sources/games/source.json"),
    ),
    (
        "heart",
        include_str!("../../../builtin/sources/heart/source.json"),
    ),
    (
        "infopanel",
        include_str!("../../../builtin/sources/infopanel/source.json"),
    ),
    (
        "news",
        include_str!("../../../builtin/sources/news/source.json"),
    ),
    (
        "energy",
        include_str!("../../../builtin/sources/energy/source.json"),
    ),
    (
        "internet",
        include_str!("../../../builtin/sources/internet/source.json"),
    ),
    (
        "media",
        include_str!("../../../builtin/sources/media/source.json"),
    ),
    (
        "meld",
        include_str!("../../../builtin/sources/meld/source.json"),
    ),
    (
        "obs",
        include_str!("../../../builtin/sources/obs/source.json"),
    ),
    (
        "onair",
        include_str!("../../../builtin/sources/onair/source.json"),
    ),
    (
        "pc",
        include_str!("../../../builtin/sources/pc/source.json"),
    ),
    (
        "openrgb",
        include_str!("../../../builtin/sources/openrgb/source.json"),
    ),
    (
        "ping",
        include_str!("../../../builtin/sources/ping/source.json"),
    ),
    (
        "rust-panel",
        include_str!("../../../builtin/sources/rust-panel/source.json"),
    ),
    (
        "sensors",
        include_str!("../../../builtin/sources/sensors/source.json"),
    ),
    (
        "sensors-infopanel",
        include_str!("../../../builtin/sources/sensors-infopanel/source.json"),
    ),
    (
        "sensors-pc",
        include_str!("../../../builtin/sources/sensors-pc/source.json"),
    ),
    (
        "sensors-rust-panel",
        include_str!("../../../builtin/sources/sensors-rust-panel/source.json"),
    ),
    (
        "spotify",
        include_str!("../../../builtin/sources/spotify/source.json"),
    ),
    (
        "steam",
        include_str!("../../../builtin/sources/steam/source.json"),
    ),
    (
        "streamerbot",
        include_str!("../../../builtin/sources/streamerbot/source.json"),
    ),
    (
        "timer",
        include_str!("../../../builtin/sources/timer/source.json"),
    ),
    (
        "twitch",
        include_str!("../../../builtin/sources/twitch/source.json"),
    ),
    (
        "wavelink",
        include_str!("../../../builtin/sources/wavelink/source.json"),
    ),
    (
        "weather",
        include_str!("../../../builtin/sources/weather/source.json"),
    ),
    (
        "youtube",
        include_str!("../../../builtin/sources/youtube/source.json"),
    ),
];

/// The values some source.json files declare, by name. A name with `*` for a part of it stands for any name that fits.
#[derive(Debug, Default)]
pub struct Declared {
    values: BTreeMap<String, Value>,
    /// Seconds a reading lasts, by the name it is declared under.
    keep: BTreeMap<String, f64>,
}

impl Declared {
    /// From the built-in source.json files with these ids.
    pub fn builtin(ids: &[&str]) -> Self {
        let mut declared = Self::default();
        for id in ids {
            match BUILTIN.iter().find(|(known, _)| known == id) {
                Some((_, text)) => declared.add(text),
                None => panic!("no built-in source {id} is written here"),
            }
        }
        declared
    }

    fn add(&mut self, text: &str) {
        let Ok(Value::Object(source)) = serde_json::from_str::<Value>(text) else {
            return;
        };
        let keep = source.get("keep").and_then(Value::as_f64);
        let places = source.get("places").is_some();
        for (name, def) in source
            .get("values")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            // A source with places has every value for each place too: `weather.temp` is also `weather.<place>.temp`.
            let also = places
                .then(|| name.split_once('.'))
                .flatten()
                .map(|(source, rest)| format!("{source}.*.{rest}"));
            for name in std::iter::once(name.clone()).chain(also) {
                self.values.insert(name.clone(), def.clone());
                if let Some(keep) = keep {
                    self.keep.insert(name, keep);
                }
            }
        }
    }

    /// The declared name that a name is: itself, or the one with `*` that it fits. What it is called when something is said of it.
    pub fn pattern(&self, name: &str) -> Option<&str> {
        self.values
            .get_key_value(name)
            .map(|(k, _)| k.as_str())
            .or_else(|| {
                self.values
                    .keys()
                    .find(|pattern| matches(pattern, name))
                    .map(String::as_str)
            })
    }

    /// The definition of a name: its own, or the one with `*` that fits.
    pub fn find(&self, name: &str) -> Option<&Value> {
        self.values.get(name).or_else(|| {
            self.values
                .iter()
                .find_map(|(pattern, def)| matches(pattern, name).then_some(def))
        })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.values.keys().map(String::as_str)
    }

    /// Seconds a reading of this name lasts, when its source says.
    pub fn keep(&self, name: &str) -> Option<f64> {
        self.keep
            .get(name)
            .or_else(|| {
                self.keep
                    .iter()
                    .find_map(|(pattern, keep)| matches(pattern, name).then_some(keep))
            })
            .copied()
    }

    /// Whether a reading is what its name was declared to be. `made` is what the source said about a name it made up.
    pub fn check(&self, name: &str, value: &Value, made: Option<Kind>) -> Result<(), String> {
        let def = self.find(name).ok_or("it is not declared")?;
        if value.is_null() {
            return Ok(());
        }
        let kind = match made {
            Some(Kind::Number) => "number",
            Some(Kind::Text) => "text",
            None => def.get("type").and_then(Value::as_str).unwrap_or("number"),
        };
        fits(kind, def, value)
    }
}

/// Whether a name fits a declared one, in which `*` stands for one part.
fn matches(pattern: &str, name: &str) -> bool {
    let (p, n): (Vec<&str>, Vec<&str>) = (pattern.split('.').collect(), name.split('.').collect());
    p.len() == n.len() && p.iter().zip(&n).all(|(a, b)| *a == "*" || a == b)
}

fn fits(kind: &str, def: &Value, value: &Value) -> Result<(), String> {
    // What kind of thing it is is said, never the thing itself: it may be a title, a name of a device, anything.
    let wrong = |wanted: &str| {
        Err(format!(
            "it is declared as {wanted}, and this is {}",
            kind_of(value)
        ))
    };
    match kind {
        "number" | "time" if !value.is_number() => wrong(kind),
        "text" | "id" | "picture" | "video" | "color" if !value.is_string() => wrong(kind),
        "bool" if !value.is_boolean() => wrong(kind),
        "word" => match value.as_str() {
            None => wrong("a word"),
            Some(word) => match def.get("states").and_then(Value::as_object) {
                Some(states) if !states.contains_key(word) => {
                    Err("it is not one of its words".into())
                }
                _ => Ok(()),
            },
        },
        "list" => list(def, value),
        _ => Ok(()),
    }
}

/// What a value is, in a word.
fn kind_of(value: &Value) -> &'static str {
    match value {
        Value::Null => "nothing",
        Value::Bool(_) => "a bool",
        Value::Number(_) => "a number",
        Value::String(_) => "text",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    }
}

fn list(def: &Value, value: &Value) -> Result<(), String> {
    let Some(rows) = value.as_array() else {
        return Err("a list is an array of rows".into());
    };
    let empty = Map::new();
    let fields = def
        .get("fields")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let key = def.get("key").and_then(Value::as_str).unwrap_or_default();
    let mut seen = Vec::new();
    for row in rows {
        let Some(row) = row.as_object() else {
            return Err("a row is an object".into());
        };
        match row.get(key) {
            Some(id) if !id.is_null() && !seen.contains(&id) => seen.push(id),
            Some(id) if !id.is_null() => return Err(format!("two rows have the same {key}")),
            _ => return Err(format!("a row has no {key}")),
        }
        for (field, value) in row {
            let Some(field_def) = fields.get(field) else {
                return Err("a row has a field that the list does not have".into());
            };
            if value.is_null() {
                continue;
            }
            let kind = field_def
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("number");
            fits(kind, field_def, value).map_err(|why| format!("in {field}: {why}"))?;
        }
    }
    Ok(())
}
