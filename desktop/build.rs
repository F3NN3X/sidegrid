//! Gives the app the names of the build that this is (`crates/sidegrid-build/app.json`). A release build has the rescue page in itself: it is
//! there when nothing else is. A debug build reads it from the folder.
use sidegrid_build::THIS;
use std::path::Path;
use std::{env, fmt::Write, fs};

/// Where `npm run build:rescue` puts it.
const PAGE: &str = "gen/rescue";

fn list(folder: &Path, name: &str, code: &mut String) {
    let inside = fs::read_dir(folder).unwrap_or_else(|e| {
        let folder = folder.display();
        panic!("{folder}: {e}. Run npm run build before a release build.")
    });
    for entry in inside.flatten() {
        let path = entry.path();
        let name = format!("{name}{}", entry.file_name().to_string_lossy());
        if path.is_dir() {
            list(&path, &format!("{name}/"), code);
        } else {
            let _ = writeln!(code, "    ({name:?}, include_bytes!({path:?})),");
        }
    }
}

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
        let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap_or_default()).join(PAGE);
        println!("cargo:rerun-if-changed={}", folder.display());
        let mut code = String::from("&[\n");
        list(&folder, "", &mut code);
        code.push_str("]\n");
        let out = Path::new(&env::var("OUT_DIR").unwrap_or_default()).join("rescue.rs");
        if let Err(error) = fs::write(&out, code) {
            panic!("cannot write {}: {error}", out.display());
        }
    }
    tauri_build::build();
}
