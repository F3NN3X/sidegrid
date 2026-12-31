//! What every value is: from the built-in source.json files, from the plugin.json of the packages that are installed, and from what a
//! source finds out while it runs.
use serde_json::{Map, Value, json};
use sidegrid_formats::embedded_sources;
use sidegrid_formats::names::{self, is_microphone};
use sidegrid_sources::{Described, Kind, other_pcs};
use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

/// What isn't private, but says which sources there are, those of something private too.
const OF_SOURCES: [&str; 2] = ["services", "source.back"];
/// How a source begins that has the readings of one sensor program, whichever is the main one.
pub(super) const OF_PROGRAM: &str = "sensors-";
/// Each display has its own of these, so there is none for a remote.
const OF_DISPLAY: [&str; 2] = ["screen.", "countdown."];

/// What the server has to know of a value to keep it.
#[derive(Debug, Clone, Default)]
pub struct Traits {
    /// How long a reading lasts.
    pub keep: Option<Duration>,
    /// A meter, a spectrum, or a list with a meter in it: it goes out more often.
    pub fast: bool,
    pub history: bool,
    pub is_bool: bool,
    /// For a list: the field that names a row, and those that have a history for each row.
    pub key: Option<String>,
    pub kept: Vec<String>,
    /// Of the fields of a list, those that are true or false.
    pub bools: Vec<String>,
    /// It asks before it is shown.
    pub private: bool,
    /// A remote may read it when the user lets it: neither it nor anything in it is private, and it is no picture, which a remote can't fetch.
    pub for_remotes: bool,
    /// The base unit of a number, and of the fields of a list.
    pub unit: Option<String>,
    pub units: HashMap<String, String>,
    /// The value that says how high a number goes.
    pub top: Option<String>,
    pub words: Arc<Words>,
}

/// What people call a value, and its sign.
#[derive(Debug, Default)]
pub struct Words {
    pub label: Option<String>,
    pub short: Option<String>,
    pub icon: Option<String>,
    /// Of a list: of what each row has.
    pub fields: HashMap<String, Words>,
}

fn words(def: &Value) -> Words {
    let text = |key: &str| def[key].as_str().map(str::to_string);
    let fields = def["fields"].as_object().into_iter().flatten();
    Words {
        label: text("label"),
        short: text("short"),
        icon: text("icon"),
        fields: fields
            .map(|(name, def)| (name.clone(), words(def)))
            .collect(),
    }
}

/// Whether it or anything in it is private, however deep the lists in it are.
fn is_private(def: &Value) -> bool {
    let mut inside = def["fields"].as_object().into_iter().flatten();
    def["private"] == true || inside.any(|(_, field)| is_private(field))
}

/// Whether there is nothing in it but a picture, or a list of nothing but pictures. A remote gets none, so it would only have them fetched.
fn is_picture(def: &Value) -> bool {
    let is = |def: &Value, kinds: &[&str]| def["type"].as_str().is_some_and(|t| kinds.contains(&t));
    let shown = ["picture", "video"];
    let mut inside = def["fields"].as_object().into_iter().flatten();
    let is_any = inside.clone().any(|(_, field)| is(field, &shown));
    is(def, &shown) || is_any && inside.all(|(_, field)| is(field, &shown) || is(field, &["id"]))
}

fn traits(def: &Value, keep: Option<Duration>) -> Traits {
    let kind = |def: &Value| def["type"].as_str().unwrap_or("number").to_string();
    let unit = |def: &Value| def["unit"].as_str().map(str::to_string);
    let mut fields = def["fields"].as_object().into_iter().flatten();
    let units = def["fields"].as_object().into_iter().flatten();
    let units = units.filter_map(|(name, field)| Some((name.clone(), unit(field)?)));
    let has_history =
        |def: &Value| def["history"] == true && matches!(kind(def).as_str(), "number" | "bool");
    let kept = def["fields"].as_object().into_iter().flatten();
    let kept = kept.filter(|(_, field)| has_history(field));
    let bools = def["fields"].as_object().into_iter().flatten();
    let bools = bools.filter(|(_, field)| kind(field) == "bool");
    Traits {
        for_remotes: !is_private(def) && !is_picture(def),
        is_bool: kind(def) == "bool",
        bools: bools.map(|(name, _)| name.clone()).collect(),
        private: def["private"] == true,
        unit: unit(def),
        top: def["max"]
            .as_str()
            .filter(|max| *max != "auto")
            .map(str::to_string),
        units: units.collect(),
        keep,
        fast: matches!(kind(def).as_str(), "meter" | "series")
            || fields.any(|(_, field)| kind(field) == "meter"),
        history: has_history(def),
        kept: kept.map(|(name, _)| name.clone()).collect(),
        key: def["key"].as_str().map(str::to_string),
        words: Arc::new(words(def)),
    }
}

