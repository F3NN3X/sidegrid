//! The words that everybody has: those on the widgets and pages that come with Sidegrid, and what its sources are called. A name that
//! somebody gave a value or a display and that is one of them says nothing of anybody.
use super::text::plain;
use crate::known::Known;
use crate::package::embedded_sources;
use serde_json::Value;
use std::sync::OnceLock;

/// Where a word stands that is shown, or that the user reads beside it in the studio.
const SHOWN: [&str; 13] = [
    "button", "caption", "empty", "head", "heading", "idle", "label", "name", "names", "note",
    "optional", "text", "title",
];

/// Whether somebody reads it there, as it is written: a zone's name has the name of a city, and that is where somebody lives.
fn is_zone(option: &Value) -> bool {
    option["value"]
        .as_str()
        .is_some_and(|value| value.contains('/'))
}

fn collect(value: &Value, key: &str, found: &mut Vec<String>) {
    match value {
        Value::String(text) if SHOWN.contains(&key) => found.push(plain(&without_values(text))),
        Value::Array(all) => all.iter().for_each(|one| collect(one, key, found)),
        Value::Object(map) if !is_zone(value) => {
            map.iter().for_each(|(key, one)| collect(one, key, found));
        }
        _ => {}
    }
}

/// Only what is written: where a value goes there is a mark that no word has.
fn without_values(text: &str) -> String {
    let mut deep = 0usize;
    let mut left = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '{' => deep += 1,
            '}' => deep = deep.saturating_sub(1),
            _ if deep == 0 => left.push(c),
            _ => {}
        }
    }
    left
}

pub fn is_common(words: &str) -> bool {
    static ALL: OnceLock<Vec<String>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let known = Known::builtin();
        let mut found = Vec::new();
        let docs = known.widgets.values().chain(known.screens.values());
        docs.for_each(|doc| collect(doc, "", &mut found));
        for (_, source) in embedded_sources() {
            for of in [source, &source["connection"], &source["places"]] {
                found.extend(of["title"].as_str().map(plain));
            }
        }
        found
    });
    let words = plain(words);
    all.iter().any(|own| own.contains(&words))
}
