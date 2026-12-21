//! Walks a package folder: what is in it, where, and what each file says.
use crate::explain;
use crate::finding::{Finding, Report, Rule, Sink};
use crate::names::{Catalog, Scope};
use crate::{source, theme, widget};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/catalog.rs"));
}

/// Files bigger than this are not read.
const LARGEST_FILE: u64 = 4 * 1024 * 1024;
/// Folders deeper than this are not looked into.
const DEEPEST: usize = 16;

const TOP_FILES: [&str; 5] = [
    "sidegrid.json",
    "README.md",
    "LICENSE",
    "icon.svg",
    "preview.png",
];
const TOP_FOLDERS: [&str; 4] = ["plugin", "widgets", "themes", "screens"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Root {
    Builtin,
    Mine,
    Package,
}

/// An item of a package: where it lies, the file that defines it, what else may lie beside the file.
struct Kind {
    folder: &'static str,
    file: &'static str,
    title: &'static str,
    beside: &'static [&'static str],
}

const WIDGETS: Kind = Kind {
    folder: "widgets",
    file: "widget.json",
    title: "Widget",
    beside: &["view.js", "files"],
};
const THEMES: Kind = Kind {
    folder: "themes",
    file: "theme.json",
    title: "Theme",
    beside: &["fonts", "icons", "images", "drawings", "effects"],
};
const SOURCES: Kind = Kind {
    folder: "sources",
    file: "source.json",
    title: "Source",
    beside: &[],
};

/// Everything wrong with the package in this folder. Never fails: a folder it can't read is a finding too.
pub fn check_package(root: &Path) -> Report {
    let name = folder_name(root);
    let kind = match name.as_str() {
        "builtin" => Root::Builtin,
        "mine" => Root::Mine,
        _ => Root::Package,
    };
    let package = match kind {
        Root::Builtin => "sidegrid".to_string(),
        Root::Mine => "mine".to_string(),
        Root::Package => name.clone(),
    };
    let mut run = Run {
        root,
        findings: Vec::new(),
    };
    run.package(kind, &name);
    Report {
        package,
        findings: run.findings,
    }
}

fn folder_name(root: &Path) -> String {
    let full = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    full.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

struct Entry {
    name: String,
    path: PathBuf,
    folder: bool,
    link: bool,
}

fn is_link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // A junction is a reparse point that is not a symlink to Rust's eyes on every version.
        if meta.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    meta.file_type().is_symlink()
}

fn entries(dir: &Path) -> Result<Vec<Entry>, String> {
    let mut found: Vec<Entry> = fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter_map(|e| {
            let meta = fs::symlink_metadata(e.path()).ok()?;
            Some(Entry {
                name: e.file_name().to_string_lossy().to_string(),
                path: e.path(),
                folder: meta.is_dir(),
                link: is_link(&meta),
            })
        })
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(found)
}

struct Run<'a> {
    root: &'a Path,
    findings: Vec<Finding>,
}

