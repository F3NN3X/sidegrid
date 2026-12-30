//! The bundle of every schema, embedded in the binary, and a validator for each kind of file.
use jsonschema::Validator;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::OnceLock;

const BUNDLE: &str = include_str!("generated/schema.json");

/// The titles that are checked on their own: the files a package holds, the files of a data folder's state, and what a setting's value can be.
const FILES: [&str; 17] = [
    "Package",
    "Widget",
    "Piece",
    "Theme",
    "Source",
    "Plugin",
    "Answer",
    "Screen",
    "ThemeChanges",
    "Picture",
    "IconName",
    "Alerts",
    "Scenes",
    "Displays",
    "Connections",
    "Settings",
    "Library",
];

/// The parsed bundle.
pub fn bundle() -> &'static Value {
    static PARSED: OnceLock<Value> = OnceLock::new();
    PARSED.get_or_init(|| serde_json::from_str(BUNDLE).expect("the generated schema.json is JSON"))
}

/// The definition at a JSON pointer of the bundle, such as `/$defs/Gauge/required`.
pub fn at(pointer: &str) -> Option<&'static Value> {
    bundle().pointer(pointer)
}

/// The definition with this title.
pub fn definition(title: &str) -> Option<&'static Value> {
    at(&format!("/$defs/{title}"))
}

/// The words of the definition with this title, which is a list of them.
pub(crate) fn words(title: &str) -> Vec<&'static str> {
    definition(title)
        .and_then(|d| d.get("enum"))
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

/// Checks a document against the definition with this title. It never reaches the network.
pub fn validator(title: &str) -> Option<&'static Validator> {
    static VALIDATORS: OnceLock<HashMap<&'static str, Validator>> = OnceLock::new();
    VALIDATORS
        .get_or_init(|| {
            let defs = bundle().get("$defs");
            FILES
                .iter()
                .map(|title| {
                    let schema = json!({ "$ref": format!("#/$defs/{title}"), "$defs": defs });
                    let built = jsonschema::options().build(&schema);
                    (*title, built.expect("the generated schema can be built"))
                })
                .collect()
        })
        .get(title)
}
