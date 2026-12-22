//! A theme with what the user changed in it written into it, so it looks the same to somebody who doesn't have those changes. A page lays
//! them over the theme when it draws it: see web/engine/theme/whole.ts.
use crate::contrast::laid;
use serde_json::{Map, Value, json};

/// States that say nothing is the matter: what is said of a part holds in them too.
const QUIET: [&str; 5] = ["normal", "big", "dial", "icon", "odd"];

/// So many files of fonts a theme can list (theme.schema.json).
pub const MOST_FONTS: usize = 12;

fn object<'a>(value: &'a Value, key: &str) -> Option<&'a Map<String, Value>> {
    value.get(key).and_then(Value::as_object)
}

/// The object at `key`, which is made when there is none.
fn within<'a>(value: &'a mut Value, key: &str) -> Option<&'a mut Map<String, Value>> {
    let own = value.as_object_mut()?;
    own.entry(key).or_insert_with(|| json!({})).as_object_mut()
}

/// `all`: the files of the font that all text has, as a theme lists them but without a name. `parts`: those of the fonts that only some
/// parts have, by the names they have in `changes`. All of them lie in the theme's `fonts/`.
pub fn baked(theme: &Value, changes: &Value, all: &[Value], parts: &[Value]) -> Value {
    let mut made = theme.clone();
    colors(&mut made, theme, changes);
    styles(&mut made, theme, changes);
    for (name, over) in object(changes, "elements").into_iter().flatten() {
        if let Some(all) = within(&mut made, "elements") {
            let own = all.entry(name.clone()).or_insert_with(|| json!({}));
            lay(own, over);
        }
    }
    hide(&mut made, changes);
    effects(&mut made, changes);
    let mut fonts = parts.to_vec();
    let own = theme.get("fonts").and_then(Value::as_array);
    let own = || own.into_iter().flatten();
    if all.is_empty() {
        fonts.splice(0..0, own().cloned());
    } else {
        // For what a theme calls them. Where it says nothing, a text has the one that is called body.
        let mut names: Vec<String> = vec!["body".into(), "mono".into()];
        for one in own() {
            let name = one["name"].as_str().unwrap_or_default().to_string();
            if !names.contains(&name) {
                names.push(name);
            }
        }
        for name in &names {
            fonts.extend(all.iter().map(|one| {
                let mut one = one.clone();
                one["name"] = name.as_str().into();
                one
            }));
        }
        fonts.truncate(MOST_FONTS);
    }
    if !fonts.is_empty() {
        made["fonts"] = fonts.into();
    }
    made
}

/// One over the other, field by field.
fn lay(under: &mut Value, over: &Value) {
    if let (Some(under), Some(over)) = (under.as_object_mut(), over.as_object()) {
        under.extend(over.clone());
    }
}

/// A palette only says what is another colour than the theme's own, so each is written anew over the new ones.
fn colors(made: &mut Value, theme: &Value, changes: &Value) {
    let Some(changed) = object(changes, "colors") else {
        return;
    };
    let Some(own) = object(theme, "colors") else {
        return;
    };
    let with =
        |under: &Map<String, Value>, id: &str| match changed.get(id).and_then(Value::as_object) {
            Some(over) => laid(under, over),
            None => under.clone(),
        };
    let palettes = theme.get("palettes").and_then(Value::as_array);
    let base = with(own, "");
    let one = |palette: &Value| {
        let mut all = own.clone();
        all.extend(object(palette, "colors").cloned().unwrap_or_default());
        let mut colors = with(&all, palette["id"].as_str().unwrap_or_default());
        colors.retain(|name, color| base.get(name) != Some(color));
        let mut palette = palette.clone();
        palette["colors"] = colors.into();
        palette
    };
    if let Some(palettes) = palettes {
        made["palettes"] = palettes.iter().map(one).collect();
    }
    made["colors"] = base.into();
}

/// A part with its states, in an order of their own: they can be written in any.
fn part_of(key: &str) -> (&str, Vec<&str>) {
    let mut names = key.split(':');
    let part = names.next().unwrap_or_default();
    let mut states: Vec<&str> = names.collect();
    states.sort_unstable();
    (part, states)
}

/// What a box is, with the one it starts from.
fn whole(style: &Value, boxes: &Value) -> Option<Value> {
    let own = style.get("box")?;
    let from = own.get("use").and_then(Value::as_str);
    let Some(mut all) = from.and_then(|name| boxes.get(name)).cloned() else {
        return Some(own.clone());
    };
    lay(&mut all, own);
    if let Some(all) = all.as_object_mut() {
        all.remove("use");
    }
    Some(all)
}

