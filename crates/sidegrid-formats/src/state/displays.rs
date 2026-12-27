//! What displays.json says that the schema cannot: that each display shows a screen there is, and a page of it.
use super::{Ctx, items, screens, text, unique};
use crate::explain::{join, suggest};
use crate::finding::{Level, Rule, Sink};
use crate::screen::Scene;
use crate::used::Used;
use crate::widget;
use serde_json::Value;

pub(super) fn check(doc: &Value, ctx: &Ctx<'_>, sink: &mut Sink) {
    let mut ids = Vec::new();
    for (i, display) in items(doc.get("displays")).iter().enumerate() {
        let at = format!("displays[{i}]");
        ids.push((join(&at, "id"), text(display, "id").to_string()));
        one(display, &at, ctx, sink);
    }
    unique("display", &ids, sink);
    monitors(items(doc.get("displays")), sink);
    for (noun, pointer) in [("key", "/key"), ("panel port", "/panel/port")] {
        let list: Vec<(String, String)> = items(doc.get("displays"))
            .iter()
            .enumerate()
            .filter_map(|(i, d)| {
                let name = d.pointer(pointer)?.as_str()?;
                let path = pointer.trim_start_matches('/').replace('/', ".");
                Some((format!("displays[{i}].{path}"), name.to_string()))
            })
            .collect();
        for (i, (at, word)) in list.iter().enumerate() {
            if let Some((first, _)) = list[..i]
                .iter()
                .find(|(_, other)| other.eq_ignore_ascii_case(word))
            {
                sink.error(
                    Rule::Names,
                    at,
                    format!("two displays have the same {noun}, \"{word}\": first at {first}"),
                    format!("a {noun} belongs to one display"),
                );
            }
        }
    }
}

/// Two displays are on the same monitor when its path says so. When one of them has no path, its name does.
fn monitors(displays: &[Value], sink: &mut Sink) {
    let is_same = |a: &Value, b: &Value| {
        let both = |key: &str| Some((a.get(key)?.as_str()?, b.get(key)?.as_str()?));
        let same = both("path").or_else(|| both("monitor"));
        same.is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
    };
    for (i, display) in displays.iter().enumerate() {
        if let Some(first) = displays[..i]
            .iter()
            .position(|other| is_same(other, display))
        {
            let word = text(display, "monitor");
            sink.error(
                Rule::Names,
                &format!("displays[{i}].monitor"),
                format!("two displays have the same monitor, \"{word}\": first at displays[{first}].monitor"),
                "a monitor belongs to one display",
            );
        }
    }
}

/// What several fingers do on it, each with where that stands.
fn gestures<'v>(display: &'v Value, at: &str) -> Vec<(String, &'v Value)> {
    let of = |value: Option<&'v Value>| value.and_then(Value::as_object).into_iter().flatten();
    let all = of(display.get("gestures")).flat_map(|(fingers, ways)| {
        of(Some(ways)).map(move |(way, action)| (format!("gestures.{fingers}.{way}"), action))
    });
    all.map(|(path, action)| (join(at, &path), action))
        .collect()
}

/// The pages that these actions open, each with where that stands.
fn opened<'v>(action: &'v Value, at: &str, found: &mut Vec<(String, &'v str)>) {
    if let Value::Array(steps) = action {
        for (i, step) in steps.iter().enumerate() {
            opened(step, &format!("{at}[{i}]"), found);
        }
    }
    let page = action.get("page").and_then(Value::as_str);
    let page = page.filter(|page| !page.contains('{'));
    found.extend(page.map(|page| (join(at, "page"), page)));
    for (i, key) in items(action.get("keys")).iter().enumerate() {
        if let Some(tap) = key.get("tap") {
            opened(tap, &format!("{}[{i}].tap", join(at, "keys")), found);
        }
    }
}

fn one(display: &Value, at: &str, ctx: &Ctx<'_>, sink: &mut Sink) {
    if text(display, "kind") == "window" && display.get("monitor").is_none() {
        sink.error(
            Rule::Complete,
            at,
            "a display that is a window needs \"monitor\": which one it is on",
            "add \"monitor\", or make the display a \"page\"",
        );
    }
    let number = |key: &str| display.get(key).and_then(Value::as_f64);
    if let (Some(dim), Some(full)) = (
        display.pointer("/idle/brightness").and_then(Value::as_f64),
        number("brightness"),
    ) && dim > full
    {
        sink.warning(
            Rule::Meaning,
            &join(at, "idle.brightness"),
            format!(
                "it dims to {dim} per cent, which is brighter than the {full} it has to start with"
            ),
            "make the dimmed brightness the lower of the two",
        );
    }
    for key in ["monitor", "path"] {
        if text(display, "kind") == "page" && display.get(key).is_some() {
            sink.error(
                Rule::Meaning,
                &join(at, key),
                "a display that is a web page is on no monitor",
                format!("remove \"{key}\", or make the display a \"window\""),
            );
        }
    }
    let gestures = gestures(display, at);
    let mut named = Vec::new();
    for (at, action) in &gestures {
        opened(action, at, &mut named);
    }
    // They are for whichever screen it shows then, so whether that has the page isn't wrong or right here.
    let pages = named.iter().map(|(_, page)| (*page).to_string()).collect();
    let scene = Scene::new(ctx.scene.around, pages);
    for (at, action) in &gestures {
        widget::action(action, ctx.scope, &scene, at, &mut Used::default(), sink);
    }
    let Some(name) = display.get("screen").and_then(Value::as_str) else {
        return;
    };
    let Some(screen) = screens::find(ctx.root, name, &join(at, "screen"), Level::Error, sink)
    else {
        return;
    };
    let all = screens::pages(&screen);
    for (at, page) in named.iter().filter(|(_, page)| !all.contains(page)) {
        sink.warning(
            Rule::Names,
            at,
            format!("{name} has no page called \"{page}\", so on that screen nothing happens"),
            suggest(page, &all),
        );
    }
    let Some(page) = display.get("page").and_then(Value::as_str) else {
        return;
    };
    if !all.contains(&page) {
        sink.error(
            Rule::Names,
            &join(at, "page"),
            format!("{name} has no page called \"{page}\""),
            suggest(page, &all),
        );
    }
}
