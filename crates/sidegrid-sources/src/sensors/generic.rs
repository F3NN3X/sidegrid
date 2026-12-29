//! Every reading of a sensor program as `<front>.<source>.<id>`, where the front is `sensors` or that of one program, with a label, a type and a base unit worked out from its unit.
use super::heart;
use super::units::Unknown;
use super::wire::Sensor;
use crate::reading::{Described, Kind, Reading};
use std::collections::{HashMap, HashSet};

/// The longest label a value may have.
const LABEL: usize = 60;
/// The longest part of a name.
const ID: usize = 60;
/// What a hash adds to a part: a dash and six letters.
const HASH: usize = 7;

/// What a name begins with.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Front<'a> {
    /// Whichever program is the main one.
    Main,
    RustPanel,
    InfoPanel,
    /// Rust Panel on another PC, by the id of its connection.
    Pc(&'a str),
}

pub struct Everything {
    pub described: Vec<Described>,
    pub readings: Vec<Reading>,
    pub unknown: Unknown,
}

/// `kinds` is what each name was when it was first met: one that changes between number and text stays what it was, and the other is empty.
pub fn all(front: Front<'_>, sensors: &[Sensor], kinds: &mut HashMap<String, Kind>) -> Everything {
    let mut every = Everything {
        described: Vec::new(),
        readings: Vec::new(),
        unknown: Unknown::default(),
    };
    let open = sensors.iter().filter(|one| !heart::is_rate(&one.key));
    for sensor in open {
        let name = name_of(front, &sensor.key);
        let is_text = sensor.number.is_none() && sensor.text.is_some();
        let seen = if is_text { Kind::Text } else { Kind::Number };
        let kind = *kinds.entry(name.clone()).or_insert(seen);
        let scale = sensor.scale();
        // A plugin can count in whatever it likes. Its unit is shown as it is, and nothing is wrong.
        let is_of_plugin = ["plugins.", "infopanel."]
            .iter()
            .any(|of| sensor.key.starts_with(of));
        if kind == Kind::Number && scale.is_none() && !is_of_plugin {
            every.unknown.add(&sensor.unit);
        }
        every.described.push(Described {
            name: name.clone(),
            label: sensor.name.chars().take(LABEL).collect(),
            kind,
            unit: scale.filter(|_| kind == Kind::Number).and_then(|s| s.unit),
            suffix: (scale.is_none() && kind == Kind::Number).then(|| sensor.unit.clone()),
        });
        every
            .readings
            .push(match (kind == seen, kind, sensor.base()) {
                (true, Kind::Text, _) => {
                    Reading::new(name, sensor.text.clone().unwrap_or_default())
                }
                (true, Kind::Number, Some(number)) => Reading::number(name, number),
                _ => Reading::empty(name),
            });
    }
    every
}

/// What a name was when it was first met is kept, but not of every name that a program ever made up.
pub fn forget(kinds: &mut HashMap<String, Kind>, now: &[Described], most: usize) {
    if kinds.len() > most {
        let names: HashSet<&str> = now.iter().map(|one| one.name.as_str()).collect();
        kinds.retain(|name, _| names.contains(name.as_str()));
    }
}

/// `libre.some_id` is `sensors.libre.some-id`, or the same with another front. The name comes from the key alone, never from where the key is in a list.
pub fn name_of(front: Front<'_>, key: &str) -> String {
    let (source, id) = key.split_once('.').unwrap_or(("sensor", key));
    let (source, id) = (id_of(source, ID), id_of(id, ID));
    match front {
        Front::Main => format!("sensors.{source}.{id}"),
        Front::RustPanel => format!("sensors-rust-panel.{source}.{id}"),
        Front::InfoPanel => format!("sensors-infopanel.{source}.{id}"),
        Front::Pc(pc) => format!("sensors-pc.{pc}.{source}.{id}"),
    }
}

/// What all names with this front are below, such as `sensors-pc.gaming`.
pub fn below(front: Front<'_>) -> String {
    let name = name_of(front, "a.b");
    name.trim_end_matches(".a.b").to_string()
}

