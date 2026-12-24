// Lists the built-in sources, widgets, themes and screens, so the checker can hold a package against what Sidegrid itself brings.
use std::fmt::Write;
use std::path::PathBuf;
use std::{env, fs};

/// The files of one kind under `builtin`, as a constant of (id, text) pairs.
fn list(code: &mut String, manifest: &std::path::Path, folder: &str, file: &str, constant: &str) {
    let dir = manifest.join("../../builtin").join(folder);
    println!("cargo:rerun-if-changed={}", dir.display());

    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join(file))
        .filter(|p| p.is_file())
        .collect();
    files.sort();

    let _ = writeln!(code, "pub const {constant}: &[(&str, &str)] = &[");
    for file in files {
        let path = file.canonicalize().unwrap_or_else(|_| file.clone());
        let id = file
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let _ = writeln!(
            code,
            "    ({id:?}, include_str!({:?})),",
            path.display().to_string()
        );
    }
    code.push_str("];\n");
}

/// The drawings of Classic, by their file names.
fn drawings(code: &mut String, manifest: &std::path::Path) {
    let dir = manifest.join("../../builtin/themes/classic/drawings");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    files.sort();
    let _ = writeln!(code, "pub const CLASSIC_DRAWINGS: &[(&str, &str)] = &[");
    for file in files {
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let path = file.canonicalize().unwrap_or(file).display().to_string();
        let _ = writeln!(code, "    ({name:?}, include_str!({path:?})),");
    }
    code.push_str("];\n");
}

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let mut code = String::new();
    list(
        &mut code,
        &manifest,
        "sources",
        "source.json",
        "BUILTIN_SOURCES",
    );
    list(
        &mut code,
        &manifest,
        "widgets",
        "widget.json",
        "BUILTIN_WIDGETS",
    );
    list(
        &mut code,
        &manifest,
        "themes",
        "theme.json",
        "BUILTIN_THEMES",
    );
    list(
        &mut code,
        &manifest,
        "screens",
        "screen.json",
        "BUILTIN_SCREENS",
    );
    drawings(&mut code, &manifest);
    let out = PathBuf::from(env::var("OUT_DIR").unwrap_or_default()).join("catalog.rs");
    if let Err(error) = fs::write(&out, code) {
        panic!("cannot write {}: {error}", out.display());
    }
}
