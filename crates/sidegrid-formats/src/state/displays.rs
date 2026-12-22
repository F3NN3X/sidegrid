//! What displays.json says that the schema cannot: that each display shows a screen there is, and a page of it.
use super::{items, screens, text, unique};
use crate::explain::{join, suggest};
use crate::finding::{Level, Rule, Sink};
use serde_json::Value;
use std::path::Path;

pub(super) fn check(doc: &Value, root: &Path, sink: &mut Sink) {
    let mut ids = Vec::new();
    for (i, display) in items(doc.get("displays")).iter().enumerate() {
        let at = format!("displays[{i}]");
        ids.push((join(&at, "id"), text(display, "id").to_string()));
        one(display, &at, root, sink);
    }
    unique("display", &ids, sink);
    for (noun, pointer) in [
        ("monitor", "/monitor"),
        ("key", "/key"),
        ("panel port", "/panel/port"),
    ] {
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

fn one(display: &Value, at: &str, root: &Path, sink: &mut Sink) {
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
    if text(display, "kind") == "page" && display.get("monitor").is_some() {
        sink.error(
            Rule::Meaning,
            &join(at, "monitor"),
            "a display that is a web page is on no monitor",
            "remove \"monitor\", or make the display a \"window\"",
        );
    }
    let Some(name) = display.get("screen").and_then(Value::as_str) else {
        return;
    };
    let Some(screen) = screens::find(root, name, &join(at, "screen"), Level::Error, sink) else {
        return;
    };
    let Some(page) = display.get("page").and_then(Value::as_str) else {
        return;
    };
    let all = screens::pages(&screen);
    if !all.contains(&page) {
        sink.error(
            Rule::Names,
            &join(at, "page"),
            format!("{name} has no page called \"{page}\""),
            suggest(page, &all),
        );
    }
}
