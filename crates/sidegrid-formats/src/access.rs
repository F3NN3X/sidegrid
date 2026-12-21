//! What a package may do, worked out from its files. Nothing is declared, so nothing can be hidden or forgotten.
use crate::names::{Slot, slots};
use crate::package::{embedded_catalog, embedded_sources, entries};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// One thing a package may do. The id is the same every time the same thing is found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Access {
    pub id: String,
    /// A short name for it.
    pub title: String,
    /// What it means, as a sentence.
    pub detail: String,
}

/// Everything the package in this folder may do, sorted by id.
pub fn access(root: &Path) -> Vec<Access> {
    let mut found = BTreeMap::new();
    let mut add = |id: String, title: String, detail: String| {
        found
            .entry(id.clone())
            .or_insert(Access { id, title, detail });
    };
    let manifest = read(&root.join("sidegrid.json"));
    for id in manifest
        .pointer("/needs/packages")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(id, _)| id)
    {
        add(
            format!("package:{id}"),
            id.clone(),
            format!("Uses the package {id}."),
        );
    }
    if let Some(plugin) = read_if(&root.join("plugin/plugin.json")) {
        plugin_access(&plugin, &mut add);
    }
    let mut uses: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for item in items(root, "widgets") {
        let Some(widget) = read_if(&item.join("widget.json")) else {
            continue;
        };
        if widget.get("script").is_some() {
            add(
                "script".into(),
                "Its own script".into(),
                "Draws with its own script, shut in.".into(),
            );
        }
        let source = widget.get("source").and_then(Value::as_str);
        let mut strings = Vec::new();
        collect(&widget, &mut strings, &mut |key, value| {
            web(key, value, &mut add)
        });
        for text in &strings {
            private(text, source, &mut add);
            if let Some(command) = text.strip_prefix("do:") {
                use_of(command, &mut uses);
            }
        }
    }
    for item in items(root, "themes") {
        let own = read_if(&item.join("theme.json")).and_then(|t| {
            t.pointer("/effects/own")
                .and_then(Value::as_array)
                .map(|a| !a.is_empty())
        });
        if own == Some(true) {
            add(
                "script".into(),
                "Its own script".into(),
                "Draws with its own script, shut in.".into(),
            );
        }
    }
    for (source, commands) in uses {
        let title = source_title(&source);
        let titles: Vec<&str> = commands.iter().map(String::as_str).collect();
        add(
            format!("use:{source}"),
            title.clone(),
            format!("Can use {title}: {}.", titles.join(", ")),
        );
    }
    found.into_values().collect()
}

/// The entries of `now` whose id is new: what the user has to be asked about again after an update.
pub fn asks_again(before: &[Access], now: &[Access]) -> Vec<Access> {
    let known: BTreeSet<&str> = before.iter().map(|a| a.id.as_str()).collect();
    now.iter()
        .filter(|a| !known.contains(a.id.as_str()))
        .cloned()
        .collect()
}

fn plugin_access(plugin: &Value, add: &mut impl FnMut(String, String, String)) {
    add(
        "code".into(),
        "Its own code".into(),
        "Runs its own code, shut in. It reaches nothing but what is listed here.".into(),
    );
    for connection in plugin
        .get("connections")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let id = connection
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let title = connection
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or(id);
        match connection.get("address").and_then(Value::as_str) {
            Some("yours") => add(
                format!("server:{id}"),
                title.to_string(),
                format!("Connects to the {title} you add, and signs in with what you give it."),
            ),
            Some(address) => host(address, add),
            None => {}
        }
    }
    for address in plugin
        .get("hosts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        host(address, add);
    }
    for (name, command) in plugin
        .get("commands")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let title = command.get("title").and_then(Value::as_str).unwrap_or(name);
        add(
            format!("command:{name}"),
            title.to_string(),
            format!("Can do this when you touch it: {title}."),
        );
    }
}

fn host(address: &str, add: &mut impl FnMut(String, String, String)) {
    let host = address.trim_start_matches("https://");
    add(
        format!("host:{host}"),
        host.to_string(),
        format!("Connects to {host}."),
    );
}

/// The `web` element: pages from one host, or whatever the user chooses.
fn web(key: &str, value: &str, add: &mut impl FnMut(String, String, String)) {
    if key != "web" {
        return;
    }
    let host = value
        .strip_prefix("https://")
        .map(|rest| rest.split(['/', '?', '#']).next().unwrap_or_default())
        .filter(|h| !h.is_empty() && !h.contains(['{', '}']));
    match host {
        Some(host) => add(
            format!("web:{host}"),
            host.to_string(),
            format!("Shows web pages from {host}."),
        ),
        None => add(
            "web".into(),
            "Web pages".into(),
            "Shows web pages you choose.".into(),
        ),
    }
}

/// A value that asks before a widget from a package may show it.
fn private(text: &str, source: Option<&str>, add: &mut impl FnMut(String, String, String)) {
    if text.starts_with("do:") {
        return;
    }
    let mut names: Vec<String> = vec![text.to_string()];
    if text.contains('{')
        && let Ok(found) = slots(text)
    {
        for slot in found {
            match slot {
                Slot::Value { name, .. } => names.push(name),
                Slot::Of(a, b) => names.extend([a, b]),
            }
        }
    }
    let catalog = embedded_catalog();
    for name in names {
        let name = name.split('@').next().unwrap_or_default();
        let found = match (name.strip_prefix("this."), source) {
            (Some(rest), Some(source)) => catalog
                .value_of(&format!("{source}.{rest}"), Some(source))
                .or_else(|| catalog.value_of(rest, Some(source))),
            (Some(_), None) => None,
            (None, _) => catalog.value_of(name, None),
        };
        if let Some((owner, def)) = found
            && def.get("private") == Some(&Value::Bool(true))
        {
            let title = source_title(owner);
            add(
                format!("private:{owner}"),
                title.clone(),
                format!("Shows your {}.", title.to_lowercase()),
            );
        }
    }
}

/// A command of Sidegrid's own: its source, and its title.
fn use_of(command: &str, uses: &mut BTreeMap<String, BTreeSet<String>>) {
    if let Some((source, def)) = embedded_catalog().command_of(command) {
        let title = def.get("title").and_then(Value::as_str).unwrap_or(command);
        uses.entry(source.to_string())
            .or_default()
            .insert(title.to_string());
    }
}

fn source_title(source: &str) -> String {
    embedded_sources()
        .iter()
        .find(|(id, _)| id == source)
        .and_then(|(_, doc)| doc.get("title").and_then(Value::as_str))
        .unwrap_or(source)
        .to_string()
}

/// Every string of a document. A string under `do` is given with `do:` in front, and `on_string` is told each key.
fn collect(value: &Value, strings: &mut Vec<String>, on_string: &mut dyn FnMut(&str, &str)) {
    match value {
        Value::Array(items) => items.iter().for_each(|v| collect(v, strings, on_string)),
        Value::Object(map) => {
            for (key, item) in map {
                match item {
                    Value::String(text) => {
                        on_string(key, text);
                        strings.push(if key == "do" {
                            format!("do:{text}")
                        } else {
                            text.clone()
                        });
                    }
                    _ => collect(item, strings, on_string),
                }
            }
        }
        _ => {}
    }
}

fn items(root: &Path, folder: &str) -> Vec<std::path::PathBuf> {
    entries(&root.join(folder))
        .into_iter()
        .flatten()
        .filter(|e| e.folder && !e.link)
        .map(|e| e.path)
        .collect()
}

fn read_if(path: &Path) -> Option<Value> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

fn read(path: &Path) -> Value {
    read_if(path).unwrap_or(Value::Null)
}