fn styles(made: &mut Value, theme: &Value, changes: &Value) {
    let Some(changed) = object(changes, "styles") else {
        return;
    };
    let own = theme.get("boxes").cloned().unwrap_or_else(|| json!({}));
    let mut boxes = own.clone();
    for (name, over) in object(changes, "boxes").into_iter().flatten() {
        if let Some(all) = boxes.as_object_mut() {
            lay(all.entry(name.clone()).or_insert_with(|| json!({})), over);
        }
    }
    let Some(all) = within(made, "styles") else {
        return;
    };
    let over = |key: &String| {
        let mut style = changed[key].clone();
        if let Some(whole) = whole(&style, &boxes) {
            style["box"] = whole;
        }
        style
    };
    // What is said of a part itself holds in its quiet states, whatever the theme had there.
    for key in changed.keys().filter(|key| !key.contains(':')) {
        let over = over(key);
        for (other, style) in all.iter_mut() {
            let (part, states) = part_of(other);
            let is_quiet = !states.is_empty() && states.iter().all(|state| QUIET.contains(state));
            if part != key || !is_quiet {
                continue;
            }
            for of in ["box", "text"] {
                let Some(fields) = object(&over, of) else {
                    continue;
                };
                if of == "box"
                    && let Some(whole) = whole(style, &own)
                {
                    style["box"] = whole;
                }
                if let Some(under) = style.get_mut(of).and_then(Value::as_object_mut) {
                    under.retain(|field, _| !fields.contains_key(field));
                }
            }
        }
    }
    for key in changed.keys() {
        let there = all.keys().find(|other| part_of(other) == part_of(key));
        let name = there.unwrap_or(key).clone();
        let style = all.entry(name).or_insert_with(|| json!({}));
        for (of, value) in over(key).as_object().into_iter().flatten() {
            if of == "vary" || style.get(of).is_none() {
                style[of] = value.clone();
            } else {
                lay(&mut style[of], value);
            }
        }
    }
}

/// Takes the ornaments away that the user hid.
fn hide(made: &mut Value, changes: &Value) {
    let hidden = changes.get("hide").and_then(Value::as_array);
    let hidden: Vec<&str> = hidden
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if hidden.is_empty() {
        return;
    }
    let boxes = made.get("boxes").cloned().unwrap_or_default();
    for (key, style) in within(made, "styles").into_iter().flatten() {
        let (part, _) = part_of(key);
        let Some(whole) = whole(style, &boxes) else {
            continue;
        };
        let Some(decor) = whole.get("decor").and_then(Value::as_array) else {
            continue;
        };
        let is_shown = |one: &&Value| {
            let name = one["name"].as_str().map(|name| format!("{part}/{name}"));
            name.is_none_or(|name| !hidden.contains(&name.as_str()))
        };
        let kept: Vec<Value> = decor.iter().filter(is_shown).cloned().collect();
        if kept.len() < decor.len() {
            style["box"]["decor"] = kept.into();
        }
    }
}

fn effects(made: &mut Value, changes: &Value) {
    let Some(off) = changes.pointer("/effects/off") else {
        return;
    };
    let Some(all) = made.as_object_mut() else {
        return;
    };
    if off == "all" {
        all.remove("effects");
        return;
    }
    let off: Vec<&str> = off
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let Some(effects) = all.get_mut("effects").and_then(Value::as_object_mut) else {
        return;
    };
    effects.retain(|name, _| name == "own" || !off.contains(&name.as_str()));
    if let Some(own) = effects.get_mut("own").and_then(Value::as_array_mut) {
        own.retain(|one| !one["name"].as_str().is_some_and(|name| off.contains(&name)));
        if own.is_empty() {
            effects.remove("own");
        }
    }
    if effects.is_empty() {
        all.remove("effects");
    }
}

#[test]
fn the_changes_are_in_the_theme() {
    let theme = json!({
        "colors": { "screen": "#101010", "card": "#202020", "text": "#f0f0f0", "accent": "#4080ff", "lit": "#4080ff" },
        "palettes": [{ "id": "warm", "title": "Warm", "colors": { "accent": "#ff8040" } }],
        "boxes": { "plate": { "corner": 4, "decor": [{ "name": "bolt" }, { "name": "line" }] } },
        "styles": { "card": { "box": { "use": "plate" } }, "card:big": { "box": { "corner": 9 } } },
        "effects": { "grain": {}, "own": [{ "name": "Rain", "file": "rain.js" }] }
    });
    let changes = json!({
        "colors": { "": { "accent": "#00aa00" } }, "styles": { "card": { "box": { "corner": 20 } } },
        "hide": ["card/bolt"], "effects": { "off": ["Rain"] }
    });
    let made = baked(&theme, &changes, &[json!({ "file": "own.woff2" })], &[]);
    assert_eq!(made["colors"]["accent"], "#00aa00");
    assert_eq!(made["colors"]["lit"], "#00aa00", "it goes along");
    // The other palette is as it was.
    assert_eq!(
        made["palettes"][0]["colors"],
        json!({ "accent": "#ff8040", "lit": "#4080ff" })
    );
    assert_eq!(
        made["styles"]["card"]["box"],
        json!({ "use": "plate", "corner": 20, "decor": [{ "name": "line" }] })
    );
    assert_eq!(made["styles"]["card:big"]["box"], json!({}));
    assert_eq!(made["effects"], json!({ "grain": {} }));
    assert_eq!(
        made["fonts"][0],
        json!({ "name": "body", "file": "own.woff2" })
    );
}