/// The values of one that brings some, by the names it gives them.
#[derive(Default)]
pub struct Declared {
    names: HashMap<String, Traits>,
    /// Names with `*` for a part of them.
    patterns: Vec<(String, Traits)>,
}

impl Declared {
    fn add(&mut self, values: &Value, keep: Option<Duration>) {
        for (name, def) in values.as_object().into_iter().flatten() {
            let traits = traits(def, keep);
            if name.contains('*') {
                self.patterns.push((name.clone(), traits));
            } else {
                self.names.insert(name.clone(), traits);
            }
        }
    }

    fn find(&self, name: &str) -> Option<&Traits> {
        let pattern = || self.patterns.iter().find(|(p, _)| fits(p, name));
        let own = self.names.get(name);
        own.or_else(|| pattern().map(|(_, traits)| traits))
    }

    /// Whether remotes may read it. When several patterns fit, each has to say so.
    fn is_for_remotes(&self, name: &str) -> bool {
        if let Some(own) = self.names.get(name) {
            return own.for_remotes;
        }
        let mut like = self.patterns.iter().filter(|(p, _)| fits(p, name));
        let first = like.next().is_some_and(|(_, traits)| traits.for_remotes);
        first && like.all(|(_, traits)| traits.for_remotes)
    }
}

/// Everything that is declared.
pub struct About {
    own: Declared,
    /// By the id of the package.
    plugins: RwLock<HashMap<String, Arc<Declared>>>,
}

/// The name of a plugin's value, apart: `pkg.publisher.name.connection.path`.
pub struct Named<'a> {
    pub package: &'a str,
    pub connection: &'a str,
    /// The source it is of: all but the path.
    pub source: &'a str,
    pub path: &'a str,
}

pub fn named(name: &str) -> Option<Named<'_>> {
    let mut dots = name.match_indices('.').map(|(at, _)| at);
    let (first, _, third, fourth) = (dots.next()?, dots.next()?, dots.next()?, dots.next()?);
    (&name[..first] == "pkg").then(|| Named {
        package: &name[first + 1..third],
        connection: &name[third + 1..fourth],
        source: &name[..fourth],
        path: &name[fourth + 1..],
    })
}

/// The same values with a place in the middle: `ping.ms` is `ping.<place>.ms` too, and is kept and written down like it.
fn for_places(values: &Value) -> Value {
    let all = values.as_object().into_iter().flatten();
    let all = all.filter_map(|(name, def)| {
        let (source, rest) = name.split_once('.')?;
        Some((format!("{source}.*.{rest}"), def.clone()))
    });
    Value::Object(all.collect())
}

/// Whether a name fits one in which `*` stands for one part. The sound of a microphone fits only one that says so itself.
pub fn fits(pattern: &str, name: &str) -> bool {
    is_microphone(pattern) == is_microphone(name) && names::fits(pattern, name)
}

/// The command a plugin lists under this name, for whichever kind of connection.
pub fn command_of<'a>(plugin: &'a Value, name: &str) -> Option<&'a Value> {
    let all = plugin["commands"].as_object()?;
    let own = all.get(name);
    own.or_else(|| {
        let mut all = all.iter();
        all.find(|(pattern, _)| fits(pattern, name))
            .map(|(_, def)| def)
    })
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
        let mut own = Declared::default();
        for (_, source) in embedded_sources() {
            let keep = source["keep"].as_f64().map(Duration::from_secs_f64);
            own.add(&source["values"], keep);
            if source.get("places").is_some() {
                own.add(&for_places(&source["values"]), keep);
            }
        }
        Self {
            own,
            plugins: RwLock::default(),
        }
    }
}

impl About {
    /// None for what nobody declares.
    fn find(&self, name: &str) -> Option<Traits> {
        let Some(named) = named(name) else {
            return self.own.find(name).cloned();
        };
        let plugins = self.plugins.read();
        let plugins = plugins.unwrap_or_else(PoisonError::into_inner);
        let own = plugins.get(named.package);
        own.and_then(|own| own.find(named.path)).cloned()
    }

