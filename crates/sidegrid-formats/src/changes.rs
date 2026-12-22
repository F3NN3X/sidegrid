//! A user's changes to a theme, which are kept apart from it: what the theme has dropped since is said, and the change waits.
use crate::bundle;
use crate::contrast;
use crate::explain::join;
use crate::finding::{Level, Rule, Sink};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

/// The file's own `theme` has to say the package and theme the file lies under.
pub fn lies(doc: &Value, package: &str, theme: &str, sink: &mut Sink) {
    let says = doc.get("theme").and_then(Value::as_str);
    let belongs = format!("{package}/{theme}");
    if says.is_some_and(|s| s != belongs) {
        sink.error(
            Rule::Meaning,
            "theme",
            format!(
                "the file lies under {belongs}, and says it is for {}",
                says.unwrap_or_default()
            ),
            format!("write \"theme\": \"{belongs}\", or move the file"),
        );
    }
}

/// What the theme has now, as far as a change can use it.
struct Has {
    palettes: BTreeSet<String>,
    colors: BTreeSet<String>,
    boxes: BTreeSet<String>,
    effects: BTreeSet<String>,
    ornaments: BTreeSet<String>,
}

fn keys(value: Option<&Value>) -> BTreeSet<String> {
    value
        .and_then(Value::as_object)
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default()
}

/// The `name` of every ornament, at any depth.
fn ornaments(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                if key == "decor" {
                    found.extend(
                        child
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|d| d.get("name")?.as_str().map(str::to_string)),
                    );
                }
                ornaments(child, found);
            }
        }
        Value::Array(items) => items.iter().for_each(|i| ornaments(i, found)),
        _ => {}
    }
}

impl Has {
    fn of(theme: &Value) -> Self {
        let roles = bundle::definition("ColorRole")
            .and_then(|d| d.get("enum"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string);
        let mut colors: BTreeSet<String> = roles.chain(keys(theme.get("colors"))).collect();
        let mut palettes = BTreeSet::new();
        for palette in theme
            .get("palettes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            palettes.extend(
                palette
                    .get("id")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            );
            colors.extend(keys(palette.get("colors")));
        }
        let mut found = BTreeSet::new();
        ornaments(theme, &mut found);
        Self {
            palettes,
            colors,
            boxes: keys(theme.get("boxes")),
            // Those that come with Sidegrid go by the name they have in the format.
            effects: theme
                .pointer("/effects/own")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|e| e.get("name")?.as_str().map(str::to_string))
                .chain(
                    keys(theme.get("effects"))
                        .into_iter()
                        .filter(|name| name != "own"),
                )
                .collect(),
            ornaments: found,
        }
    }
}

/// Says, as notes, what in the changes the theme no longer has.
pub fn waits(changes: &Value, theme: &Value, sink: &mut Sink) {
    let has = Has::of(theme);
    let mut wait = |at: &str, what: String| {
        sink.add(
            Level::Note,
            Rule::Names,
            at,
            format!("waits: {what}"),
            "the change stays and applies again if the theme has it back; undo it to drop it",
        );
    };
    for (palette, colors) in changes
        .get("colors")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let at = join("colors", palette);
        if !palette.is_empty() && !has.palettes.contains(palette) {
            wait(
                &at,
                format!("the theme has no palette called \"{palette}\" now"),
            );
        }
        for name in colors.as_object().into_iter().flat_map(Map::keys) {
            if !has.colors.contains(name) {
                wait(
                    &join(&at, name),
                    format!("the theme has no colour called \"{name}\" now"),
                );
            }
        }
        let below = contrast::nameable(theme, Some(palette));
        for name in contrast::lost(&below, colors.as_object().unwrap_or(&Map::new())) {
            wait(
                &join(&at, &name),
                format!("\"{name}\" names a colour the theme doesn't have now"),
            );
        }
    }
    for name in changes
        .get("boxes")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(Map::keys)
    {
        if !has.boxes.contains(name) {
            wait(
                &join("boxes", name),
                format!("the theme has no box called \"{name}\" now"),
            );
        }
    }
    for name in changes
        .pointer("/effects/off")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if !has.effects.contains(name) {
            wait(
                "effects.off",
                format!("the theme has no effect called \"{name}\" now"),
            );
        }
    }
    for hidden in changes
        .get("hide")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        let name = hidden.rsplit('/').next().unwrap_or_default();
        if !has.ornaments.contains(name) {
            wait(
                "hide",
                format!("the theme has no ornament called \"{hidden}\" now"),
            );
        }
    }
    for (what, value) in [
        ("boxes", changes.get("boxes")),
        ("styles", changes.get("styles")),
    ] {
        for name in used(value, "use") {
            if !has.boxes.contains(&name) && !keys(changes.get("boxes")).contains(&name) {
                wait(
                    what,
                    format!("it starts from the box \"{name}\", which the theme no longer has"),
                );
            }
        }
    }
}

/// What a key names, anywhere inside.
fn used(value: Option<&Value>, key: &str) -> BTreeSet<String> {
    fn walk(value: &Value, key: &str, found: &mut BTreeSet<String>) {
        match value {
            Value::Object(map) => {
                for (k, child) in map {
                    match child.as_str() {
                        Some(name) if k == key => {
                            found.insert(name.to_string());
                        }
                        _ => walk(child, key, found),
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|i| walk(i, key, found)),
            _ => {}
        }
    }
    let mut found = BTreeSet::new();
    if let Some(value) = value {
        walk(value, key, &mut found);
    }
    found
}