impl Run<'_> {
    fn relative(&self, path: &Path) -> String {
        path.strip_prefix(self.root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    }

    fn sink(&self, path: &Path) -> Sink {
        Sink::new(self.relative(path))
    }

    fn take(&mut self, sink: Sink) {
        self.findings.extend(sink.findings);
    }

    fn package(&mut self, kind: Root, name: &str) {
        let mut folder = Sink::new(".");
        if kind == Root::Package {
            check_id(name, &mut folder);
        }
        let top = match entries(self.root) {
            Ok(top) => top,
            Err(why) => {
                folder.error(
                    Rule::Inside,
                    "",
                    format!("the folder cannot be read: {why}"),
                    "check that it exists and can be opened",
                );
                self.take(folder);
                return;
            }
        };
        self.take(folder);

        let manifest = self.root.join("sidegrid.json");
        let mut credited = None;
        let has_manifest = top.iter().any(|e| e.name == "sidegrid.json");
        match (kind, has_manifest) {
            (Root::Package, false) => {
                let mut sink = Sink::new("sidegrid.json");
                sink.error(
                    Rule::Complete,
                    "",
                    "the package has no sidegrid.json",
                    "add it: who made the package, its version and its licence",
                );
                self.take(sink);
            }
            (Root::Package, true) => {
                let mut sink = self.sink(&manifest);
                if let Some(doc) = read_json(&manifest, &mut sink) {
                    explain::check("Package", &doc, &mut sink);
                    credited = Some(
                        doc.get("credits")
                            .and_then(Value::as_array)
                            .is_some_and(|c| !c.is_empty()),
                    );
                }
                self.take(sink);
            }
            (_, true) => {
                let mut sink = Sink::new("sidegrid.json");
                sink.error(
                    Rule::Inside,
                    "",
                    format!("{name} is not a package of its own and has no sidegrid.json"),
                    "remove it",
                );
                self.take(sink);
            }
            (_, false) => {}
        }

        for entry in &top {
            let known = if entry.folder {
                TOP_FOLDERS.contains(&entry.name.as_str())
                    || entry.name == "dev"
                    || (kind == Root::Builtin && entry.name == "sources")
            } else {
                TOP_FILES.contains(&entry.name.as_str())
            };
            if entry.link {
                self.link(entry);
            } else if !known {
                let mut sink = Sink::new(&entry.name);
                sink.warning(
                    Rule::Inside,
                    "",
                    format!("\"{}\" is not part of a package", entry.name),
                    "remove it, or put it in dev/",
                );
                self.take(sink);
            }
        }

        // Checking builtin itself, its own sources are the catalog; anywhere else it is the ones built into the binary.
        let own;
        let catalog = if kind == Root::Builtin {
            own = Catalog::from_sources(
                &self.items(&top, &SOURCES, &mut |_, doc, sink| source::check(doc, sink)),
            );
            &own
        } else {
            embedded_catalog()
        };
        let scope = Scope::new(catalog);
        self.items(&top, &WIDGETS, &mut |_, doc, sink| {
            widget::check(doc, &scope, sink)
        });
        self.items(&top, &THEMES, &mut |dir, doc, sink| {
            theme::check(doc, dir, credited, sink)
        });

        for entry in top
            .iter()
            .filter(|e| e.folder && !e.link && e.name != "dev")
        {
            self.no_css(&entry.path, 0);
        }
    }

    fn link(&mut self, entry: &Entry) {
        let mut sink = self.sink(&entry.path);
        sink.warning(
            Rule::Inside,
            "",
            format!("\"{}\" is a link, which is not followed", entry.name),
            "put the real files here",
        );
        self.take(sink);
    }

    /// Each item of a kind: its file read, checked against the schema and then by `check`. Gives back the files that read.
    fn items(
        &mut self,
        top: &[Entry],
        kind: &Kind,
        check: &mut dyn FnMut(&Path, &Value, &mut Sink),
    ) -> Vec<Value> {
        let mut kept = Vec::new();
        let Some(folder) = top
            .iter()
            .find(|e| e.name == kind.folder && e.folder && !e.link)
        else {
            return kept;
        };
        let Ok(items) = entries(&folder.path) else {
            return kept;
        };
        for item in items {
            if item.link {
                self.link(&item);
                continue;
            }
            if !item.folder {
                let mut sink = self.sink(&item.path);
                sink.warning(
                    Rule::Inside,
                    "",
                    format!("\"{}\" is not an item: each one is a folder", item.name),
                    "put it in a folder of its own",
                );
                self.take(sink);
                continue;
            }
            let mut sink = self.sink(&item.path);
            check_id(&item.name, &mut sink);
            self.take(sink);

            let Ok(inside) = entries(&item.path) else {
                continue;
            };
            for other in inside.iter().filter(|e| e.name != kind.file) {
                if other.link {
                    self.link(other);
                } else if !kind.beside.contains(&other.name.as_str()) {
                    let mut sink = self.sink(&other.path);
                    sink.warning(
                        Rule::Inside,
                        "",
                        format!(
                            "\"{}\" is not part of a {}",
                            other.name,
                            kind.title.to_lowercase()
                        ),
                        "remove it",
                    );
                    self.take(sink);
                }
            }
            let file = item.path.join(kind.file);
            match inside.iter().find(|e| e.name == kind.file) {
                Some(found) if !found.folder && !found.link => {
                    let mut sink = self.sink(&file);
                    if let Some(doc) = read_json(&file, &mut sink) {
                        explain::check(kind.title, &doc, &mut sink);
                        check(&item.path, &doc, &mut sink);
                        kept.push(doc);
                    }
                    self.take(sink);
                }
                Some(found) if found.link => self.link(found),
                _ => {
                    let mut sink = Sink::new(self.relative(&file));
                    sink.error(
                        Rule::Complete,
                        "",
                        format!("\"{}\" has no {}", item.name, kind.file),
                        format!("add {}", kind.file),
                    );
                    self.take(sink);
                }
            }
        }
        kept
    }

    /// A package describes looks in theme.json, so a stylesheet is never right.
    fn no_css(&mut self, dir: &Path, depth: usize) {
        if depth > DEEPEST {
            return;
        }
        let Ok(found) = entries(dir) else { return };
        for entry in found.into_iter().filter(|e| !e.link) {
            if entry.folder {
                self.no_css(&entry.path, depth + 1);
            } else if entry.name.to_ascii_lowercase().ends_with(".css") {
                let mut sink = self.sink(&entry.path);
                sink.error(
                    Rule::Format,
                    "",
                    "a package has no CSS",
                    "describe the look in theme.json instead",
                );
                self.take(sink);
            }
        }
    }
}

