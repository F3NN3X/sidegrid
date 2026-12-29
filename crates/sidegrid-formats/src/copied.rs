//! What a copy says otherwise than what it was made from, so that all it names still is the same thing: a package calls its own plugin
//! `this.`, and names no connection.
use crate::foreign;
use crate::known::Known;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Connections by their kind, as each says it in `for`: package/kind. First those the user chose for this copy, then the only one of
/// each kind.
pub type Picks<'a> = (&'a BTreeMap<String, String>, &'a BTreeMap<String, String>);

/// The same for single pages of a screen, by their ids: these come before those that were chosen for all of it.
pub type OnPages = BTreeMap<String, BTreeMap<String, String>>;

/// Makes `doc`, which is `from`, the user's own with the id `to`. `kind` is the folder it is in, such as `screens`. `connections` says
/// which ones a screen of a package can show. Gives the ids of the alerts of which nobody can tell which connection they are about: those
/// are off.
pub fn copied(
    root: &Path,
    kind: &str,
    (from, to): (&str, &str),
    doc: &mut Value,
    connections: Picks<'_>,
    pages: &OnPages,
) -> Vec<String> {
    let mut unsure = Vec::new();
    let package = from.split('/').next().unwrap_or_default();
    // The copy is the user's own, and what a package can't do it doesn't bring to the user either.
    if kind == "screens" {
        let known = Known::installed_of(root, |_| package != "mine" && package != "sidegrid");
        foreign::of_screen(package, doc, &known.iter().collect::<Vec<_>>());
    } else {
        foreign::of_widget(package, doc);
        if from == "sidegrid/web-page" {
            foreign::keeps_nobody(doc);
            let settings = doc.get_mut("settings").and_then(Value::as_array_mut);
            settings
                .into_iter()
                .for_each(|all| all.retain(|one| !foreign::KEEP.iter().any(|id| one["id"] == *id)));
        }
    }
    match kind {
        "widgets" => {
            let brings = Known::installed_of(root, |id| id == package).pop();
            let has_plugin = brings.is_some_and(|known| known.plugin.is_some());
            if let Some(own) = doc.as_object_mut().filter(|_| has_plugin) {
                own.entry("source")
                    .or_insert_with(|| format!("pkg.{package}").into());
            }
        }
        "screens" => {
            doc.as_object_mut().map(|own| own.remove("template"));
            itself(doc, from, &format!("mine/{to}"));
            if package != "mine" {
                let (chosen, only) = connections;
                let known = Known::installed_of(root, |id| {
                    let on_pages = pages.values().flat_map(BTreeMap::keys);
                    let mut all = chosen.keys().chain(only.keys()).chain(on_pages);
                    // Its own widgets can read the plugin of another one.
                    id == package
                        || all
                            .any(|of| of.split_once('/').is_some_and(|(package, _)| package == id))
                });
                let of_pages = doc.get_mut("pages").and_then(Value::as_array_mut);
                for page in of_pages.into_iter().flatten() {
                    let Some(own) = page["id"].as_str().and_then(|id| pages.get(id)) else {
                        continue;
                    };
                    let mut here = chosen.clone();
                    here.extend(own.clone());
                    let on_it = page.get_mut("cards").and_then(Value::as_array_mut);
                    let on_it = on_it.into_iter().flatten();
                    on_it
                        .filter_map(Value::as_object_mut)
                        .for_each(|card| connect(card, &known, (&here, only)));
                    name(page, &names(&known, (&here, only)));
                }
                unsure = alerts(doc, &known, connections, pages);
                // What a page has by now stays.
                cards(doc, &mut |card| connect(card, &known, connections));
                name(doc, &names(&known, connections));
            }
        }
        _ => {}
    }
    unsure
}

/// Gives each alert the connection of the page it goes to, or else of the cards it lights. When neither tells, and the pages show
/// different ones, it has the one for all of the screen and is off. Gives the ids of those.
fn alerts(
    doc: &mut Value,
    known: &[Known],
    (chosen, only): Picks<'_>,
    pages: &OnPages,
) -> Vec<String> {
    let mut all = doc["alerts"].take();
    let usual = names(known, (chosen, only));
    let on = |page: &str| match pages.get(page) {
        Some(own) => {
            let mut here = chosen.clone();
            here.extend(own.clone());
            names(known, (&here, only))
        }
        None => usual.clone(),
    };
    let list = |of: &Value, key: &str| of[key].as_array().cloned().unwrap_or_default();
    let mut unsure = Vec::new();
    for alert in all.as_array_mut().into_iter().flatten() {
        let mut can: Vec<_> = if let Some(page) = alert["go"]["page"].as_str() {
            vec![on(page)]
        } else {
            let lit = list(alert, "highlight");
            let has = |of: &Value, key: &str| list(of, key).iter().any(|c| lit.contains(&c["id"]));
            let its = list(doc, "pages");
            let its = its.iter().filter(|page| has(page, "cards"));
            let mut can: Vec<_> = its.filter_map(|p| p["id"].as_str().map(on)).collect();
            let pinned = list(doc, "pinned");
            let is_beside = |one: &Value| lit.contains(&one["id"]) || has(one, "rail");
            if pinned.iter().any(is_beside) {
                can.push(usual.clone());
            }
            can
        };
        if can.is_empty() {
            can = pages.keys().map(|page| on(page)).collect();
            can.push(usual.clone());
        }
        let as_in = |names: &[(String, String)]| {
            let mut alert = alert.clone();
            name(&mut alert, names);
            alert
        };
        let first = as_in(&can[0]);
        if can.iter().all(|names| as_in(names) == first) {
            *alert = first;
            continue;
        }
        *alert = as_in(&usual);
        alert["off"] = true.into();
        unsure.extend(alert["id"].as_str().map(str::to_string));
    }
    if all.is_null() {
        doc.as_object_mut().map(|doc| doc.remove("alerts"));
    } else {
        doc["alerts"] = all;
    }
    unsure
}

