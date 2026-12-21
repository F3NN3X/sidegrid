//! What a card reads and does with the settings it has: the same walk as the checker's, with every setting filled in.
use super::Check;
use super::card::{objects, pictured};
use crate::finding::Sink;
use crate::names::Scope;
use crate::screen::Scene;
use crate::used::Used;
use serde_json::{Map, Value};

/// Notes in `used` what this card reads and sends. What is wrong with it is said when it is checked, not here: a name that is no value
/// is left out.
pub(crate) fn uses(
    widget: &Value,
    card: &Value,
    scope: &Scope<'_>,
    scene: &Scene<'_>,
    used: &mut Used,
) {
    let doc = filled_in(widget, card);
    let mut sink = Sink::new("");
    let source = doc.get("source").and_then(Value::as_str);
    let scope = scope.with_source(source);
    let mut check = Check::start(&scope, &mut sink, used, &doc, false, false);
    check.scene = Some(scene);
    let settings = doc.get("settings").and_then(Value::as_array);
    let one = |s: &Value| {
        Some((
            s.get("id")?.as_str()?.to_string(),
            s.get("default")?.clone(),
        ))
    };
    check.chosen = Some(settings.into_iter().flatten().filter_map(one).collect());
    check.declare(&doc);
    check.condition_slot(&doc, "needs");
    for text in ["idle", "hint"].map(|key| doc.get(key).and_then(Value::as_str)) {
        check.template(text.unwrap_or_default(), "");
    }
    check.settings(&doc);
    let reads = doc.get("reads").and_then(Value::as_array);
    for name in reads.into_iter().flatten().filter_map(Value::as_str) {
        check.name(name, "");
    }
    if let Some(backdrop) = doc.get("backdrop") {
        check.backdrop(backdrop, "");
    }
    let layouts = doc.get("layouts").and_then(Value::as_object);
    let layouts = layouts.into_iter().flat_map(Map::values);
    for view in doc.get("view").into_iter().chain(layouts) {
        check.arrangement(view, "");
    }
    check.details(&doc);
    for action in ["tap", "hold"].iter().filter_map(|key| card.get(*key)) {
        check.action(action, "");
    }
    let settings = doc.get("settings").and_then(Value::as_array);
    let mut pictures = Vec::new();
    for setting in settings.into_iter().flatten() {
        let chosen = setting.get("default").unwrap_or(&Value::Null);
        pictured(setting, chosen, "", &mut pictures);
    }
    for (_, picture) in pictures {
        // One that follows a value has its name in braces.
        if let Some((name, _)) = picture.split_once('{').and_then(|p| p.1.split_once('}')) {
            check.name(name, "");
        }
    }
    remembered(&mut check, &doc);
}

/// The widget with what the card chose in the place of each setting's default, and none of its presets.
fn filled_in(widget: &Value, card: &Value) -> Value {
    let mut doc = widget.clone();
    if let Some(doc) = doc.as_object_mut() {
        doc.remove("presets");
    }
    let settings = doc.get_mut("settings").and_then(Value::as_array_mut);
    for setting in settings.into_iter().flatten() {
        let id = setting.get("id").and_then(Value::as_str);
        let chosen = id.and_then(|id| card.get("settings")?.get(id)).cloned();
        if let (Some(chosen), Some(setting)) = (chosen, setting.as_object_mut()) {
            setting.insert("default".into(), chosen);
        }
    }
    doc
}

/// A value the widget keeps in its memory by name, as in `{my.shown}`: every name that is written into it anywhere.
fn remembered(check: &mut Check<'_>, doc: &Value) {
    for whole in std::mem::take(&mut check.whole) {
        let Some(id) = whole.strip_prefix("my.") else {
            continue;
        };
        let start = doc.get("my").and_then(|my| my.get(id));
        let mut names: Vec<String> = Vec::new();
        names.extend(start.and_then(Value::as_str).map(str::to_string));
        objects(doc, &mut |object| {
            let set = object.get("set").and_then(|set| set.get(id));
            names.extend(set.and_then(Value::as_str).map(str::to_string));
        });
        for name in names.iter().filter(|name| !name.contains('{')) {
            check.name(name, "");
        }
    }
}