/// `publisher.name` for a package, one lowercase name for an item.
fn check_id(name: &str, sink: &mut Sink) {
    let segment = |s: &str| {
        !s.is_empty()
            && s.len() <= 48
            && s.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    };
    let parts: Vec<&str> = name.split('.').collect();
    let is_package = sink.file == ".";
    let fits = if is_package {
        parts.len() == 2 && parts.iter().all(|p| segment(p))
    } else {
        parts.len() == 1 && segment(name)
    };
    if !fits {
        let (shape, fix) = if is_package {
            (
                "publisher.name, in small letters, digits and dashes",
                "rename the folder, for example f3nn3x.proxmox",
            )
        } else {
            (
                "small letters, digits and dashes, at most 48",
                "rename the folder",
            )
        };
        sink.error(
            Rule::Names,
            "",
            format!("\"{name}\" is not a name: it has to be {shape}"),
            fix,
        );
    } else if is_package && matches!(parts[0], "sidegrid" | "mine") {
        sink.error(
            Rule::Names,
            "",
            format!(
                "\"{}\" is reserved: it is Sidegrid's and the user's own",
                parts[0]
            ),
            "use your own name as publisher",
        );
    }
}

/// The file's text as JSON, or a finding that says where it breaks.
fn read_json(path: &Path, sink: &mut Sink) -> Option<Value> {
    let too_big = fs::metadata(path)
        .map(|m| m.len() > LARGEST_FILE)
        .unwrap_or(false);
    if too_big {
        sink.error(
            Rule::Format,
            "",
            "the file is larger than 4 MB",
            "split it up",
        );
        return None;
    }
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(why) => {
            sink.error(
                Rule::Inside,
                "",
                format!("the file cannot be read: {why}"),
                "",
            );
            return None;
        }
    };
    let Ok(text) = String::from_utf8(bytes) else {
        sink.error(
            Rule::Format,
            "",
            "the file is not text in UTF-8",
            "save it as UTF-8",
        );
        return None;
    };
    match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
        Ok(doc) => Some(doc),
        Err(e) => {
            let said = e.to_string();
            let said = said.split(" at line ").next().unwrap_or(&said);
            sink.error(
                Rule::Format,
                "",
                format!(
                    "this is not valid JSON, at line {}, column {}: {said}",
                    e.line(),
                    e.column()
                ),
                "fix it where it says; a missing or extra comma is the usual cause",
            );
            None
        }
    }
}

fn embedded_catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let parsed: Vec<Value> = embedded::BUILTIN_SOURCES
            .iter()
            .filter_map(|s| serde_json::from_str(s).ok())
            .collect();
        Catalog::from_sources(&parsed)
    })
}
