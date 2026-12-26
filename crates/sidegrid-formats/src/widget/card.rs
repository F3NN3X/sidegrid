//! A card on a screen held against the widget it names: its settings, its layout, what it can hide, and the values it changes.
use super::Check;
use super::elements::LISTS;
use crate::explain::{join, suggest};
use crate::finding::{Rule, Sink};
use crate::names::Scope;
use crate::screen::Scene;
use crate::used::Used;
use serde_json::{Map, Value};
use std::collections::HashSet;

/// `card` is a card, a pinned widget or a widget in the rail. `at` says where it is in the screen. Gives back the pictures and
/// icons its settings hold, by the type the widget declares for them: where each is, and what it says.
pub(crate) fn card(
    widget: &Value,
    card: &Value,
    scope: &Scope<'_>,
    scene: &Scene<'_>,
    at: &str,
    used: &mut Used,
    sink: &mut Sink,
) -> Vec<(String, String)> {
    let mut check = Check::start(scope, sink, used, widget, false, false);
    check.scene = Some(scene);
    check.declare(widget);
    check.connections(card, at);
    let mut pictures = Vec::new();
    let all: &[Value] = widget
        .get("settings")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice);
    for (id, value) in card
        .get("settings")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let here = format!("{at}.settings.{id}");
        check.chosen(all, id, value, &here);
        if let Some(setting) = all
            .iter()
            .find(|s| s.get("id").and_then(Value::as_str) == Some(id))
        {
            pictured(setting, value, &here, &mut pictures);
        }
    }
    check.zones_by_card(widget, card, at);
    if scene.around.closed() {
        check.web_by_card(widget, card, at);
    }
    let layouts = keys(widget.get("layouts"));
    check.among(card, "layout", &layouts, "layout", at);
    let mut optional = Vec::new();
    objects(widget, &mut |o| {
        if let (Some(id), Some(_)) = (
            o.get("id").and_then(Value::as_str),
            o.get("optional").and_then(Value::as_str),
        ) {
            optional.push(id.to_string());
        }
    });
    for (i, id) in card
        .get("hide")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .enumerate()
    {
        let wanted: Vec<&str> = optional.iter().map(String::as_str).collect();
        if !wanted.contains(&id) {
            check.missing(
                &format!("{}[{i}]", join(at, "hide")),
                "optional part",
                id,
                &wanted,
            );
        }
    }
    let rules: Vec<String> = widget
        .pointer("/details/opens")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|o| Some(o.get("id")?.as_str()?.to_string()))
        .collect();
    let wanted: Vec<&str> = rules.iter().map(String::as_str).collect();
    for id in keys(card.get("opens")) {
        if !wanted.contains(&id.as_str()) {
            check.missing(
                &join(&join(at, "opens"), &id),
                "rule that opens something",
                &id,
                &wanted,
            );
        }
    }
    check.changes(widget, card, at);
    if card.get("overflow").is_some() && !has_list(widget) {
        check.sink.warning(
            Rule::Meaning,
            &join(at, "overflow"),
            "the widget shows no list, so there is nothing to overflow",
            "remove \"overflow\"",
        );
    }
    let backdrop = card.get("backdrop");
    if backdrop.is_some_and(|own| own.get("picture").is_none()) && widget.get("backdrop").is_none()
    {
        check.sink.warning(
            Rule::Meaning,
            &join(at, "backdrop"),
            "the widget has no picture of its own, so there is nothing to cover",
            "add \"picture\", or remove \"backdrop\"",
        );
    }
    for key in ["tap", "hold"] {
        if let Some(action) = card.get(key) {
            check.action(action, &join(at, key));
        }
    }
    check.swipe(card, at);
    pictures
}

/// The pictures and icons in the value of a setting, found by the type the widget gave the setting.
pub(super) fn pictured(
    setting: &Value,
    value: &Value,
    at: &str,
    found: &mut Vec<(String, String)>,
) {
    match setting.get("type").and_then(Value::as_str) {
        Some("picture" | "icon") => {
            if let Some(text) = value.as_str() {
                found.push((at.to_string(), text.to_string()));
            }
        }
        Some("list") => {
            for (i, item) in value.as_array().into_iter().flatten().enumerate() {
                for field in setting
                    .get("fields")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let id = field.get("id").and_then(Value::as_str).unwrap_or_default();
                    if let Some(held) = item.get(id) {
                        pictured(field, held, &format!("{at}[{i}].{id}"), found);
                    }
                }
            }
        }
        _ => {}
    }
}

