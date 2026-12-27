//! Which web page Rust Panel shows on which monitor, from the file of its settings. It is only read: that file is Rust Panel's own, and in its
//! addresses are the keys of displays. So of all that is in it only what is needed is taken, a key is kept as the displays' file has it, and
//! why something can't be read is said nowhere, as the reason would have a line of the file in it.
use crate::displays::keys;
use crate::http::guard;
use serde::Deserialize;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;
use url::Url;

/// The file that a test or a try gives, in the place of the real one. Only a debug build looks at it.
const GIVEN: &str = "SIDEGRID_RUST_PANEL_FILE";
/// Below the user's local app data.
const FILE: &str = r"RustPanel\config.toml";
/// Of one that is larger nothing is taken.
const MOST: u64 = 1 << 20;

/// A page of a Sidegrid on this PC that Rust Panel has on a monitor.
#[derive(Clone, PartialEq, Eq)]
pub struct Shown {
    /// The monitor, by Windows' own path of it.
    pub monitor: String,
    pub port: u16,
    /// The hash of the key in the address.
    pub key: String,
}

#[derive(Deserialize)]
struct Settings {
    #[serde(default)]
    panels: Vec<Panel>,
}

/// What is left out is as Rust Panel has it then.
#[derive(Deserialize)]
struct Panel {
    #[serde(default)]
    url: String,
    #[serde(default = "yes")]
    enabled: bool,
    /// A window that the user moves about, which fills no monitor.
    #[serde(default)]
    floating: bool,
    #[serde(default)]
    monitor: Monitor,
}

#[derive(Default, Deserialize)]
struct Monitor {
    #[serde(default)]
    id: String,
}

fn yes() -> bool {
    true
}

/// When the file was changed, and how long it is.
type Stamp = (SystemTime, u64);

/// It is read again only when it is another one.
pub struct RustPanel {
    file: Option<PathBuf>,
    last: Mutex<Option<(Stamp, Arc<Vec<Shown>>)>>,
}

impl RustPanel {
    /// The one of whoever runs this. A debug build only takes the one that is given, and one that is shipped only the real one, or none
    /// when it runs with a data folder that was given: neither a test nor a try ever reads somebody's own.
    pub fn find() -> Self {
        Self::at(file(cfg!(debug_assertions), |name| std::env::var_os(name)))
    }

    fn at(file: Option<PathBuf>) -> Self {
        let last = Mutex::default();
        Self { file, last }
    }

    /// Empty as long as the file is missing, can't be read or isn't understood.
    pub fn shown(&self) -> Arc<Vec<Shown>> {
        self.read().unwrap_or_default()
    }

    fn read(&self) -> Option<Arc<Vec<Shown>>> {
        let path = self.file.as_ref()?;
        let stamp = |about: fs::Metadata| Some((about.modified().ok()?, about.len()));
        let now = stamp(fs::metadata(path).ok().filter(fs::Metadata::is_file)?)?;
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, shown)) = last.as_ref().filter(|(before, _)| *before == now) {
            return Some(Arc::clone(shown));
        }
        // Rust Panel can put another one in its place meanwhile: Rust opens a file so that nobody is kept from that.
        let file = File::open(path).ok()?;
        let now = stamp(file.metadata().ok()?)?;
        let mut text = String::new();
        let shown = if now.1 > MOST {
            Vec::new()
        } else {
            file.take(MOST).read_to_string(&mut text).ok()?;
            understood(&text)
        };
        let shown = Arc::new(shown);
        *last = Some((now, Arc::clone(&shown)));
        Some(shown)
    }
}

