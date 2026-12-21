//! The keys of the displays when a backup is put back. A backup can be older than the day somebody was sent away, so no key comes from
//! it: each display keeps the one it has now, or has none. The remotes are in no backup, so they stay as they are.
use super::{Refused, disk, restore, text};
use serde_json::Value;
use std::path::Path;

const DISPLAYS: &str = "state/displays.json";

/// The displays in a file. None when there is no such file, or when it can't be used.
fn read(root: &Path, file: &Path) -> Result<Option<Value>, Refused> {
    let found = disk::read(root, file).map_err(|e| disk::refused(&e))?;
    Ok(found.and_then(|found| text::usable(&found, "Displays").ok()))
}

/// Puts the keys that are good now in what was unpacked. For whoever lets nobody else change the files.
pub fn keep(root: &Path) -> Result<(), Refused> {
    let file = restore::new(root, DISPLAYS);
    let Some(mut new) = read(root, &file)? else {
        return Ok(());
    };
    let now = read(root, &root.join(DISPLAYS))?.unwrap_or_default();
    let now = now["displays"].as_array().cloned().unwrap_or_default();
    for display in new["displays"].as_array_mut().into_iter().flatten() {
        let own = now.iter().find(|d| d["id"] == display["id"]);
        let key = own.and_then(|d| d.get("key")).cloned();
        let Some(display) = display.as_object_mut() else {
            continue;
        };
        match key {
            Some(key) => _ = display.insert("key".into(), key),
            None => _ = display.remove("key"),
        }
    }
    let new = text::tidy(new.to_string().as_bytes());
    disk::write(root, &file, &new).map_err(|e| disk::refused(&e))
}
