//! The ids on a screen. Most are made by the studio and say nothing, and one that somebody wrote can be a name of theirs.
use super::own::{Own, Parts};
use serde_json::Value;
use std::collections::BTreeMap;

/// Gives everything on a screen that has such an id another one, also where a page, or a card that lights up, is named by it.
pub fn neutral_ids(screen: &mut Value, own: &Own, parts: &Parts) {
    let mut pages = BTreeMap::new();
    let mut taken: Vec<String> = Vec::new();
    all(screen, "", &mut |_, id| taken.push(id.clone()));
    let mut new = |old: &str, front: &str| -> Option<String> {
        own.is_in_code(old, parts).then(|| {
            let mut names = (1..).map(|n| format!("{front}-{n}"));
            let name = names.find(|name| !taken.contains(name)).unwrap_or_default();
            taken.push(name.clone());
            name
        })
    };
    let of_pages = screen.get_mut("pages").and_then(Value::as_array_mut);
    for page in of_pages.into_iter().flatten() {
        let old = page["id"].as_str().unwrap_or_default().to_string();
        if let Some(name) = new(&old, "page") {
            page["id"] = name.as_str().into();
            pages.insert(old, name);
        }
    }
    let mut others = BTreeMap::new();
    all(screen, "", &mut |key, text| {
        let name = match key {
            "id" => new(text, "part"),
            _ => pages.get(text).cloned(),
        };
        if let Some(name) = name {
            others.insert(std::mem::replace(text, name.clone()), name);
        }
    });
    let alerts = screen.get_mut("alerts").and_then(Value::as_array_mut);
    let lit = alerts.into_iter().flatten();
    let lit = lit.filter_map(|alert| alert.get_mut("highlight")?.as_array_mut());
    for card in lit.flatten() {
        if let Some(name) = card.as_str().and_then(|id| others.get(id)) {
            *card = name.as_str().into();
        }
    }
}

/// Every id, and every place that can name a page.
fn all(value: &mut Value, key: &str, each: &mut dyn FnMut(&str, &mut String)) {
    match value {
        Value::String(text) if matches!(key, "id" | "page" | "pages" | "under") => each(key, text),
        Value::Array(list) => list.iter_mut().for_each(|one| all(one, key, each)),
        Value::Object(map) => map.iter_mut().for_each(|(key, one)| all(one, key, each)),
        _ => {}
    }
}
