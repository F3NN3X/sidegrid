//! The keys of the displays when a backup is put back. A backup can be older than the day somebody was sent away, so no key comes from
//! it: each display keeps the one it has now, or has none. The remotes are in no backup, so they stay as they are. What comes from a file
//! gives a display no right either: whoever is let in here would have it. Nor does it have a touchscreen read: a port is another one on each
//! PC. And where a display is stays as it is now: a window that was sent
//! away since doesn't open again, and an address that was made since goes on.
//!
//! A save brings no key either: the studio can undo what ended one, and then has it in its hands once more.
use super::{Refused, disk, restore, text};
use crate::displays::to_page;
use serde_json::{Map, Value};
use std::path::Path;

const DISPLAYS: &str = "state/displays.json";
const KEY: &str = "key";
/// What only this PC says, whatever a file has: what a display may do, and which touchscreen is read for it.
const OWN: [&str; 3] = ["press", "answer", "panel"];

/// The displays in a file. None when there is no such file, or when it can't be used.
fn read(root: &Path, file: &Path) -> Result<Option<Value>, Refused> {
    let found = disk::read(root, file).map_err(|e| disk::refused(&e))?;
    Ok(found.and_then(|found| text::usable(&found, "Displays").ok()))
}

/// Displays that somebody saves, without the keys that aren't theirs in the file as it is now. None when they have no other.
pub fn only_known(new: &Value, old: Option<&[u8]>) -> Option<Value> {
    let old = old.and_then(|old| text::usable(old, "Displays").ok());
    let old = old.unwrap_or_default();
    let old = old["displays"].as_array().map_or(&[][..], Vec::as_slice);
    let mut new = new.clone();
    let mut differs = false;
    for display in new["displays"].as_array_mut()? {
        let own = old.iter().find(|d| d["id"] == display["id"]);
        let is_known = own.is_some_and(|own| own[KEY] == display[KEY]);
        if !is_known && let Some(display) = display.as_object_mut() {
            differs |= display.remove(KEY).is_some();
        }
    }
    differs.then_some(new)
}

/// Puts the keys that are good now in what was unpacked, and what each display may do and which touchscreen it has now when that came from
/// a file. For whoever lets nobody else change the files.
pub fn keep(root: &Path, is_from_file: bool) -> Result<(), Refused> {
    let file = restore::new(root, DISPLAYS);
    let Some(mut new) = read(root, &file)? else {
        return Ok(());
    };
    let now = read(root, &root.join(DISPLAYS))?.unwrap_or_default();
    let now = now["displays"].as_array().cloned().unwrap_or_default();
    let own = OWN.iter().filter(|_| is_from_file);
    let stays: Vec<&str> = own.chain([&KEY]).copied().collect();
    for display in new["displays"].as_array_mut().into_iter().flatten() {
        let own = now.iter().find(|d| d["id"] == display["id"]);
        let own = own.and_then(Value::as_object);
        let Some(display) = display.as_object_mut() else {
            continue;
        };
        for name in &stays {
            match own.and_then(|d| d.get(*name)) {
                Some(now) => _ = display.insert((*name).into(), now.clone()),
                None => _ = display.remove(*name),
            }
        }
        // Nobody here knows it, so nobody sent it away: it comes with a file, or there are no displays at all, as after everything was
        // reset. It is as it was there. But a window from a file has to say which monitor by its path, which is another one on each PC:
        // by its name alone it could open here, and nobody chose that.
        let is_new = own.is_none() && (is_from_file || now.is_empty());
        let has_path = display.get("path").and_then(Value::as_str);
        let has_path = has_path.is_some_and(|path| !path.is_empty());
        if is_new && (has_path || !is_from_file) {
            continue;
        }
        to_page(display);
        // Only what this PC says too: which monitor it was on before Rust Panel took it over, for the way back.
        let is_page = |own: &&Map<String, Value>| own.get("kind").is_some_and(|k| k != "window");
        if let Some(taken) = own.filter(is_page).and_then(|own| own.get("taken")) {
            display.insert("taken".into(), taken.clone());
        }
        if let Some(own) = own.filter(|own| own.get("kind").is_some_and(|kind| kind == "window")) {
            let place = ["kind", "monitor", "path"].map(|name| own.get_key_value(name));
            let place = place.into_iter().flatten();
            display.extend(place.map(|(name, now)| (name.clone(), now.clone())));
        }
    }
    let new = text::tidy(new.to_string().as_bytes());
    disk::write(root, &file, &new).map_err(|e| disk::refused(&e))
}
