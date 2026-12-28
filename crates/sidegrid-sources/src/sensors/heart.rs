//! `heart`, from the Heart rate plugin for Rust Panel. Its README says what each entry means.
use super::wire::Sensor;
use crate::reading::{Reading, finite};
use serde_json::Value;

const PLUGIN: &str = "plugins.f3nn3x.themely.heartrate.heart.";

/// What each entry of the plugin is called here.
const NUMBERS: [(&str, &str); 4] = [
    ("bpm", "heart.rate"),
    ("min", "heart.lowest"),
    ("average", "heart.average"),
    ("max", "heart.highest"),
];

/// Whether it is one of the rates. They are private, so they aren't among the other readings, which anybody may read who may read values.
pub fn is_rate(key: &str) -> bool {
    let entry = key.strip_prefix(PLUGIN);
    NUMBERS.iter().any(|(rate, _)| entry == Some(*rate))
}

/// Every value, also those that aren't known now. No heart that is measured beats 0 times a minute.
pub fn readings(sensors: &[Sensor]) -> Vec<Reading> {
    let find = |entry: &str| {
        let is_it = |sensor: &&Sensor| sensor.key.strip_prefix(PLUGIN) == Some(entry);
        sensors.iter().find(is_it)
    };
    let number = |entry: &str| find(entry)?.number.filter(|rate| *rate > 0.0);
    let connected = match find("connected").and_then(|sensor| sensor.text.as_deref()) {
        Some("yes") => Value::Bool(true),
        Some("no") => Value::Bool(false),
        _ => Value::Null,
    };
    let numbers = NUMBERS
        .into_iter()
        .map(|(entry, name)| Reading::new(name, number(entry).map_or(Value::Null, finite)));
    numbers
        .chain([Reading::new("heart.connected", connected)])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(entries: &[(&str, Value)]) -> Vec<Value> {
        let sensor = |(entry, value): &(&str, Value)| Sensor {
            key: format!("{PLUGIN}{entry}"),
            name: entry.to_string(),
            number: value.as_f64(),
            text: value.as_str().map(str::to_string),
            unit: "bpm".into(),
        };
        let sensors: Vec<_> = entries.iter().map(sensor).collect();
        let all = readings(&sensors).into_iter();
        all.map(|reading| reading.value).collect()
    }

    #[test]
    fn a_heart_rate_that_is_not_read_is_not_known_and_never_0() {
        let all = [
            ("bpm", json!(72)),
            ("min", json!(58)),
            ("average", json!(70.5)),
            ("max", json!(121)),
            ("connected", json!("yes")),
        ];
        assert_eq!(
            read(&all),
            json!([72, 58, 70.5, 121, true]).as_array().unwrap()[..]
        );
        let lost = [("bpm", json!(0)), ("connected", json!("no"))];
        assert_eq!(
            read(&lost),
            json!([null, null, null, null, false]).as_array().unwrap()[..]
        );
        assert_eq!(read(&[]), vec![Value::Null; 5]);
    }
}
