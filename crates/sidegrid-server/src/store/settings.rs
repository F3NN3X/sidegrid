//! The settings as whoever starts needs them: also while another program holds their file, and when it can't be used.
use super::{
    Doc, Kind, LAST_GOOD, MadeFrom, Refused, Saved, Store, disk, lock, old_names, replaced,
    restore, text,
};
use serde_json::{Value, json};
use sidegrid_formats::types::Settings;
use std::borrow::Cow;
use std::path::Path;
use std::time::{Duration, Instant};

const SETTINGS: &str = "state/settings.json";
const USUAL: &[u8] = br#"{ "format": 1 }"#;

/// The settings as the server and the app start with them, and whether another program holds their file. That is waited for, up to
/// `patience`; then, as when the file can't be used, it is the last good ones. The app asks this without a store.
pub fn settings(root: &Path, patience: Duration) -> (Settings, bool) {
    settings_by(root, patience, reads(root))
}

/// What the file says now. None while it is held or can't be used, for who would rather change nothing then.
pub fn written(root: &Path) -> Option<Settings> {
    match reads(root)() {
        Ok(Some(json)) => usable(&json),
        Ok(None) => serde_json::from_value(without_file(root)).ok(),
        Err(_) => None,
    }
}

fn reads(root: &Path) -> impl Fn() -> Result<Option<Vec<u8>>, Refused> {
    let read = move || disk::read(root, &root.join(SETTINGS)).map_err(|e| disk::refused(&e));
    // Without its file, but with a mark of a write or a restore, it is held too.
    let marked = move || {
        replaced::marked(root)
            .iter()
            .any(|d| d.kind == Kind::Settings)
    };
    move || match read()? {
        None if marked() || restore::has_begun(root) => Err(Refused::Busy),
        found => Ok(found),
    }
}

/// The same by the names of now: the server asks for its port before the file is written by them.
pub(super) fn now(json: &[u8]) -> Cow<'_, [u8]> {
    old_names::renamed(Path::new(""), Kind::Settings, json).map_or(Cow::Borrowed(json), Cow::Owned)
}

pub(super) fn usable(json: &[u8]) -> Option<Settings> {
    let json = &*now(json);
    let read = |json: &[u8]| {
        let doc = text::usable(json, "Settings").ok()?;
        serde_json::from_value::<Settings>(doc).ok()
    };
    read(json)
        .or_else(|| read(&known_in_later(json)?))
        .or_else(|| read(&without_address(json)?))
}

/// What this version knows of the settings that a later one saved: they are left as they are, and what they say of the port, and of what
/// may be done with this PC, still holds.
fn known_in_later(json: &[u8]) -> Option<Vec<u8>> {
    let doc: Value = serde_json::from_slice(json).ok()?;
    if !text::is_later(json, "Settings") {
        return None;
    }
    let mut known = json!({ "format": 1 });
    let can_be_used = |doc: &Value| text::usable(doc.to_string().as_bytes(), "Settings").is_ok();
    for (name, value) in doc.as_object()? {
        if ["format", "savedBy"].contains(&name.as_str()) {
            continue;
        }
        let mut with = known.clone();
        with[name] = value.clone();
        if can_be_used(&with) {
            known = with;
            continue;
        }
        for (inner, value) in value.as_object().into_iter().flatten() {
            let mut with = known.clone();
            with[name][inner] = value.clone();
            if can_be_used(&with) {
                known = with;
            }
        }
    }
    Some(known.to_string().into_bytes())
}

/// When only the address of the sensors is wrong, all the others without it: one with a password in it goes no further than the file.
pub(super) fn without_address(json: &[u8]) -> Option<Vec<u8>> {
    let mut doc: Value = serde_json::from_slice(json).ok()?;
    doc.get_mut("network")?.as_object_mut()?.remove("data")?;
    let rest = doc.to_string().into_bytes();
    text::usable(&rest, "Settings").ok()?;
    Some(text::tidy(&rest))
}

/// What there is without a file. When there were settings before, as when theirs was damaged and put aside, what may be done with this PC
/// stays as it was: nothing of strangers runs again because a file broke.
pub(super) fn without_file(root: &Path) -> Value {
    let mut usual = json!({ "format": 1 });
    let safety = last_good(root).and_then(|good| good.safety);
    if let Some(safety) = safety.and_then(|safety| serde_json::to_value(safety).ok()) {
        usual["safety"] = safety;
    }
    usual
}

fn last_good(root: &Path) -> Option<Settings> {
    let json = disk::read(root, &root.join(LAST_GOOD)).ok().flatten();
    json.and_then(|json| usable(&json))
}

/// The same as it is written, for who changes something in it.
pub(super) fn last_good_json(root: &Path) -> Option<Value> {
    let json = disk::read(root, &root.join(LAST_GOOD)).ok().flatten()?;
    text::usable(&json, "Settings").ok()
}

impl Store {
    /// The same, for the server. What can be used is the last good ones from then on, whoever wrote it.
    pub fn settings(&self, patience: Duration) -> (Settings, bool) {
        let doc = Doc::new(Kind::Settings, None).expect("there is one");
        settings_by(&self.root, patience, || {
            let _inside = self.enter();
            let own = self.own(&doc);
            let _own = lock(&own);
            let found = self.bytes(&doc)?;
            if let Some(json) = &found {
                if text::usable(json, doc.format()).is_ok() {
                    self.keep_good(json);
                } else if !text::is_later(json, doc.format())
                    && let Some(rest) = without_address(json)
                {
                    self.keep_good(&rest);
                }
            }
            Ok(found)
        })
    }

    /// Writes the last ones that could be used again, in the place of a file that can't be, which is put aside, or that already was.
    pub fn last_good_back(&self) -> Result<Saved, Refused> {
        let doc = Doc::new(Kind::Settings, None).expect("there is one");
        let from = match self.read(&doc) {
            Err(Refused::Broken(_, version)) => MadeFrom::Version(version),
            Ok(read) if read.version.is_none() => MadeFrom::Nothing,
            // Somebody has put it right meanwhile, and that isn't undone.
            Ok(read) => return Err(Refused::Stale(read.version)),
            Err(why) => return Err(why),
        };
        let json = disk::read(&self.root, &self.root.join(LAST_GOOD));
        let json = json.ok().flatten().filter(|json| usable(json).is_some());
        self.write(&doc, json.as_deref().unwrap_or(USUAL), &from)
    }
}

fn settings_by(
    root: &Path,
    patience: Duration,
    read: impl Fn() -> Result<Option<Vec<u8>>, Refused>,
) -> (Settings, bool) {
    let began = Instant::now();
    let (found, held) = loop {
        match read() {
            Ok(None) => break (serde_json::from_value(without_file(root)).ok(), false),
            Ok(Some(json)) => break (usable(&json).or_else(|| last_good(root)), false),
            Err(_) if began.elapsed() < patience => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => break (last_good(root), true),
        }
    };
    let settings = found.or_else(|| usable(USUAL));
    (settings.expect("the usual settings have their shape"), held)
}
