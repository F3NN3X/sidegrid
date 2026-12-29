//! What this PC and its user can be known by, from what is saved here.
use super::super::Not;
use crate::connections::{device, kinds};
use crate::displays::new_id;
use crate::store::{Store, disk};
use serde_json::{Map, Value};
use sidegrid_formats::private::Own;
use sidegrid_formats::{Known, is_device};

/// The shortest word that is looked for in what the user wrote: a shorter one is in too much else.
const SHORTEST: usize = 3;

/// One of the files in `state/`, with what it has to hold. One that isn't there holds nothing. When it is there and can't be read, nobody
/// can say what is the user's, so nothing goes out.
fn read(store: &Store, (file, key, what): (&str, &str, &str)) -> Result<Value, Not> {
    let found = store.within(|root| disk::read(root, &root.join("state").join(file)));
    let not = || {
        Not::Say(format!(
            "Nothing was exported: your {what} can't be read (state/{file}), so Sidegrid can't tell what in this is only yours. Try again in a moment. If it stays like this, put back a backup in Settings."
        ))
    };
    let Some(bytes) = found.map_err(|_| not())? else {
        return Ok(Value::Null);
    };
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    let mut doc: Value = serde_json::from_slice(bytes).map_err(|_| not())?;
    let own = doc.as_object_mut().ok_or_else(not)?.remove(key);
    let own = own.unwrap_or_default();
    let is_whole = match &own {
        Value::Array(all) => key != "names" && all.iter().all(Value::is_object),
        Value::Object(all) if key == "names" => all.values().all(Value::is_string),
        Value::Object(all) if key == "sources" => all.get("names").is_none_or(|names| {
            let names = names.as_object();
            names.is_some_and(|names| names.values().all(Value::is_string))
        }),
        other => other.is_null(),
    };
    if is_whole { Ok(own) } else { Err(not()) }
}

/// What a connection is of: its usual title, and what is typed for it.
struct Kind {
    title: String,
    fields: Vec<Value>,
}

/// Of a source of Sidegrid's own, or of a plugin.
fn kind(known: &[&Known], of: &str) -> Option<Kind> {
    let Some((package, id)) = of.split_once('/') else {
        let kinds::Kind { title, fields, .. } = kinds::own(of)?;
        return Some(Kind { title, fields });
    };
    let mut all = known.iter().filter(|known| known.id == package);
    let kind = all.next()?.connections().find(|kind| kind["id"] == id)?;
    let mut fields = kind["fields"].as_array().cloned().unwrap_or_default();
    if is_device(kind) {
        fields.extend(device::fields());
    }
    Some(Kind {
        title: kind["title"].as_str()?.to_string(),
        fields,
    })
}

/// Whether anybody's connection of this kind has this id when they call it nothing else, or `host-2` for the second.
fn is_usual(id: &str, of: &str, title: &str) -> bool {
    let short = of.rsplit('/').next().unwrap_or_default();
    let usual = new_id(title, short, |_| false);
    let is_number = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    let front = id.rsplit_once('-').filter(|(_, n)| is_number(n));
    [Some(id), front.map(|(front, _)| front)].contains(&Some(usual.as_str()))
}

/// What to look for. `with_names`: also what connections and displays are called, which are words that people use for much else.
pub fn words(store: &Store, pc: &str, known: &[&Known], with_names: bool) -> Result<Own, Not> {
    let connections = read(store, ("connections.json", "connections", "connections"))?;
    let displays = read(store, ("displays.json", "displays", "displays"))?;
    let values = read(store, ("settings.json", "names", "settings"))?;
    let mut sources = read(store, ("settings.json", "sources", "settings"))?;
    let sources = sources["names"].take();
    let mut own = Own::default();
    own.words.push(pc.to_string());
    let mut names = Vec::new();
    for one in connections.as_array().into_iter().flatten() {
        let text = |key: &str| one[key].as_str().unwrap_or_default().to_string();
        let (of, title) = (text("for"), text("title"));
        let kind = kind(known, &of);
        own.words.push(text("address"));
        if let Ok(address) = url::Url::parse(&text("address")) {
            own.words.extend(address.host_str().map(str::to_string));
        }
        for (id, value) in one["fields"].as_object().into_iter().flatten() {
            // What is chosen from a list is the same for everybody.
            let is_typed = kind.as_ref().is_none_or(|kind| {
                let field = kind.fields.iter().find(|field| field["id"] == id.as_str());
                field.is_none_or(|field| field["type"] != "choice")
            });
            own.words
                .extend(value.as_str().filter(|_| is_typed).map(str::to_string));
        }
        let id = text("id");
        if !kind
            .as_ref()
            .is_some_and(|kind| is_usual(&id, &of, &kind.title))
        {
            own.ids.push(id.clone());
        }
        if kind.is_none_or(|kind| kind.title != title) {
            names.push(title);
        }
        own.connections.push((of, id));
    }
    let displays = displays.as_array().into_iter().flatten();
    names.extend(displays.filter_map(|one| Some(one["title"].as_str()?.to_string())));
    let values = [&values, &sources].into_iter().filter_map(Value::as_object);
    let values = values.flat_map(Map::values);
    own.names
        .extend(values.filter_map(|name| Some(name.as_str()?.to_string())));
    if with_names {
        own.names.append(&mut names);
    }
    for all in [&mut own.words, &mut own.names] {
        all.retain(|word| word.trim().chars().count() >= SHORTEST);
    }
    Ok(own)
}

#[test]
fn what_is_chosen_for_a_device_is_nobodys_own_word() {
    let root = std::env::temp_dir().join(format!("sidegrid-own-words-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let write = |file: &str, value: Value| {
        let file = root.join(file);
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("made");
        std::fs::write(file, value.to_string()).expect("written");
    };
    let plugin = serde_json::json!({ "format": 1, "connections": [
        { "id": "nas", "title": "NAS", "address": "yours", "speaks": "snmp" }] });
    write("acme.nas/plugin/plugin.json", plugin);
    let saved = serde_json::json!({ "connections": [{ "id": "nas", "title": "NAS", "for": "acme.nas/nas",
        "address": "snmp://nas.home.example:161",
        "fields": { "version": "3", "user": "attic-reader", "sign": "SHA-256", "seal": "none" } }] });
    let store = Store::open(&root.join("store"), "test");
    write("store/state/connections.json", saved);
    let known = Known::read(&root.join("acme.nas"), "acme.nas");
    let own = words(&store, "a-pc", &[&known], true).expect("words");
    let all = ["a-pc", "snmp://nas.home.example:161", "nas.home.example"];
    assert_eq!(own.words, [&all[..], &["attic-reader"]].concat());
    drop(store);
    let _ = std::fs::remove_dir_all(&root);
}