    /// What the package of a plugin's value brings now.
    pub fn brought(&self, name: &str) -> Option<Arc<Declared>> {
        let plugins = self.plugins.read();
        let plugins = plugins.unwrap_or_else(PoisonError::into_inner);
        plugins.get(named(name)?.package).cloned()
    }

    /// Whether a remote may read this value, and know that there is one. Not one that nobody declares.
    pub fn is_for_remotes(&self, name: &str) -> bool {
        self.was_for_remotes(name, self.brought(name).as_deref())
    }

    /// The same when its package brings, or brought, this.
    pub fn was_for_remotes(&self, name: &str, brought: Option<&Declared>) -> bool {
        if OF_SOURCES.contains(&name) || OF_DISPLAY.iter().any(|front| name.starts_with(front)) {
            return false;
        }
        let Some(named) = named(name) else {
            return self.own.is_for_remotes(name);
        };
        brought.is_some_and(|own| own.is_for_remotes(named.path))
    }

    pub fn traits(&self, name: &str) -> Traits {
        self.find(name).unwrap_or_default()
    }

    pub fn declares(&self, name: &str) -> bool {
        self.find(name).is_some()
    }

    /// From here on these are the plugins: each package with its plugin.json.
    pub fn brings<'a>(&self, all: impl Iterator<Item = (&'a String, &'a Value)>) {
        let one = |(package, plugin): (&String, &Value)| {
            let mut own = Declared::default();
            own.add(&plugin["values"], None);
            (package.clone(), Arc::new(own))
        };
        let mut plugins = self.plugins.write().unwrap_or_else(PoisonError::into_inner);
        *plugins = all.map(one).collect();
    }

    pub fn has_history(&self, name: &str) -> bool {
        let own = self.find(name).map(|own| own.history);
        own.unwrap_or_else(|| self.list_of(name).is_some())
    }

    /// Whether it is true or false, and not a number.
    pub fn is_bool(&self, name: &str) -> bool {
        match super::known::row_of(name).filter(|_| self.list_of(name).is_some()) {
            Some((list, _, field)) => self.traits(list).bools.iter().any(|own| own == field),
            None => self.traits(name).is_bool,
        }
    }

    /// The list, for a field of one of its rows that has a history.
    pub fn list_of<'a>(&self, name: &'a str) -> Option<&'a str> {
        let (list, _, field) = super::known::row_of(name)?;
        let is_kept = self.traits(list).kept.iter().any(|kept| kept == field);
        (is_kept && !self.declares(name)).then_some(list)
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

/// A value as its source.json has it.
fn declared(source: &str, name: &str, def: &Value) -> Value {
    let mut value = def.as_object().cloned().unwrap_or_default();
    value.insert("id".into(), name.into());
    value.insert("source".into(), source.into());
    value.entry("type").or_insert_with(|| "number".into());
    value.entry("label").or_insert_with(|| name.into());
    value.into()
}

/// The list, as `WireValueList`. `readers` are the sources that run, each with the source.json files it fills, and `described` is what
/// they say of the names they make up. `there` gives the names there are now that fit one with a `*`.
pub fn list(
    readers: &[(&str, &[&str])],
    described: &HashMap<String, Arc<Vec<Described>>>,
    there: impl Fn(&str) -> Vec<String>,
) -> Value {
    let (mut sources, mut values) = (Vec::new(), Vec::new());
    // Rust Panel has a file only for its key: what it says is in the files of the sensors.
    let listed = embedded_sources().iter();
    for (id, source) in listed.filter(|(id, _)| id != sidegrid_sources::rust_panel::ID) {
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
                let made: Vec<_> = made.filter(|d| fits(name, &d.name)).collect();
                // One that its source says nothing of is what the source.json says of all of them.
                // Not of the sensors, which are all described: another one is left from the program that was read before.
                let is_sensors = id == "sensors" || id.starts_with(OF_PROGRAM);
                let is_all = is_sensors && reader.is_some_and(|(r, _)| described.contains_key(*r));
                let rest = if is_all { Vec::new() } else { there(name) };
                let rest = rest
                    .into_iter()
                    .filter(|there| !made.iter().any(|d| d.name == *there));
                values.extend(rest.map(|there| declared(id, &there, def)));
                values.extend(made.into_iter().map(|d| found_out(id, d)));
                continue;
            }
            values.push(declared(id, name, def));
        }
    }
    json!({ "sources": sources, "values": values })
}

