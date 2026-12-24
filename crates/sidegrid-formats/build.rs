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

/// Every file of the built-in themes, as `<theme>/<file>`, with its bytes.
fn theme_files(code: &mut String, manifest: &std::path::Path) {
    fn walk(folder: &std::path::Path, name: &str, code: &mut String) {
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        let mut inside: Vec<_> = entries.collect();
        inside.sort_by_key(|e| e.file_name());
        for entry in inside {
            let path = entry.path();
            let name = format!("{name}{}", entry.file_name().to_string_lossy());
            if path.is_dir() {
                walk(&path, &format!("{name}/"), code);
            } else {
                let path = path.canonicalize().unwrap_or(path).display().to_string();
                let _ = writeln!(code, "    ({name:?}, include_bytes!({path:?})),");
            }
        }
    }
    let dir = manifest.join("../../builtin/themes");
    println!("cargo:rerun-if-changed={}", dir.display());
    let _ = writeln!(code, "pub const BUILTIN_THEME_FILES: &[(&str, &[u8])] = &[");
    walk(&dir, "", code);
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
    theme_files(&mut code, &manifest);
    let out = PathBuf::from(env::var("OUT_DIR").unwrap_or_default()).join("catalog.rs");
    if let Err(error) = fs::write(&out, code) {
        panic!("cannot write {}: {error}", out.display());
    }
}
