//! All tests of this crate that see it from outside, as one program: each file as one of its own was linked again, and ran alone.
//! A new file is named here, or it isn't run (tools/check.mjs says so).
mod asks;
mod checker;
mod earlier;
mod live;
mod pack;
mod pieces;
mod signed;
mod since;
mod snmp;
mod uses;

use serde_json::Value;
use sidegrid_formats::Helper;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A folder of its own for one test, which is removed with it.
struct Scratch(PathBuf);

impl Scratch {
    /// The place is new each time: tests run beside each other, and the same name in two of them must not meet.
    fn new(name: &str) -> Self {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let made = MADE.fetch_add(1, Ordering::Relaxed);
        let folder = format!("sidegrid-formats-{name}-{}-{made}", std::process::id());
        let path = std::env::temp_dir().join(folder);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("scratch folder");
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Plugin scripts run in a helper process of their own.
fn helper() -> Helper {
    let program = env!("CARGO_BIN_EXE_sidegrid-formats-helper");
    Helper::new("sidegrid check in formats", program, [""; 0]).passing()
}

fn change(file: &Path, change: impl FnOnce(&mut Value)) {
    let mut doc = serde_json::from_slice(&fs::read(file).expect("read")).expect("JSON");
    change(&mut doc);
    fs::write(file, doc.to_string()).expect("written");
}
