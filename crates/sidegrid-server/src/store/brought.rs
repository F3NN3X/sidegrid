//! A backup that comes from a file, as from another PC. Nothing in it is trusted because it says so.
use super::backup::{self, LIMITS, Why};
use super::{Refused, disk, inside, restore, secrets, text};
use serde_json::{Value, json};
use sidegrid_sources::deck::FORGOTTEN;
use std::fs;
use std::io::{self, Read};
use std::path::Path;

const CONNECTIONS: &str = "state/connections.json";
const SETTINGS: &str = "state/settings.json";
/// What of the settings says what is allowed on this PC, who gets in, and what starts or is fetched by itself.
const OURS: [&str; 5] = ["safety", "network", "notices", "start", "updates"];

/// Puts it with the others once all of it was looked at. Refused, nothing of it stays. Gives its name.
pub fn take_in(root: &Path, from: impl Read) -> Result<String, Refused> {
    let (name, ()) = backup::put(root, Why::File, |mut out, new| {
        let most = LIMITS.file;
        let read = io::copy(&mut from.take(most + 1), &mut out).map_err(|e| disk::refused(&e))?;
        if read > most {
            let why = "This file is larger than a backup can be: 4 GB.";
            return Err(Refused::Unusable(why.into()));
        }
        out.sync_all().map_err(|e| disk::refused(&e))?;
        drop(out);
        inside::check(new).map_err(Refused::Unusable)
    })?;
    Ok(name)
}

fn is_set(value: &Value) -> bool {
    !value.is_null() && *value != json!({})
}

/// What the connections of a file have that was only said or accepted on its own PC is taken from this one's, or goes: the decks that the
/// app of the Stream Deck has to delete, and a server's certificate, for which that is asked again.
fn settle_connections(new: &mut Value, now: &Value) {
    let all = |doc: &Value| doc["connections"].as_array().cloned().unwrap_or_default();
    let now = all(now);
    for own in new["connections"].as_array_mut().into_iter().flatten() {
        let same = |keys: &[&str]| now.iter().find(|n| keys.iter().all(|k| n[k] == own[k]));
        // There is one at most, whatever it goes by.
        let deck = same(&["for"]).filter(|_| own["for"] == "deck");
        let gone = deck.and_then(|deck| deck["fields"].get(FORGOTTEN)).cloned();
        let accepted = same(&["id", "for", "address"]);
        let accepted = accepted.and_then(|n| n.get("certificate")).cloned();
        let is_deck = own["for"] == "deck";
        let Some(own) = own.as_object_mut() else {
            continue;
        };
        match accepted {
            Some(accepted) => _ = own.insert("certificate".into(), accepted),
            None => _ = own.remove("certificate"),
        }
        if !is_deck {
            continue;
        }
        if let Some(gone) = gone {
            let fields = own.entry("fields").or_insert_with(|| json!({}));
            if !fields.is_object() {
                *fields = json!({});
            }
            fields[FORGOTTEN] = gone;
        } else if let Some(fields) = own.get_mut("fields").and_then(Value::as_object_mut) {
            fields.remove(FORGOTTEN);
        }
    }
}

/// What was unpacked of such a one may not say what is allowed on this PC, or that a connection has a key here. For whoever lets nobody
/// else change the files.
pub fn settle(root: &Path) -> Result<(), Refused> {
    let refused = |e: io::Error| disk::refused(&e);
    let read = |file: &Path| disk::read(root, file).map_err(refused);
    let file = restore::new(root, CONNECTIONS);
    if let Some(found) = read(&file)? {
        match secrets::blanked(root, &found) {
            Some((blank, _)) => {
                let mut new: Value = serde_json::from_slice(&blank).unwrap_or_default();
                let now = read(&root.join(CONNECTIONS))?;
                let now = now.and_then(|now| serde_json::from_slice(text::without_mark(&now)).ok());
                settle_connections(&mut new, &now.unwrap_or_default());
                let new = text::tidy(new.to_string().as_bytes());
                disk::write(root, &file, &new).map_err(refused)?;
            }
            None => fs::remove_file(&file).map_err(refused)?,
        }
    }
    let file = restore::new(root, SETTINGS);
    let now = read(&root.join(SETTINGS))?;
    let now: Value = now
        .and_then(|now| serde_json::from_slice(text::without_mark(&now)).ok())
        .unwrap_or_else(|| super::settings::without_file(root));
    let new = read(&file)?.and_then(|new| serde_json::from_slice(text::without_mark(&new)).ok());
    // Also when it has none that can be used: this PC keeps its own then too.
    let mut new = new
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({ "format": 1 }));
    for name in OURS {
        new[name] = now[name].clone();
    }
    if let Some(new) = new.as_object_mut() {
        new.retain(|name, value| !OURS.contains(&name.as_str()) || is_set(value));
    }
    let new = text::tidy(new.to_string().as_bytes());
    disk::write(root, &file, &new).map_err(refused)
}
