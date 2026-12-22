//! A release build has the rescue page in itself: it is there when nothing else is. A debug build reads it from the folder.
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

fn main() {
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
