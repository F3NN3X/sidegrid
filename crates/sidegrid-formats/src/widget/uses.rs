//! What a card reads and does with the settings it has: the same walk as the checker's, with every setting filled in.
use super::Check;
use super::card::{bare, objects, pictured};
use super::settings::fits;
use crate::finding::Sink;
use crate::names::Scope;
use crate::outside;
use crate::screen::Scene;
use crate::used::Used;
use serde_json::{Map, Value};

/// Notes in `used` what this card reads and sends. What is wrong with it is said when it is checked, not here: a name that is no value
/// is left out. `plugin` is what the plugin of the widget's package is called in `scope`, when that has it: a widget without a `source`
/// reads it as `this.`.
pub(crate) fn uses(
    widget: &Value,
    card: &Value,
    plugin: Option<&str>,
    scope: &Scope<'_>,
    scene: &Scene<'_>,
    used: &mut Used,
) {
    let doc = filled_in(widget, card);
    let mut sink = Sink::new("");
    let source = doc.get("source").and_then(Value::as_str).or(plugin);
    let scope = scope.with_source(source);
    let of_card = scope.of_card();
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
    check.decides(&doc);
    check.counts(&doc);
    check.settings(&doc);
    let reads = doc.get("reads").and_then(Value::as_array);
    for name in reads.into_iter().flatten().filter_map(Value::as_str) {
        check.name(name, "");
    }
    if let Some(backdrop) = doc.get("backdrop") {
        check.backdrop(backdrop, "");
    }
    if let Some(sky) = doc.get("sky") {
        check.sky(sky, "");
    }
    let layouts = doc.get("layouts").and_then(Value::as_object);
    let layouts = layouts.into_iter().flat_map(Map::values);
    for view in doc.get("view").into_iter().chain(layouts) {
        check.arrangement(view, "");
    }
    check.details(&doc);
    check.scope = &of_card;
    for action in ["tap", "hold"].iter().filter_map(|key| card.get(*key)) {
        check.action(action, "");
    }
    check.swipe(card, "");
    check.scope = &scope;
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
        if outside::picture(&picture).is_ok() {
            check.reach.pictures.insert(picture);
        }
    }
    remembered(&mut check, &doc);
}

/// Notes everything that a card gives a widget of another package, whatever that takes it for: with its next version the widget can take
/// it for something else. `is_known`: the widget is there, so its pages were told from its settings.
pub(crate) fn given(
    card: &Value,
    is_known: bool,
    scope: &Scope<'_>,
    scene: &Scene<'_>,
    used: &mut Used,
) {
    let mut sink = Sink::new("");
    let mut check = bare(scope, &mut sink, used, scene);
    check.is_beside = false;
    for value in ["settings", "tap", "hold", "swipe"]
        .iter()
        .filter_map(|key| card.get(*key))
    {
        anything(&mut check, value, is_known);
    }
    let values = card.get("values").and_then(Value::as_object);
    for name in values.into_iter().flat_map(Map::keys) {
        check.name(name, "");
    }
}

fn anything(check: &mut Check<'_>, value: &Value, is_known: bool) {
    match value {
        Value::String(text) => {
            if text.contains('{') {
                check.template(text, "");
            } else {
                check.chosen_name(text, "");
            }
            let page = text.strip_prefix("https://").filter(|_| !is_known);
            if page.is_some() {
                check.web(text, "");
            }
        }
        Value::Array(all) => {
            // Actions that follow each other, of which one shows another screen.
            if all.iter().any(|one| one.get("screen").is_some()) {
                check.action(value, "");
            }
            all.iter().for_each(|v| anything(check, v, is_known));
        }
        Value::Object(map) => {
            if ["do", "keys", "screen"]
                .iter()
                .any(|key| map.contains_key(*key))
            {
                check.action(value, "");
            }
            map.values().for_each(|v| anything(check, v, is_known));
        }
        _ => {}
    }
}

/// The widget with what the card chose in the place of each setting's default, and none of its presets. What the setting can't have was
/// chosen for another version of the widget, and its default stands.
fn filled_in(widget: &Value, card: &Value) -> Value {
    let mut doc = widget.clone();
    if let Some(doc) = doc.as_object_mut() {
        doc.remove("presets");
    }
    let settings = doc.get_mut("settings").and_then(Value::as_array_mut);
    for setting in settings.into_iter().flatten() {
        let id = setting.get("id").and_then(Value::as_str);
        let chosen = id.and_then(|id| card.get("settings")?.get(id)).cloned();
        let chosen = chosen.filter(|chosen| fits(setting, chosen, true).is_ok());
        if let (Some(chosen), Some(setting)) = (chosen, setting.as_object_mut()) {
            setting.insert("default".into(), chosen);
        }
        complete(setting);
    }
    doc
}

/// Gives the rows of a list what the Studio left out of them, as `whole` in names.ts does: a text that is empty isn't saved, and neither is
/// what is as it was declared. A number that follows a value stays open.
fn complete(setting: &mut Value) {
    if setting["type"] != "list" {
        return;
    }
    let Some(fields) = setting["fields"].as_array().cloned() else {
        return;
    };
    let rows = setting.get_mut("default").and_then(Value::as_array_mut);
    for row in rows.into_iter().flatten().filter_map(Value::as_object_mut) {
        for field in &fields {
            let left = match field["type"].as_str() {
                Some("text") => Some("".into()),
                Some("number") if field.get("of").is_some() => None,
                _ => field.get("default").cloned(),
            };
            if let (Some(id), Some(left)) = (field["id"].as_str(), left) {
                row.entry(id).or_insert(left);
            }
        }
    }
}

/// The same for a widget that is checked, for the list of what it does. It can keep what is no name too, and nothing is wrong with that.
pub(super) fn kept(check: &mut Check<'_>, doc: &Value) {
    let said = std::mem::replace(check.sink, Sink::new(""));
    remembered(check, doc);
    *check.sink = said;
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
            let set = object.get("remember").and_then(|set| set.get(id));
            names.extend(set.and_then(Value::as_str).map(str::to_string));
        });
        let decided = doc.pointer(&format!("/decides/{id}/first"));
        let words = decided.and_then(Value::as_array).into_iter().flatten();
        names.extend(words.filter_map(|one| Some(one.get("say")?.as_str()?.to_string())));
        for name in names.iter().filter(|name| !name.contains('{')) {
            check.chosen_name(name, "");
        }
    }
}
