//! `batteries`, from Rust Panel's Battery plugin. Its README, "Data API keys", says what each entry means.
use super::pc::unique;
use super::units::Said;
use super::wire::Sensor;
use crate::reading::{Reading, finite};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Only this one is read. Should the plugin get another id, this stays its alias, and every entry comes under both.
const PLUGIN: &str = "plugins.RustPanel.Battery.";
/// What a device's part of the key begins with. `battery.status` is the plugin's own.
const DEVICE: &str = "dev-";

/// A list with a row for each device, or empty when the plugin isn't there.
pub fn readings(sensors: &[Sensor], said: &Said) -> Reading {
    let mut is_there = false;
    let mut devices = BTreeMap::<&str, BTreeMap<&str, &Sensor>>::new();
    for sensor in sensors {
        let Some(rest) = sensor.key.strip_prefix(PLUGIN) else {
            continue;
        };
        is_there = true;
        if let Some((device, entry)) = rest.split_once('.')
            && device.starts_with(DEVICE)
        {
            devices.entry(device).or_default().insert(entry, sensor);
        }
    }
    if !is_there {
        return Reading::empty("batteries");
    }
    let names = unique(
        devices
            .iter()
            .map(|(id, entries)| text(entries, "name").unwrap_or(id).to_string()),
    );
    let rows: Vec<Value> = devices
        .values()
        .zip(names)
        .map(|(entries, name)| row(entries, &name, said))
        .collect();
    Reading::new("batteries", rows)
}

fn row(entries: &BTreeMap<&str, &Sensor>, name: &str, said: &Said) -> Value {
    let is = |entry: &str, word: &str| text(entries, entry) == Some(word);
    let is_off = is("connected", "no");
    let is_charging = is("charging", "yes");
    // A device that hasn't said how full it is has no percent. That is not known, and never 0.
    let level = entries.get("percent").filter(|_| !is_off).and_then(|s| {
        if s.dimension() == Some("%") {
            return s.base();
        }
        said.add(&s.unit);
        None
    });
    let note = match () {
        () if is_off => Some("Not connected"),
        () if is_charging => Some("Charging"),
        () if is("asleep", "yes") => Some("Asleep"),
        () => ["level", "detail", "via"]
            .into_iter()
            .find_map(|entry| text(entries, entry)),
    };
    let state = match () {
        () if is_off => Some("off"),
        () if is_charging => Some("ok"),
        () if is("low", "yes") => Some("danger"),
        () => None,
    };
    let kind = text(entries, "kind");
    json!({
        "name": name,
        "kind": kind,
        "icon": icon(kind),
        "note": note,
        "state": state,
        "level": level.map(finite),
    })
}

/// The icon that shows what a device is.
fn icon(kind: Option<&str>) -> &'static str {
    match kind {
        Some("mouse") => "mouse",
        Some("keyboard") => "keyboard",
        Some("headset") => "headset",
        Some("phone") => "phone",
        Some("controller") => "game",
        Some("microphone") => "mic",
        _ => "battery",
    }
}

/// What an entry says, or nothing when it is empty.
fn text<'a>(entries: &BTreeMap<&str, &'a Sensor>, entry: &str) -> Option<&'a str> {
    let said = entries.get(entry)?.text.as_deref()?.trim();
    (!said.is_empty()).then_some(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sensor(key: &str, text: &str) -> Sensor {
        let number = text.parse().ok();
        Sensor {
            key: key.into(),
            name: key.into(),
            number,
            text: number.is_none().then(|| text.to_string()),
            unit: if number.is_some() { "%" } else { "" }.into(),
        }
    }

    fn read(entries: &[(&str, &str)]) -> Value {
        let sensors: Vec<_> = entries
            .iter()
            .map(|(key, text)| sensor(key, text))
            .collect();
        readings(&sensors, &Said::default()).value
    }

    #[test]
    fn a_device_is_listed_once_and_what_it_has_not_said_is_not_known() {
        assert_eq!(read(&[("libre.cpu", "1")]), Value::Null);
        let status = ("plugins.RustPanel.Battery.battery.status", "Running");
        assert_eq!(read(&[status]), json!([]));

        let list = read(&[
            status,
            ("plugins.RustPanel.Battery.dev-00000001.name", "Mouse"),
            ("plugins.RustPanel.Battery.dev-00000001.kind", "mouse"),
            ("plugins.RustPanel.Battery.dev-00000001.percent", "12"),
            ("plugins.RustPanel.Battery.dev-00000001.level", ""),
            ("plugins.RustPanel.Battery.dev-00000001.via", "Bluetooth"),
            ("plugins.RustPanel.Battery.dev-00000001.low", "yes"),
            // The same device under another id of the plugin.
            ("plugins.themely.battery.dev-00000001.name", "Mouse"),
            // The same name, and no percent yet.
            ("plugins.RustPanel.Battery.dev-00000002.name", "Mouse"),
            ("plugins.RustPanel.Battery.dev-00000002.charging", "yes"),
            // Switched off: what it said last doesn't count.
            ("plugins.RustPanel.Battery.dev-00000003.name", "Headset"),
            ("plugins.RustPanel.Battery.dev-00000003.percent", "80"),
            ("plugins.RustPanel.Battery.dev-00000003.connected", "no"),
        ]);
        assert_eq!(
            list,
            json!([
                { "name": "Mouse", "kind": "mouse", "icon": "mouse", "note": "Bluetooth", "state": "danger", "level": 12 },
                { "name": "Mouse (2)", "kind": null, "icon": "battery", "note": "Charging", "state": "ok", "level": null },
                { "name": "Headset", "kind": null, "icon": "battery", "note": "Not connected", "state": "off", "level": null },
            ])
        );
    }
}
