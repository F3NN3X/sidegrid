//! Lists the built pages in `dist/`, so a release build has them in itself. A debug build reads them from the folder.
use std::path::{Path, PathBuf};
use std::{env, fmt::Write, fs};

fn list(folder: &Path, name: &str, code: &mut String) {
    let mut inside: Vec<_> = fs::read_dir(folder)
        .unwrap_or_else(|e| {
            panic!(
                "{}: {e}. Run npm run build before a release build.",
                folder.display()
            )
        })
        .flatten()
        .collect();
    inside.sort_by_key(|e| e.file_name());
    for entry in inside {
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
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("PROFILE").as_deref() != Ok("release") {
        return;
    }
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let dist = manifest.join("../../dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    let mut code = String::from("&[\n");
    list(&dist, "", &mut code);
    code.push_str("]\n");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap_or_default()).join("pages.rs");
    if let Err(error) = fs::write(&out, code) {
        panic!("cannot write {}: {error}", out.display());
    }
}