/// Every other PC as a source of its own, with its title, and its values with it. `pcs` gives the id and the title of each. A value of
/// one that is gone goes with it.
pub fn apart(list: &mut Value, pcs: Vec<(String, String)>) {
    let front = |id: &str| format!("{}.{id}", other_pcs::ID);
    if let Some(all) = list["sources"].as_array_mut() {
        let own = all.iter().position(|one| one["id"] == other_pcs::ID);
        let Some(own) = own.map(|at| all.remove(at)) else {
            return;
        };
        all.extend(pcs.iter().map(|(id, title)| {
            let mut one = own.clone();
            one["id"] = front(id).into();
            one["title"] = title.as_str().into();
            one
        }));
    }
    let of = |name: &str| {
        let mut ids = pcs.iter().map(|(id, _)| front(id));
        ids.find(|id| {
            name.strip_prefix(id.as_str())
                .is_some_and(|rest| rest.starts_with('.'))
        })
    };
    if let Some(all) = list["values"].as_array_mut() {
        all.retain_mut(|value| {
            if value["source"] != other_pcs::ID {
                return true;
            }
            let id = value["id"].as_str().and_then(of);
            id.map(|id| value["source"] = id.into()).is_some()
        });
    }
}

/// Each place of the user's own, as a source with its values: `weather.oslo` with `weather.oslo.temp`. What a card with that place reads
/// is what the same value without a place is. `places` gives the id and the title of those of a source.
pub fn of_places(
    readers: &[(&str, &[&str])],
    places: impl Fn(&str) -> Vec<(String, String)>,
) -> (Vec<Value>, Vec<Value>) {
    let (mut sources, mut values) = (Vec::new(), Vec::new());
    let with_places = embedded_sources().iter();
    for (id, source) in with_places.filter(|(_, source)| source.get("places").is_some()) {
        let reader = readers
            .iter()
            .find(|(_, fills)| fills.contains(&id.as_str()));
        for (place, title) in places(id) {
            let own = format!("{id}.{place}");
            let mut told = json!({ "id": own, "title": title });
            if let Some((reader, _)) = reader {
                told["reader"] = (*reader).into();
            }
            sources.push(told);
            for (name, def) in source["values"].as_object().into_iter().flatten() {
                if let Some((_, rest)) = name.split_once('.') {
                    values.push(declared(&own, &format!("{own}.{rest}"), def));
                }
            }
        }
    }
    (sources, values)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sidegrid_formats::types::WireValueList;

    /// Good test, it found this: a source file that its schema allows was refused.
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
        let there = |pattern: &str| {
            let all = ["cpu.one.cores", "sensors.libre.a"].iter();
            let all = all.filter(|name| fits(pattern, name));
            all.map(|name| name.to_string()).collect()
        };
        let list = list(&[("sensor-api", &["pc", "sensors"])], &described, there);
        let list: WireValueList = serde_json::from_value(list).expect("as the schema has it");
        let named = |name: &str| list.values.iter().find(|v| v.id == name);
        assert_eq!(named("sensors.libre.a").expect("there").source, "sensors");
        assert_eq!(named("cpu.load").expect("there").source, "pc");
        assert!(named("sensors.*.*").is_none());
        let named_so = list.values.iter().filter(|v| v.id == "sensors.libre.a");
        assert_eq!(named_so.count(), 1);
        let none = HashMap::from([("sensor-api".to_string(), Arc::default())]);
        let after = super::list(&[("sensor-api", &["pc", "sensors"])], &none, there);
        assert!(!after.to_string().contains("sensors.libre.a"), "it is gone");
        let fields = |name: &str| named(name).expect("there").fields.clone();
        assert_eq!(
            json!(fields("cpu.one.cores")),
            json!(fields("cpu.cores")),
            "the cores of each processor have units"
        );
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
        for name in [
            "audio.devices",
            "audio.spectrum",
            "audio.pitch.output-a",
            "audio.microphone.input-a",
            "wavelink.mixes",
        ] {
            assert!(about.traits(name).fast, "{name}");
        }
        assert!(!about.traits("audio.channels").fast);
        let is_open = |name: &str| about.is_for_remotes(name) && !about.traits(name).private;
        assert!(is_open("audio.pitch.output-a") && !is_open("audio.microphone.input-a"));
        // A list with names in it is told, one of pictures alone isn't.
        assert!(is_open("steam.friends") && !is_open("steam.faces"));
        // One of several places is kept as the first is.
        assert!(about.has_history("ping.nas.ms") && !about.has_history("ping.nas.name"));
    }
}
