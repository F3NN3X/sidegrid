// Lists the built-in sources, so the checker can hold a widget against the values Sidegrid itself brings.
use std::fmt::Write;
use std::path::PathBuf;
use std::{env, fs};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let sources = manifest.join("../../builtin/sources");
    println!("cargo:rerun-if-changed={}", sources.display());

    let mut files: Vec<PathBuf> = fs::read_dir(&sources)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join("source.json"))
        .filter(|p| p.is_file())
        .collect();
    files.sort();

    let mut code = String::from("pub const BUILTIN_SOURCES: &[(&str, &str)] = &[\n");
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
    let out = PathBuf::from(env::var("OUT_DIR").unwrap_or_default()).join("catalog.rs");
    if let Err(error) = fs::write(&out, code) {
        panic!("cannot write {}: {error}", out.display());
    }
}
