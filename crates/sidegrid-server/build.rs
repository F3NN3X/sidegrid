//! Lists the built pages in `dist/`, so a release build has them in itself. A debug build reads them from the folder. The files of the
//! built-in themes are in both.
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
    write_list("../../builtin/themes", "themes.rs");
    if env::var("PROFILE").as_deref() != Ok("release") {
        return;
    }
    write_list("../../dist", "pages.rs");
}

/// Every file in a folder, with its bytes, as a list in a file of the build.
fn write_list(folder: &str, file: &str) {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let folder = manifest.join(folder);
    println!("cargo:rerun-if-changed={}", folder.display());
    let mut code = String::from("&[\n");
    list(&folder, "", &mut code);
    code.push_str("]\n");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap_or_default()).join(file);
    if let Err(error) = fs::write(&out, code) {
        panic!("cannot write {}: {error}", out.display());
    }
}
