//! The alerts that came with a screen, put with the user's own. One that needs something that isn't here is there, and off.
use crate::connections::kinds;
use crate::store::{Doc, Kind, Refused, Store, names};
use serde_json::Value;
use std::cell::Cell;
use std::collections::BTreeSet;

/// As many as the file can have.
const MOST: usize = 300;
/// What the chat is read with.
const CHATS: [&str; 2] = ["twitch", "youtube"];

/// What of this PC an alert can need.
struct Here {
    /// What is connected: the sources and the kinds of plugins.
    connected: BTreeSet<String>,
    /// Some program's notifications may be read.
    notices: bool,
}

impl Here {
    fn read(store: &Store) -> Self {
        // What can't be read now isn't there, so an alert that needs it is off.
        let read = |kind| -> Value {
            let doc = Doc::new(kind, None).and_then(|doc| store.read(&doc));
            let json = doc.map(|read| read.json).unwrap_or_default();
            serde_json::from_slice(&json).unwrap_or_default()
        };
        let connections = read(Kind::Connections);
        let connected = connections["connections"].as_array().into_iter().flatten();
        let settings = read(Kind::Settings);
        let (notices, apps) = (&settings["notices"], &settings["notices"]["apps"]);
        Self {
            connected: connected
                .filter_map(|one| one["for"].as_str().map(str::to_string))
                .collect(),
            notices: notices["every"] == true || apps.as_array().is_some_and(|a| !a.is_empty()),
        }
    }

    /// Whether nobody here says what this value is, until something is connected or switched on.
    fn lacks(&self, name: &str) -> bool {
        let name = name.trim_start_matches('!');
        let mut parts = name.split('.');
        match parts.next().unwrap_or_default() {
            // Nobody chose which one, or there is none.
            "pkg" => parts.nth(2) == Some("*"),
            "chat" => !CHATS.iter().any(|of| self.connected.contains(*of)),
            of => kinds::own(of).is_some() && !self.connected.contains(of),
        }
    }

    fn has_all(&self, alert: &Value) -> bool {
        let has_notices = alert.get("notice").is_none() || self.notices;
        has_notices && !names(alert, &|name| self.lacks(name))
    }
}

/// Puts them at the end, each with an id of its own.
pub fn add(store: &Store, mut new: Vec<Value>) -> Result<(), Refused> {
    let here = Here::read(store);
    for alert in &mut new {
        if !here.has_all(alert) {
            alert["off"] = true.into();
        }
    }
    let doc = Doc::new(Kind::Alerts, None)?;
    let is_full = Cell::new(false);
    let saved = store.amend(&doc, &|doc| {
        let Some(all) = doc["alerts"].as_array_mut() else {
            return;
        };
        is_full.set(all.len() + new.len() > MOST);
        if is_full.get() {
            return;
        }
        for alert in &new {
            let taken = |id: &str| all.iter().any(|own| own["id"] == id);
            let mut ids = (1..).map(|n| format!("alert-{n}"));
            let id = ids.find(|id| !taken(id)).unwrap_or_default();
            let mut alert = alert.clone();
            alert["id"] = id.into();
            all.push(alert);
        }
    });
    saved?;
    match is_full.get() {
        true => Err(Refused::Unusable(format!("There can be {MOST}."))),
        false => Ok(()),
    }
}
