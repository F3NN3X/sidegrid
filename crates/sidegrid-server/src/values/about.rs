//! What every value is: from the built-in source.json files, and from what a source finds out while it runs.
use serde_json::{Map, Value, json};
use sidegrid_formats::embedded_sources;
use sidegrid_sources::{Described, Kind};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

/// What the server has to know of a value to keep it.
#[derive(Debug, Clone, Default)]
pub struct Traits {
    /// How long a reading lasts.
    pub keep: Option<Duration>,
    /// A meter, a spectrum, or a list with a meter in it: it goes out more often.
    pub fast: bool,
    pub history: bool,
    /// For a list: the field that names a row.
    pub key: Option<String>,
    /// It asks before it is shown.
    pub private: bool,
    /// The base unit of a number, and of the fields of a list.
    pub unit: Option<String>,
    pub units: HashMap<String, String>,
}

fn traits(def: &Value, keep: Option<Duration>) -> Traits {
    let kind = |def: &Value| def["type"].as_str().unwrap_or("number").to_string();
    let unit = |def: &Value| def["unit"].as_str().map(str::to_string);
    let mut fields = def["fields"].as_object().into_iter().flatten();
    let units = def["fields"].as_object().into_iter().flatten();
    let units = units.filter_map(|(name, field)| Some((name.clone(), unit(field)?)));
    Traits {
        private: def["private"] == true,
        unit: unit(def),
        units: units.collect(),
        keep,
        fast: matches!(kind(def).as_str(), "meter" | "series")
            || fields.any(|(_, field)| kind(field) == "meter"),
        history: def["history"] == true && matches!(kind(def).as_str(), "number" | "bool"),
        key: def["key"].as_str().map(str::to_string),
    }
}

/// Everything that is declared.
pub struct About {
    names: HashMap<&'static str, Traits>,
    /// Names with `*` for a part of them.
    patterns: Vec<(&'static str, Traits)>,
}

/// Whether a name fits one in which `*` stands for one part.
pub fn fits(pattern: &str, name: &str) -> bool {
    pattern.split('.').count() == name.split('.').count()
        && pattern
            .split('.')
            .zip(name.split('.'))
            .all(|(a, b)| a == "*" || a == b)
}

/// The source.json that declares a value: also one row of a list, and a value of one of several places.
pub fn source_of(name: &str) -> Option<&'static str> {
    let list = super::known::row_of(name).map(|(list, ..)| list);
    let declares = |source: &Value, name: &str| {
        let values = source["values"].as_object();
        values.is_some_and(|all| all.keys().any(|key| fits(key, name)))
    };
    let mut all = embedded_sources().iter();
    let found = all.find(|(id, source)| {
        declares(source, name)
            || list.is_some_and(|list| declares(source, list))
            || (source.get("places").is_some() && name.split('.').next() == Some(id.as_str()))
    });
    found.map(|(id, _)| id.as_str())
}

impl Default for About {
    fn default() -> Self {
        let (mut names, mut patterns) = (HashMap::new(), Vec::new());
        for (_, source) in embedded_sources() {
            let keep = source["keep"].as_f64().map(Duration::from_secs_f64);
            for (name, def) in source["values"].as_object().into_iter().flatten() {
                let traits = traits(def, keep);
                if name.contains('*') {
                    patterns.push((name.as_str(), traits));
                } else {
                    names.insert(name.as_str(), traits);
                }
            }
        }
        Self { names, patterns }
    }
}

impl About {
    pub fn traits(&self, name: &str) -> Traits {
        let own = self.names.get(name);
        let own = own.or_else(|| {
            self.patterns
                .iter()
                .find(|(p, _)| fits(p, name))
                .map(|(_, t)| t)
        });
        own.cloned().unwrap_or_default()
    }

    pub fn has_history(&self, name: &str) -> bool {
        self.traits(name).history
    }
}

fn found_out(source: &str, value: &Described) -> Value {
    let mut told = Map::new();
    let kind = match value.kind {
        Kind::Number => "number",
        Kind::Text => "text",
    };
    for (key, text) in [
        ("id", Some(value.name.as_str())),
        ("source", Some(source)),
        ("label", Some(value.label.as_str())),
        ("type", Some(kind)),
        ("unit", value.unit),
        ("suffix", value.suffix.as_deref()),
    ] {
        if let Some(text) = text {
            told.insert(key.into(), text.into());
        }
    }
    told.into()
}

/// The list, as `WireValueList`. `readers` are the sources that run, each with the source.json files it fills, and `described` is what
/// they say of the names they make up.
pub fn list(
    readers: &[(&str, &[&str])],
    described: &HashMap<String, Arc<Vec<Described>>>,
) -> Value {
    let (mut sources, mut values) = (Vec::new(), Vec::new());
    for (id, source) in embedded_sources() {
        let reader = readers
            .iter()
            .find(|(_, fills)| fills.contains(&id.as_str()));
        let mut told = json!({ "id": id, "title": source["title"] });
        if let Some(about) = source.get("about") {
            told["about"] = about.clone();
        }
        if let Some((reader, _)) = reader {
            told["reader"] = (*reader).into();
        }
        sources.push(told);
        for (name, def) in source["values"].as_object().into_iter().flatten() {
            if name.contains('*') {
                let made = reader.and_then(|(reader, _)| described.get(*reader));
                let made = made.into_iter().flat_map(|all| all.iter());
                let made = made.filter(|d| fits(name, &d.name));
                values.extend(made.map(|d| found_out(id, d)));
                continue;
            }
            let mut value = def.as_object().cloned().unwrap_or_default();
            value.insert("id".into(), name.as_str().into());
            value.insert("source".into(), id.as_str().into());
            value.entry("type").or_insert_with(|| "number".into());
            value.entry("label").or_insert_with(|| name.as_str().into());
            values.push(value.into());
        }
    }
    json!({ "sources": sources, "values": values })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sidegrid_formats::types::WireValueList;

    #[test]
    fn the_list_is_what_its_schema_says() {
        let made = Described {
            name: "sensors.libre.a".into(),
            label: "A name that is far longer than the sixty characters a label of ours can have"
                .into(),
            kind: Kind::Number,
            unit: None,
            suffix: Some("mol".into()),
        };
        let described = HashMap::from([("sensor-api".to_string(), Arc::new(vec![made]))]);
        let list = list(&[("sensor-api", &["pc", "sensors"])], &described);
        let list: WireValueList = serde_json::from_value(list).expect("as the schema has it");
        let named = |name: &str| list.values.iter().find(|v| v.id == name);
        assert_eq!(named("sensors.libre.a").expect("there").source, "sensors");
        assert_eq!(named("cpu.load").expect("there").source, "pc");
        assert!(named("sensors.*.*").is_none());
        let reader = |id: &str| {
            list.sources
                .iter()
                .find(|s| s.id == id)
                .map(|s| s.reader.clone())
        };
        assert_eq!(reader("pc"), Some(Some("sensor-api".into())));
        assert_eq!(reader("weather"), Some(None));

        let about = About::default();
        assert_eq!(about.traits("cpu.load").keep, Some(Duration::from_secs(12)));
        assert!(about.has_history("cpu.load") && !about.has_history("cpu.name"));
        assert_eq!(
            about.traits("sensors.libre.a").keep,
            Some(Duration::from_secs(12))
        );
        for name in ["audio.devices", "audio.spectrum", "wavelink.mixes"] {
            assert!(about.traits(name).fast, "{name}");
        }
        assert!(!about.traits("audio.channels").fast);
    }
}
