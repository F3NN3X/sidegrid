//! The settings as whoever starts needs them: also while another program holds their file, and when it can't be used.
use super::{Doc, Kind, LAST_GOOD, Refused, Store, disk, lock, replaced, restore, text};
use sidegrid_formats::types::Settings;
use std::path::Path;
use std::time::{Duration, Instant};

const SETTINGS: &str = "state/settings.json";

/// The settings as the server and the app start with them, and whether another program holds their file. That is waited for, up to
/// `patience`; then, as when the file can't be used, it is the last good ones. The app asks this without a store.
pub fn settings(root: &Path, patience: Duration) -> (Settings, bool) {
    let read = || disk::read(root, &root.join(SETTINGS)).map_err(|e| disk::refused(&e));
    // Without its file, but with a mark of a write or a restore, it is held too.
    let marked = || {
        replaced::marked(root)
            .iter()
            .any(|d| d.kind == Kind::Settings)
    };
    let read = || match read()? {
        None if marked() || restore::has_begun(root) => Err(Refused::Busy),
        found => Ok(found),
    };
    settings_by(root, patience, read)
}

impl Store {
    /// The same, for the server.
    pub fn settings(&self, patience: Duration) -> (Settings, bool) {
        let doc = Doc::new(Kind::Settings, None).expect("there is one");
        settings_by(&self.root, patience, || {
            let _inside = self.enter();
            let own = self.own(&doc);
            let _own = lock(&own);
            self.bytes(&doc)
        })
    }
}

fn settings_by(
    root: &Path,
    patience: Duration,
    read: impl Fn() -> Result<Option<Vec<u8>>, Refused>,
) -> (Settings, bool) {
    let began = Instant::now();
    let usable = |json: &[u8]| {
        let doc = text::usable(json, "Settings").ok()?;
        serde_json::from_value::<Settings>(doc).ok()
    };
    let last_good = || {
        let json = disk::read(root, &root.join(LAST_GOOD)).ok().flatten();
        json.and_then(|json| usable(&json))
    };
    let (found, held) = loop {
        match read() {
            Ok(None) => break (None, false),
            Ok(Some(json)) => break (usable(&json).or_else(last_good), false),
            Err(_) if began.elapsed() < patience => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => break (last_good(), true),
        }
    };
    let usual = || usable(br#"{ "format": 1 }"#);
    let settings = found.or_else(usual);
    (settings.expect("the usual settings have their shape"), held)
}