impl Check<'_> {
    /// `connection` and `connections`: one or the other, several only for a widget that can, and none in a package.
    fn connections(&mut self, card: &Value, at: &str) {
        let (one, many) = (card.get("connection"), card.get("connections"));
        if one.is_some() && many.is_some() {
            self.sink.error(
                Rule::Meaning,
                &join(at, "connections"),
                "a card has \"connection\" or \"connections\", not both",
                "remove one of them",
            );
        }
        if many.is_some() && !self.several {
            self.sink.error(
                Rule::Meaning,
                &join(at, "connections"),
                "this widget shows one connection, not several",
                "use \"connection\", or choose a widget with \"several\": true",
            );
        }
        let named = one.is_some() || many.is_some_and(|m| m != "all");
        if named && self.scene.is_some_and(|s| s.around.in_package) {
            let key = if one.is_some() {
                "connection"
            } else {
                "connections"
            };
            self.sink.error(
                Rule::Meaning,
                &join(at, key),
                "a ready-made screen names no connection: the app asks when it is added",
                format!("remove \"{key}\", or write \"connections\": \"all\""),
            );
        }
    }

    /// A word of the card that has to be one of the widget's.
    fn among(&mut self, card: &Value, key: &str, words: &[String], noun: &str, at: &str) {
        if let Some(word) = card.get(key).and_then(Value::as_str) {
            let wanted: Vec<&str> = words.iter().map(String::as_str).collect();
            if !wanted.contains(&word) {
                self.missing(&join(at, key), noun, word, &wanted);
            }
        }
    }

    fn missing(&mut self, at: &str, noun: &str, word: &str, wanted: &[&str]) {
        let fix = if wanted.is_empty() {
            "the widget has none".to_string()
        } else {
            suggest(word, wanted)
        };
        self.sink.error(
            Rule::Names,
            at,
            format!("the widget has no {noun} called \"{word}\""),
            fix,
        );
    }

    /// The values a card changes have to be ones the widget reads.
    fn changes(&mut self, widget: &Value, card: &Value, at: &str) {
        let mut read = HashSet::new();
        for doc in [Some(widget), card.get("settings")].into_iter().flatten() {
            tokens(doc, &mut read);
        }
        // These name a field of the rows without item. in front.
        objects(widget, &mut |o| {
            for (kind, keys) in [
                ("heat", &["of"][..]),
                ("share", &["of"]),
                ("chart", &["of", "bars"]),
            ] {
                for named in keys
                    .iter()
                    .filter(|_| o.contains_key(kind))
                    .filter_map(|key| o.get(*key))
                {
                    let mut fields = HashSet::new();
                    tokens(named, &mut fields);
                    read.extend(fields.iter().map(|field| format!("item.{field}")));
                }
            }
        });
        for (name, change) in card
            .get("values")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            if let (Some(min), Some(max)) = (
                change.get("min").and_then(Value::as_f64),
                change.get("max").and_then(Value::as_f64),
            ) && min >= max
            {
                self.sink.error(
                    Rule::Meaning,
                    &join(&join(at, "values"), name),
                    format!("\"min\" ({min}) is not below \"max\" ({max})"),
                    "make the lowest value lower than the highest",
                );
            }
            if !read.contains(name) {
                self.sink.warning(
                    Rule::Meaning,
                    &join(&join(at, "values"), name),
                    format!("the widget does not read \"{name}\""),
                    "name a value it shows",
                );
            }
        }
    }
}

fn keys(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|o| o.keys().cloned())
        .collect()
}

/// Every object in a document, the document's own first.
pub(super) fn objects(value: &Value, on_object: &mut dyn FnMut(&Map<String, Value>)) {
    match value {
        Value::Array(items) => items.iter().for_each(|v| objects(v, on_object)),
        Value::Object(map) => {
            on_object(map);
            map.values().for_each(|v| objects(v, on_object));
        }
        _ => {}
    }
}

fn has_list(widget: &Value) -> bool {
    let mut found = false;
    objects(widget, &mut |o| {
        found |= LISTS.iter().any(|k| o.contains_key(*k));
    });
    found
}

/// The words made of name characters in every text of a document: what it reads is among them.
fn tokens(value: &Value, into: &mut HashSet<String>) {
    match value {
        Value::String(text) => into.extend(
            text.split(|c: char| {
                !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '*'))
            })
            .filter(|t| !t.is_empty())
            .map(str::to_string),
        ),
        Value::Array(items) => items.iter().for_each(|v| tokens(v, into)),
        Value::Object(map) => map.values().for_each(|v| tokens(v, into)),
        _ => {}
    }
}

