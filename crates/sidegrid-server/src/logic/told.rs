//! What each display is told, as it is now: made by the logic, and read by its connections and by whoever asks for its screen.
use super::files::{Gestures, Screen};
use crate::displays::may::May;
use serde_json::{Map, Value, json};
use sidegrid_formats::installed::Use;
use sidegrid_logic::Text;
use sidegrid_logic::alerts::Shown;
use std::sync::Arc;
use std::time::Instant;

#[derive(Default)]
pub struct Told {
    /// The events of its connection, in the order they are said.
    pub events: Vec<(&'static str, Value)>,
    /// When the alert that is shown has had its time. It is told as how long that is, when it is told.
    pub ends: Option<Instant>,
    pub may: Arc<May>,
    pub screen: Option<Arc<Screen>>,
    pub gestures: Option<Arc<Gestures>>,
    pub version: String,
    /// Its own screen, when that isn't there: the name, its package, and whether that can be used.
    pub gone: Option<(String, String, Use)>,
    /// The display's settings, without what is only this PC's.
    pub display: Value,
    /// The values that are its own.
    pub own: Vec<(&'static str, Value)>,
    /// The alerts it shows: it can only say of these that somebody has seen them.
    pub alerts: Vec<String>,
    /// How it is doing, for the studio and the remotes.
    pub about: Value,
}

impl Told {
    /// The data of an event, as it goes out now.
    pub fn now(&self, name: &str, data: &Value) -> Value {
        let mut data = data.clone();
        if let (Some(ends), "alert") = (self.ends, name)
            && let Some(show) = data.get_mut("show")
        {
            let left = ends.saturating_duration_since(Instant::now());
            show["left"] = (left.as_millis() as u64).into();
        }
        data
    }
}

/// A text, as `WireText`.
pub fn text(text: &Text) -> Value {
    let one = |named: &sidegrid_logic::Named| {
        let mut told = Map::new();
        told.insert("name".into(), named.name.clone().into());
        told.insert("value".into(), named.value.clone().unwrap_or_default());
        if let Some(unit) = &named.unit {
            told.insert("unit".into(), unit.clone().into());
        }
        Value::Object(told)
    };
    let values: Vec<Value> = text.values.iter().map(one).collect();
    json!({ "template": text.template, "values": values })
}

/// An alert that is open, as `WireOpenAlert`. `since` is when it began on the PC's clock.
pub fn open(alert: &Shown, since: u64) -> Value {
    json!({
        "id": alert.id, "alert": alert.alert, "title": alert.title, "severity": alert.severity,
        "text": text(&alert.text), "since": since, "test": alert.test,
    })
}

/// The same as `WireAlert`, with how it is shown, and how many others wait behind it.
pub fn shown(alert: &Shown, since: u64, waiting: usize) -> Value {
    let mut told = open(alert, since);
    told["look"] = json!(alert.look);
    if let Some(icon) = &alert.icon {
        told["icon"] = icon.clone().into();
    }
    many(&mut told, alert, waiting);
    told
}

/// How many wait behind this alert, and how many of its kind it stands for. Only when there are any.
pub fn many(told: &mut Value, alert: &Shown, waiting: usize) {
    if waiting > 0 {
        told["waiting"] = waiting.into();
    }
    if alert.count > 1 {
        told["count"] = alert.count.into();
    }
}
