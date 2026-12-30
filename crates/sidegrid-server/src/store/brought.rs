//! What a backup may not bring, above all one that comes from a file, as from another PC. Nothing in it is trusted because it says so.
use super::backup::{self, LIMITS, Why};
use super::{Refused, disk, inside, restore, secrets, text};
use serde_json::{Value, json};
use sidegrid_sources::deck::FORGOTTEN;
use sidegrid_sources::rust_panel::ID as PANEL;
use std::fs;
use std::io::{self, Read};
use std::path::Path;

const CONNECTIONS: &str = "state/connections.json";
const SETTINGS: &str = "state/settings.json";
/// What of the settings says what is allowed on this PC. It comes from no backup.
const SAFETY: &str = "safety";
/// And what says which backups are made and deleted by themselves: an older number would delete the ones there are.
const BACKUPS: &str = "backups";
/// And what says who gets in, and what starts or is fetched by itself. It doesn't come from a file.
const OURS: [&str; 4] = ["network", "notices", "start", "updates"];

/// Puts it with the others once all of it was looked at. Refused, nothing of it stays. Gives its name.
pub fn take_in(root: &Path, from: impl Read) -> Result<String, Refused> {
    let (name, ()) = backup::put(root, Why::File, |mut out, new| {
        let most = LIMITS.file;
        let read = io::copy(&mut from.take(most + 1), &mut out).map_err(|e| disk::refused(&e))?;
        if read > most {
            let why = "Backup exceeds the 4 GB limit. Choose a smaller file.";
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
    // Where Rust Panel is belongs to the choice in `network`, which is this PC's own: so is what is kept of it.
    let own: Vec<_> = now.iter().filter(|c| c["for"] == PANEL).collect();
    if let Some(new) = new["connections"].as_array_mut() {
        new.retain(|c| c["for"] != PANEL && own.iter().all(|own| own["id"] != c["id"]));
        new.extend(own.into_iter().cloned());
    }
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

/// What was unpacked may not say what is allowed on this PC, whatever its name says of where it was made. One from a file may not say who
/// gets in either, or that a connection has a key here. For whoever lets nobody else change the files.
pub fn settle(root: &Path, is_from_file: bool) -> Result<(), Refused> {
    if is_from_file {
        connections(root)?;
    }
    settings(root, is_from_file)
}

fn read(root: &Path, file: &Path) -> Result<Option<Vec<u8>>, Refused> {
    disk::read(root, file).map_err(|e| disk::refused(&e))
}

fn connections(root: &Path) -> Result<(), Refused> {
    let refused = |e: io::Error| disk::refused(&e);
    let file = restore::new(root, CONNECTIONS);
    let found = read(root, &file)?;
    let blank = found
        .as_ref()
        .and_then(|found| Some(secrets::blanked(root, found)?.0));
    if found.is_some() && blank.is_none() {
        fs::remove_file(&file).map_err(refused)?;
    }
    // Without one there are none in it.
    let none = || json!({ "format": 1, "connections": [] });
    let is_there = blank.is_some();
    let new = blank.map(|blank| serde_json::from_slice(&blank).unwrap_or_default());
    let mut new: Value = new.unwrap_or_else(none);
    let now = read(root, &root.join(CONNECTIONS))?;
    let now = now.and_then(|now| serde_json::from_slice(text::without_mark(&now)).ok());
    settle_connections(&mut new, &now.unwrap_or_default());
    if !is_there && new == none() {
        return Ok(());
    }
    let new = text::tidy(new.to_string().as_bytes());
    disk::write(root, &file, &new).map_err(refused)
}

fn settings(root: &Path, is_from_file: bool) -> Result<(), Refused> {
    let file = restore::new(root, SETTINGS);
    let found = read(root, &root.join(SETTINGS))?;
    let is_usable = found.as_deref().and_then(super::settings::usable).is_some();
    let now = found.and_then(|now| serde_json::from_slice(text::without_mark(&now)).ok());
    let now = now.filter(Value::is_object);
    let mut now = now.unwrap_or_else(|| super::settings::without_file(root));
    if !is_usable {
        // What holds while the file can't be used, and not what makes it so.
        now[SAFETY] = super::settings::without_file(root)[SAFETY].clone();
    }
    // Every program's notifications are read only once that was held for here, whichever backup it is.
    let every = is_usable && now["notices"]["every"] == true;
    let new = read(root, &file)?;
    let new = new.and_then(|new| serde_json::from_slice(text::without_mark(&new)).ok());
    let new = new.filter(Value::is_object);
    let was = new.as_ref().unwrap_or(&Value::Null);
    // Another PC edits only while that was allowed here and now: a backup of before can turn it off, and not on.
    let edits = is_usable && now["network"]["edit"] == true;
    let is_same = was[SAFETY] == now[SAFETY]
        && was[BACKUPS] == now[BACKUPS]
        && (was["notices"]["every"] == true) == every
        && (edits || was["network"]["edit"] != true);
    if !is_from_file && is_same {
        return Ok(());
    }
    // Also when it has none that can be used: this PC keeps its own then too.
    let mut new = new.unwrap_or_else(|| json!({ "format": 1 }));
    let stays = [SAFETY, BACKUPS].into_iter();
    let stays: Vec<_> = stays
        .chain(OURS.into_iter().filter(|_| is_from_file))
        .collect();
    for name in &stays {
        new[*name] = now[*name].clone();
    }
    if every && !new["notices"].is_object() {
        new["notices"] = json!({});
    }
    let network = new.get_mut("network").and_then(Value::as_object_mut);
    if let Some(network) = network.filter(|_| !edits) {
        network.remove("edit");
        if network.is_empty() {
            new["network"].take();
        }
    }
    let notices = new.get_mut("notices").and_then(Value::as_object_mut);
    if let Some(notices) = notices {
        notices.remove("every");
        if every {
            notices.insert("every".into(), true.into());
        }
        if notices.is_empty() {
            new["notices"].take();
        }
    }
    if let Some(new) = new.as_object_mut() {
        new.retain(|name, value| {
            let is_kept =
                ["notices", "network"].contains(&name.as_str()) || stays.contains(&name.as_str());
            !is_kept || is_set(value)
        });
    }
    let new = text::tidy(new.to_string().as_bytes());
    disk::write(root, &file, &new).map_err(|e| disk::refused(&e))
}