/// What the values of each plugin are called with its connection, and what they are called in a package.
fn names(known: &[Known], connections: Picks<'_>) -> Vec<(String, String)> {
    let of = |known: &Known| {
        let own = pick(known, kind_of(known, None), connections)?;
        let id = &known.id;
        Some((format!("pkg.{id}.*."), format!("pkg.{id}.{own}.")))
    };
    known.iter().filter_map(of).collect()
}

/// A touch that shows the screen itself shows the copy, and an alert for it is for that. A widget and a theme can have the same name, so only that is looked at.
fn itself(value: &mut Value, from: &str, to: &str) {
    match value {
        Value::Array(all) => all.iter_mut().for_each(|v| itself(v, from, to)),
        Value::Object(map) => {
            for (key, value) in map {
                if key == "screen" && value == from {
                    *value = to.into();
                } else if let ("screens", Value::Array(all)) = (key.as_str(), &mut *value) {
                    let its = all.iter_mut().filter(|name| **name == from);
                    its.for_each(|name| *name = to.into());
                } else {
                    itself(value, from, to);
                }
            }
        }
        _ => {}
    }
}

/// Everything on a screen that shows a widget: the cards, what is pinned, and what is in a rail.
fn cards(doc: &mut Value, change: &mut dyn FnMut(&mut Map<String, Value>)) {
    let mut each = |list: Option<&mut Value>, inside: &str| {
        for item in list.and_then(Value::as_array_mut).into_iter().flatten() {
            if let Some(card) = item.as_object_mut() {
                change(card);
            }
            let inside = item.get_mut(inside).and_then(Value::as_array_mut);
            let inside = inside.into_iter().flatten();
            inside
                .filter_map(Value::as_object_mut)
                .for_each(&mut *change);
        }
    };
    each(doc.get_mut("pages"), "cards");
    each(doc.get_mut("pinned"), "rail");
}

/// The kind of connection that is read: the only one the plugin has, or the one all commands of the widget are for. `plugin.json`
/// says of no value which kind it is from, so for the rest it can't be told.
fn kind_of<'a>(known: &'a Known, widget: Option<&Value>) -> Option<&'a str> {
    let kinds = known.plugin.as_ref()?.get("connections")?.as_array()?;
    if let [one] = kinds.as_slice() {
        return one.get("id")?.as_str();
    }
    let widget = widget?.to_string();
    let sent = known
        .commands()
        .filter(|(name, _)| widget.contains(&format!("\"this.{name}\"")));
    let told: BTreeSet<_> = sent
        .filter_map(|(_, command)| command.get("connection")?.as_str())
        .collect();
    told.first().copied().filter(|_| told.len() == 1)
}

/// The connection for what reads this kind of the package: never one of another. When the kind can't be told, it is the one the user
/// chose for the package, if that is a single one.
fn pick<'a>(known: &Known, kind: Option<&str>, (chosen, only): Picks<'a>) -> Option<&'a str> {
    let front = format!("{}/", known.id);
    let found = match kind {
        Some(kind) => {
            let of = format!("{front}{kind}");
            chosen.get(&of).or_else(|| only.get(&of))
        }
        None => {
            let mut all = chosen.iter().filter(|(of, _)| of.starts_with(&front));
            let first = all.next().filter(|_| all.next().is_none());
            first.map(|(_, own)| own)
        }
    };
    found.map(String::as_str)
}

/// A card names the connection when its widget reads the plugin of its package.
fn connect(card: &mut Map<String, Value>, known: &[Known], connections: Picks<'_>) {
    let name = card.get("widget").and_then(Value::as_str);
    let Some((package, id)) = name.and_then(|name| name.split_once('/')) else {
        return;
    };
    let of = |id: &str| known.iter().find(|known| known.id == id);
    let brings = Known::builtin();
    let widget = of(package).or((package == brings.id).then_some(brings));
    let Some(widget) = widget.and_then(|known| known.widgets.get(id)) else {
        return;
    };
    let source = widget.get("source").and_then(Value::as_str);
    let from = source.map_or(Some(package), |source| source.strip_prefix("pkg."));
    let own = match from.map(of) {
        Some(known) => known
            .filter(|known| known.plugin.is_some())
            .and_then(|known| pick(known, kind_of(known, Some(widget)), connections)),
        // A source of Sidegrid's own shows its first one, unless another was chosen.
        None => source.and_then(|source| connections.0.get(source).map(String::as_str)),
    };
    let is_said = card.contains_key("connection") || card.contains_key("connections");
    if let Some(own) = own.filter(|_| !is_said) {
        card.insert("connection".into(), own.into());
    }
}

/// Writes these names otherwise wherever they are, also inside a text.
fn name(value: &mut Value, names: &[(String, String)]) {
    let new = |text: &str| {
        let is_in = names.iter().any(|(old, _)| text.contains(old));
        is_in.then(|| {
            let all = names.iter();
            all.fold(text.to_string(), |text, (old, new)| text.replace(old, new))
        })
    };
    match value {
        Value::String(text) => {
            if let Some(new) = new(text) {
                *text = new;
            }
        }
        Value::Array(all) => all.iter_mut().for_each(|v| name(v, names)),
        Value::Object(map) => {
            for (key, mut value) in std::mem::take(map) {
                name(&mut value, names);
                map.insert(new(&key).unwrap_or(key), value);
            }
        }
        _ => {}
    }
}
