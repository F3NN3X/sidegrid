//! What the files of a data folder's `state/` say that the schema cannot: alerts, displays, connections, settings and the library.
mod address;
mod alerts;
mod connections;
mod displays;
mod scenes;
mod screens;
mod secret;
mod settings;

pub(crate) use alerts::with_screen;
pub use connections::{hide_secrets, keep_secrets};
pub(crate) use secret::{Sign, sign};

use crate::explain;
use crate::finding::{Finding, Report, Rule, Sink};
use crate::package::{embedded_catalog, embedded_known, entries, is_link, read_json};
use crate::screen::{Around, Scene};
use crate::used::Used;
use serde_json::Value;
use std::fs;
use std::path::Path;

/// The files that may be in `state/` and are checked, with the format each is held to.
const FILES: [(&str, &str); 7] = [
    ("alerts", "Alerts"),
    ("scenes", "Scenes"),
    ("displays", "Displays"),
    ("connections", "Connections"),
    ("settings", "Settings"),
    ("library", "Library"),
    ("sent", "Sent"),
];

/// What the checks of one file read around it: the data folder, and what an alert's names may stand for.
struct Ctx<'a> {
    root: &'a Path,
    scope: &'a crate::names::Scope<'a>,
    scene: &'a Scene<'a>,
}

/// The format of the file in `state/` with this name. Empty when no such file is checked.
pub(crate) fn title(name: &str) -> &'static str {
    FILES
        .iter()
        .find(|(file, _)| *file == name)
        .map_or("", |(_, title)| title)
}

/// Everything wrong with the files in `<root>/state/`. A file that is not there is not wrong: a new install has none.
pub fn check_state(root: &Path) -> Report {
    let mut findings: Vec<Finding> = Vec::new();
    for (name, title) in FILES {
        let path = root.join("state").join(format!("{name}.json"));
        let mut sink = Sink::new(format!("state/{name}.json"));
        match fs::symlink_metadata(&path) {
            Err(_) => continue,
            Ok(meta) if is_link(&meta) => {
                sink.error(
                    Rule::Inside,
                    "",
                    "link skipped. Use a regular file",
                    "put the real file here",
                );
            }
            Ok(_) => {
                if let Some(doc) = read_json(&path, &mut sink) {
                    explain::check_saved(title, &doc, &mut sink);
                    if !sink.capped {
                        check_one(root, name, &doc, &mut sink);
                    }
                }
            }
        }
        findings.extend(sink.findings);
    }
    findings.extend(unknown(root));
    Report {
        package: "state".to_string(),
        findings,
        access: Vec::new(),
        moves: false,
    }
}

/// What else is in state/ that is ours: a file that is named like one of these but is not, which nobody would read.
fn unknown(root: &Path) -> Vec<Finding> {
    // The files the app keeps there besides them.
    const OTHER: [&str; 2] = ["secrets", "installed"];
    let known: Vec<&str> = FILES.iter().map(|(n, _)| *n).chain(OTHER).collect();
    let mut sink = Sink::new("state");
    for entry in entries(&root.join("state")).into_iter().flatten() {
        let Some(stem) = entry.name.strip_suffix(".json").filter(|_| !entry.folder) else {
            continue;
        };
        if known.contains(&stem) {
            continue;
        }
        if let Some(near) = crate::names::nearest(stem, known.iter().copied()) {
            sink.warning(
                Rule::Names,
                &entry.name,
                format!(
                    "\"{}\" is not a file that is read here, and it looks like {near}.json",
                    entry.name
                ),
                format!("rename it {near}.json, or take it away"),
            );
        }
    }
    sink.findings
}

/// What the schema cannot say about one of these files, held to the data folder `root`.
pub(crate) fn check_one(root: &Path, name: &str, doc: &Value, sink: &mut Sink) {
    let around = Around {
        packages: vec![embedded_known()],
        own: "mine",
        in_package: false,
        needs: None,
        is_all: false,
    };
    let scene = Scene::new(&around, Vec::new());
    let scope = crate::names::Scope::new(embedded_catalog());
    let ctx = Ctx {
        root,
        scope: &scope,
        scene: &scene,
    };
    check_file(name, doc, &ctx, sink);
}

fn check_file(name: &str, doc: &Value, ctx: &Ctx<'_>, sink: &mut Sink) {
    match name {
        "alerts" => alerts::check(doc, ctx, &mut Used::default(), sink),
        "displays" => displays::check(doc, ctx, sink),
        "scenes" => {
            let scope = ctx.scope.of_scene();
            let ctx = Ctx {
                scope: &scope,
                ..*ctx
            };
            scenes::check(doc, &ctx, sink);
        }
        "connections" => connections::check(doc, ctx.root, sink),
        "library" => {
            let files = items(doc.get("files")).iter().enumerate();
            let ids = files.map(|(i, file)| (format!("files[{i}].id"), text(file, "id").into()));
            unique("file", &ids.collect::<Vec<_>>(), sink);
        }
        // Its format says all there is.
        "sent" => {}
        _ => settings::check(doc, ctx.root, sink),
    }
}

/// A name used twice among things that each need their own.
fn unique(noun: &str, found: &[(String, String)], sink: &mut Sink) {
    for (i, (at, id)) in found.iter().enumerate() {
        if let Some((first, _)) = found[..i].iter().find(|(_, other)| other == id) {
            sink.error(
                Rule::Names,
                at,
                format!("\"{id}\" is used twice among the {noun}s, first at {first}"),
                format!("give each {noun} its own id"),
            );
        }
    }
}

/// The same entry twice in a list that is a set: it does nothing the first did not.
fn repeats(noun: &str, list: &[(String, String)], sink: &mut Sink) {
    for (i, (at, word)) in list.iter().enumerate() {
        if let Some((first, _)) = list[..i].iter().find(|(_, other)| other == word) {
            sink.warning(
                Rule::Meaning,
                at,
                format!("\"{word}\" is in the {noun} twice, first at {first}"),
                "remove the duplicate",
            );
        }
    }
}

fn items(value: Option<&Value>) -> &[Value] {
    value.and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn text<'v>(value: &'v Value, key: &str) -> &'v str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}
