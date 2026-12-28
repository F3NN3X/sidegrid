//! The screens a data folder can show, found by their names.
use crate::explain::suggest;
use crate::finding::{Level, Rule, Sink};
use crate::installed::{self, Use};
use crate::names::is_id;
use crate::package::{embedded_screens, entries, read_json};
use serde_json::Value;
use std::path::Path;

/// The screen with this name, held to the files of the data folder. `at` says where the name is written.
///
/// Gives its file when it is found. A package or a `mine/` that the folder doesn't have at all is a note, not an error: the
/// folder may be only the state of a PC, and then what lies in them is not there to be checked.
///
/// `own` is how bad it is when one of the user's own isn't there: they can delete it.
pub(super) fn find(
    root: &Path,
    name: &str,
    at: &str,
    own: Level,
    sink: &mut Sink,
) -> Option<Value> {
    let (package, part) = name.split_once('/')?;
    let fits = match package.split_once('.') {
        Some((publisher, short)) => is_id(publisher) && is_id(short),
        None => matches!(package, "sidegrid" | "mine"),
    };
    if !fits || !is_id(part) {
        // The schema says how a name is written.
        return None;
    }
    if package == "sidegrid" {
        let all: Vec<&str> = embedded_screens().keys().map(String::as_str).collect();
        let found = embedded_screens().get(part).cloned();
        if found.is_none() {
            missing((package, part), &all, at, Level::Error, sink);
        }
        return found;
    }
    // `mine/` and `packages/` are what the data folder has; the folder of one package is inside `packages/`.
    let (outer, folder) = if package == "mine" {
        (root.join("mine"), root.join("mine"))
    } else {
        (root.join("packages"), root.join("packages").join(package))
    };
    if !outer.is_dir() {
        sink.add(
            Level::Note,
            Rule::Names,
            at,
            format!(
                "{package} is not checked: this folder has no {}/ folder",
                if package == "mine" {
                    "mine"
                } else {
                    "packages"
                }
            ),
            "check the whole data folder to look into the screens it names",
        );
        return None;
    }
    let state = match package {
        "mine" => Use::Yes,
        _ => installed::state(root, package),
    };
    if state != Use::Yes {
        let (why, fix) = match state {
            Use::Changed => ("its files were changed", "look at it under Packages"),
            Use::Later => ("another program holds its files", "try again later"),
            Use::Pulled => ("Themely took it back", "look at it under Packages"),
            Use::Unvouched => (
                "Themely no longer verifies this package",
                "look at it under Packages",
            ),
            _ => ("it is not installed", "install it"),
        };
        sink.error(
            Rule::Names,
            at,
            format!("{package} can't be used: {why}"),
            format!("{fix}, or choose another screen"),
        );
        return None;
    }
    let screens = folder.join("screens");
    let file = screens.join(part).join("screen.json");
    if !crate::package::exact_file(
        root,
        &format!(
            "{}/screens/{part}/screen.json",
            if package == "mine" {
                "mine".to_string()
            } else {
                format!("packages/{package}")
            }
        ),
    ) {
        let all: Vec<String> = entries(&screens)
            .into_iter()
            .flatten()
            .filter(|e| e.folder && !e.link)
            .map(|e| e.name)
            .collect();
        let all: Vec<&str> = all.iter().map(String::as_str).collect();
        let level = if package == "mine" { own } else { Level::Error };
        missing((package, part), &all, at, level, sink);
        return None;
    }
    // What is wrong with the screen is said when it is checked, not here.
    read_json(&file, &mut Sink::new(""))
}

fn missing((package, part): (&str, &str), all: &[&str], at: &str, level: Level, sink: &mut Sink) {
    sink.add(
        level,
        Rule::Names,
        at,
        format!("{package} has no screen called \"{part}\""),
        suggest(part, all),
    );
}

/// The pages of a screen file.
pub(super) fn pages(screen: &Value) -> Vec<&str> {
    screen
        .get("pages")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|p| p.get("id")?.as_str())
        .collect()
}
