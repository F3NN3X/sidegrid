//! The alerts that came with a screen, put with the user's own. One that shows notifications is always off at first, as is one
//! that needs something that isn't here, or of which nobody can tell which connection it is about.
use crate::connections::kinds;
use crate::store::{Doc, Kind, Refused, Store, names};
use crate::values::read_with_others;
use serde_json::Value;
use std::cell::Cell;
use std::collections::BTreeSet;

/// As many as the file can have.
const MOST: usize = 300;

/// What is connected on this PC: the sources and the kinds of plugins.
struct Here(BTreeSet<String>);

impl Here {
    fn read(store: &Store) -> Self {
        // What can't be read now isn't there, so an alert that needs it is off.
        let doc = Doc::new(Kind::Connections, None).and_then(|doc| store.read(&doc));
        let json = doc.map(|read| read.json).unwrap_or_default();
        let found: Value = serde_json::from_slice(&json).unwrap_or_default();
        let all = found["connections"].as_array().into_iter().flatten();
        Self(
            all.filter_map(|one| one["for"].as_str().map(str::to_string))
                .collect(),
        )
    }

    /// Whether nobody here says what this value is, until something is connected or switched on.
    fn lacks(&self, name: &str) -> bool {
        let name = name.trim_start_matches('!');
        if let Some(with) = read_with_others(name) {
            return !with.iter().any(|of| self.0.contains(*of));
        }
        let mut parts = name.split('.');
        match parts.next().unwrap_or_default() {
            // Nobody chose which one, or there is none.
            "pkg" => parts.nth(2) == Some("*"),
            of => kinds::own(of).is_some() && !self.0.contains(of),
        }
    }

    fn has_all(&self, alert: &Value) -> bool {
        !names(alert, &|name| self.lacks(name))
    }
}

fn titles<'a>(all: impl Iterator<Item = &'a Value>) -> String {
    let all: Vec<_> = all
        .filter_map(|alert| Some(format!("“{}”", alert["title"].as_str()?)))
        .collect();
    all.join(", ")
}

/// Puts them at the end, each with an id of its own. `unsure`: of these nobody can tell which connection they are about. Gives what the
/// user has to know of it.
pub fn add(
    store: &Store,
    mut new: Vec<Value>,
    unsure: &[String],
) -> Result<Option<String>, Refused> {
    let here = Here::read(store);
    for alert in &mut new {
        // Whatever may be read here already: that the user allowed it for alerts of their own says nothing of this one.
        if alert.get("notice").is_some() || !here.has_all(alert) {
            alert["off"] = true.into();
        }
    }
    let off = titles(new.iter().filter(|alert| alert["off"] == true));
    let open = titles(new.iter().filter(|alert| {
        let id = alert["id"].as_str();
        id.is_some_and(|id| unsure.iter().any(|one| one == id))
    }));
    let mut say = Vec::new();
    if !off.is_empty() {
        say.push(format!("Switched off at first, under Rules: {off}."));
    }
    if !open.is_empty() {
        say.push(format!(
            "Your pages show different connections, so look which one this is about: {open}."
        ));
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
        false => Ok((!say.is_empty()).then(|| say.join(" "))),
    }
}