/// A walk with nothing declared, for what a screen says outside any card: a condition, an action, a name.
pub(super) fn bare<'a>(
    scope: &'a Scope<'a>,
    sink: &'a mut Sink,
    used: &'a mut Used,
    scene: &'a Scene<'a>,
) -> Check<'a> {
    let mut check = Check::start(scope, sink, used, &Value::Null, false, false);
    check.scene = Some(scene);
    check
}

pub(crate) fn condition(
    condition: &Value,
    scope: &Scope<'_>,
    scene: &Scene<'_>,
    at: &str,
    used: &mut Used,
    sink: &mut Sink,
) {
    bare(scope, sink, used, scene).condition(condition, at);
}

/// The same for a rule of the pages.
pub(crate) fn rule_condition(
    condition: &Value,
    scope: &Scope<'_>,
    scene: &Scene<'_>,
    at: &str,
    used: &mut Used,
    sink: &mut Sink,
) {
    let mut check = bare(scope, sink, used, scene);
    check.decides = true;
    check.condition(condition, at);
}

pub(crate) fn action(
    action: &Value,
    scope: &Scope<'_>,
    scene: &Scene<'_>,
    at: &str,
    used: &mut Used,
    sink: &mut Sink,
) {
    bare(scope, sink, used, scene).action(action, at);
}

/// What a swipe on a card does whose widget isn't here.
pub(crate) fn swipe(
    card: &Value,
    scope: &Scope<'_>,
    scene: &Scene<'_>,
    at: &str,
    used: &mut Used,
    sink: &mut Sink,
) {
    bare(scope, sink, used, scene).swipe(card, at);
}

/// The value a picture follows, as `{media.cover}` says it.
pub(crate) fn value_name(
    name: &str,
    scope: &Scope<'_>,
    scene: &Scene<'_>,
    at: &str,
    used: &mut Used,
    sink: &mut Sink,
) {
    bare(scope, sink, used, scene).name(name, at);
}

/// A value the island shows.
pub(crate) fn island_value(
    name: &str,
    scope: &Scope<'_>,
    scene: &Scene<'_>,
    at: &str,
    used: &mut Used,
    sink: &mut Sink,
) {
    let mut check = bare(scope, sink, used, scene);
    check.is_island = true;
    check.name(name, at);
}

/// A condition of an alert: the only place that may ask for a change.
pub(crate) fn alert_condition(
    condition: &Value,
    scope: &Scope<'_>,
    scene: &Scene<'_>,
    at: &str,
    used: &mut Used,
    sink: &mut Sink,
) {
    let mut check = bare(scope, sink, used, scene);
    check.alerts = Some(false);
    check.happens = true;
    check.decides = true;
    check.condition(condition, at);
}

/// The same for a rule of the island, which may ask what has just changed too.
pub(crate) fn moment_condition(
    condition: &Value,
    scope: &Scope<'_>,
    scene: &Scene<'_>,
    at: &str,
    used: &mut Used,
    sink: &mut Sink,
) {
    let mut check = bare(scope, sink, used, scene);
    check.happens = true;
    check.decides = true;
    check.condition(condition, at);
}

/// What a text of the island says in braces.
pub(crate) fn template(
    text: &str,
    scope: &Scope<'_>,
    scene: &Scene<'_>,
    at: &str,
    used: &mut Used,
    sink: &mut Sink,
) {
    let mut check = bare(scope, sink, used, scene);
    check.is_island = true;
    check.template(text, at);
}

/// The same for an alert's text, which may name what the alert holds, and what a notification holds when `notice` says it is for
/// one.
pub(crate) fn alert_template(
    text: &str,
    notice: bool,
    scope: &Scope<'_>,
    scene: &Scene<'_>,
    at: &str,
    used: &mut Used,
    sink: &mut Sink,
) {
    let mut check = bare(scope, sink, used, scene);
    check.alerts = Some(notice);
    check.template(text, at);
}

/// An element, as the open form of the island has one: it reads Sidegrid's values and has no settings of its own.
pub(crate) fn element(
    element: &Value,
    scope: &Scope<'_>,
    scene: &Scene<'_>,
    at: &str,
    used: &mut Used,
    sink: &mut Sink,
) {
    let mut check = bare(scope, sink, used, scene);
    check.is_island = true;
    check.element(element, at);
}