fn file(is_debug: bool, set: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let set = |name: &str| set(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    match (is_debug, set("SIDEGRID_DATA_DIR")) {
        (true, _) => set(GIVEN),
        (false, Some(_)) => None,
        (false, None) => set("LOCALAPPDATA").map(|local| local.join(FILE)),
    }
}

fn understood(text: &str) -> Vec<Shown> {
    let settings = toml::from_str::<Settings>(text).ok();
    let panels = settings.into_iter().flat_map(|settings| settings.panels);
    let is_there = |one: &Panel| one.enabled && !one.floating && !one.monitor.id.is_empty();
    let one = |one: Panel| {
        let (port, key) = address(&one.url)?;
        let monitor = one.monitor.id;
        Some(Shown { monitor, port, key })
    };
    panels.filter(is_there).filter_map(one).collect()
}

/// The port and the hash of the key, when it is an address of a display on this PC. One without a key says nothing of which display it is.
fn address(url: &str) -> Option<(u16, String)> {
    let url = url.trim();
    // As Rust Panel does it with one that has no beginning.
    let url = Url::parse(url).or_else(|_| Url::parse(&format!("http://{url}")));
    let url = url.ok()?;
    if url.scheme() != "http" || !guard::is_this_pc(url.host_str()?) {
        return None;
    }
    let key = url.fragment().filter(|key| !key.is_empty())?;
    Some((url.port_or_known_default()?, keys::hash(key)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: &str = r"\\?\DISPLAY#ABC1234#made-up";

    fn panel(url: &str, more: &str) -> String {
        format!("[[panels]]\nurl = \"{url}\"\n{more}\n[panels.monitor]\nid = '{MONITOR}'\n")
    }

    #[test]
    fn only_a_page_of_a_display_on_this_pc_that_fills_a_monitor_counts() {
        let shown = |port| {
            let (monitor, key) = (MONITOR.to_string(), keys::hash("key"));
            vec![Shown { monitor, port, key }]
        };
        for (url, port) in [
            ("http://localhost:3922/#key", 3922),
            ("http://LOCALHOST:3922#key", 3922),
            ("http://127.0.0.1:4000/#key", 4000),
            ("http://[::1]:4000/#key", 4000),
            ("127.0.0.1:3922/#key", 3922),
        ] {
            let found = understood(&panel(url, "enabled = true"));
            assert!(found == shown(port), "{url}");
            assert!(understood(&panel(url, "")) == shown(port), "{url}");
            for off in ["enabled = false", "floating = true"] {
                assert!(understood(&panel(url, off)).is_empty(), "{url} {off}");
            }
        }
        for url in [
            "http://192.168.1.5:3922/#key",
            "http://localhost.example:3922/#key",
            "https://localhost:3922/#key",
            "http://localhost:3922/",
            "http://localhost:3922/#",
            "about:blank#key",
            "",
        ] {
            assert!(understood(&panel(url, "")).is_empty(), "{url}");
        }
        assert!(understood("[[panels]]\nurl = 'http://localhost:3922/#key'").is_empty());
        assert!(understood("version = 1").is_empty());
    }

    #[test]
    fn a_file_that_is_missing_broken_or_too_large_says_nothing_and_a_new_one_counts_at_once() {
        let folder = std::env::temp_dir().join(format!("sidegrid-shown-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("made");
        let path = folder.join("config.toml");
        let found = RustPanel::at(Some(path.clone()));
        let count = |text: &[u8]| {
            fs::write(&path, text).expect("written");
            found.shown().len()
        };
        assert_eq!(found.shown().len(), 0, "missing");
        let good = panel("http://localhost:3922/#key", "");
        assert_eq!(count(good.as_bytes()), 1);
        assert_eq!(count(b"panels = 3"), 0);
        assert_eq!(count(b"[[panels]\nurl"), 0);
        assert_eq!(count(&[0xff, 0xfe, 0]), 0);
        let large = format!("{good}#{}", "x".repeat(MOST as usize));
        assert_eq!(count(large.as_bytes()), 0);
        assert_eq!(count(format!("{good}{good}").as_bytes()), 2);
        fs::remove_file(&path).expect("gone");
        assert_eq!(found.shown().len(), 0, "gone again");
        fs::create_dir(&path).expect("made");
        assert_eq!(found.shown().len(), 0, "a folder");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn never_somebodys_own_in_a_test_or_a_try() {
        let with = |names: &'static [&'static str]| {
            move |name: &str| names.contains(&name).then(|| OsString::from(name))
        };
        assert_eq!(file(true, with(&["LOCALAPPDATA"])), None, "a debug build");
        let tried = with(&["LOCALAPPDATA", "SIDEGRID_DATA_DIR"]);
        assert_eq!(file(false, tried), None, "a data folder that was given");
        assert_eq!(file(false, with(&[GIVEN])), None, "one that is shipped");
        assert_eq!(file(true, with(&[GIVEN])), Some(GIVEN.into()));
        let real = PathBuf::from("LOCALAPPDATA").join(FILE);
        assert_eq!(file(false, with(&["LOCALAPPDATA"])), Some(real));
    }
}
