//! Gives the app the names of the build that this is (`crates/sidegrid-build/app.json`). A release build has the rescue page in itself: it is
//! there when nothing else is. A debug build reads it from the folder.
use sidegrid_build::{THIS, write_list};
use std::env;

/// Where `npm run build:rescue` puts it.
const PAGE: &str = "gen/rescue";

/// Tauri reads tauri.conf.json, and then what this variable has over it. Its own command line sets it too (`npm run app:build`), with the
/// same names: whatever comes from there stays.
const OVER: &str = "TAURI_CONFIG";

fn main() {
    let given = env::var(OVER).ok();
    let given = given.and_then(|given| serde_json::from_str(&given).ok());
    let mut config: serde_json::Value = given.unwrap_or_else(|| serde_json::json!({}));
    config["productName"] = THIS.name.into();
    config["mainBinaryName"] = THIS.program.into();
    config["identifier"] = THIS.folder.into();
    // For what looks at it while the app itself is compiled.
    println!("cargo:rustc-env={OVER}={config}");
    #[allow(unsafe_code)]
    // SAFETY: this program has one thread, and it is this one.
    unsafe {
        env::set_var(OVER, config.to_string());
    }
    if env::var("PROFILE").as_deref() == Ok("release") {
        write_list(PAGE, "rescue.rs");
    }
    tauri_build::build();
}