/// A part of a name is small letters, digits and dashes, at most `longest`. When something had to be changed beyond a `_` for a `-`, or cut,
/// six letters of a hash of the original come behind it, so that two keys do not meet.
pub fn id_of(text: &str, longest: usize) -> String {
    let mut lost = false;
    let mapped: String = text
        .chars()
        .map(|c| match c {
            'a'..='z' | '0'..='9' => c,
            '_' => '-',
            // An underline is written as a dash, so a key with a dash of its own is marked.
            '-' => {
                lost = true;
                '-'
            }
            c if c.is_ascii_uppercase() => {
                lost = true;
                c.to_ascii_lowercase()
            }
            _ => {
                lost = true;
                '-'
            }
        })
        .collect();
    let mut id = String::new();
    for c in mapped.chars() {
        if c != '-' || !(id.is_empty() || id.ends_with('-')) {
            id.push(c);
        }
    }
    id = id.trim_end_matches('-').to_string();
    lost |= id.len() != mapped.len();
    if id.is_empty() {
        id = "x".into();
        lost = true;
    }
    if id.len() > longest || (lost && id.len() > longest - HASH) {
        id.truncate(longest - HASH);
        id = id.trim_end_matches('-').to_string();
        lost = true;
    }
    if lost {
        id.push('-');
        id.push_str(&hash_letters(text));
    }
    id
}

/// Six letters from an FNV-1a hash of the text.
fn hash_letters(text: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in text.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
    }
    (0..6)
        .map(|_| {
            let letter = char::from(b'a' + (h % 26) as u8);
            h /= 26;
            letter
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_comes_from_its_key_alone() {
        // Underscores are only dashes. Anything else lost is told apart by a hash of the key.
        assert_eq!(
            name_of(Front::Main, "libre.cpu_total"),
            "sensors.libre.cpu-total"
        );
        let a = name_of(Front::Main, "plugins.Acme.FPS.fps-low-0.1");
        let b = name_of(Front::Main, "plugins.acme.fps.fps-low-0-1");
        assert_ne!(a, b);
        assert_eq!(a, name_of(Front::Main, "plugins.Acme.FPS.fps-low-0.1"));
        let long = name_of(Front::Main, &format!("libre.{}", "x".repeat(200)));
        assert!(long.rsplit('.').next().is_some_and(|id| id.len() <= ID));
        assert_ne!(
            long,
            name_of(Front::Main, &format!("libre.{}y", "x".repeat(200)))
        );
    }

    #[test]
    fn a_reading_keeps_the_kind_it_had_first() {
        let sensor = |number: Option<f64>, text: Option<&str>| Sensor {
            key: "libre.a".into(),
            name: "A".into(),
            number,
            text: text.map(str::to_string),
            unit: "%".into(),
        };
        let mut kinds = HashMap::new();
        let first = all(Front::Main, &[sensor(Some(5.0), None)], &mut kinds);
        assert_eq!(first.readings[0].value, serde_json::json!(5));
        let then = all(Front::Main, &[sensor(None, Some("oops"))], &mut kinds);
        assert_eq!(then.described[0].kind, Kind::Number);
        assert!(then.readings[0].value.is_null());
    }

    #[test]
    fn names_that_are_gone_arent_kept_for_ever() {
        let mut kinds = HashMap::new();
        for round in 0..5 {
            let sensor = |n| Sensor {
                key: format!("libre.r{round}x{n}"),
                name: "A".into(),
                number: Some(1.0),
                text: None,
                unit: "%".into(),
            };
            let all_now: Vec<_> = (0..50).map(sensor).collect();
            let every = all(Front::Main, &all_now, &mut kinds);
            forget(&mut kinds, &every.described, 100);
            assert!(kinds.len() <= 100);
            let mut now = every.described.iter();
            assert!(now.all(|one| kinds.contains_key(&one.name)));
        }
    }

    #[test]
    fn a_heart_rate_has_no_second_name_that_isnt_private() {
        let sensor = |entry: &str| Sensor {
            key: format!("plugins.f3nn3x.themely.heartrate.heart.{entry}"),
            name: entry.into(),
            number: Some(72.0),
            text: None,
            unit: "bpm".into(),
        };
        let sensors = ["bpm", "min", "average", "max", "battery"].map(sensor);
        let every = all(Front::Main, &sensors, &mut HashMap::new());
        assert_eq!(every.readings.len(), 1);
        assert_eq!(every.described[0].label, "battery");
    }
}
