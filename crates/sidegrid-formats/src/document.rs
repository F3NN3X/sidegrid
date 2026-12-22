//! One file of a data folder, checked before it is written: what is held against it is what lies in the folder now.
use crate::finding::{Finding, Rule, Sink};
use crate::known::{Known, plugin_of};
use crate::package::{embedded_catalog, embedded_known};
use crate::screen::{self, Around};
use crate::used::Used;
use crate::{changes, explain, names, state, theme, widget};
use serde_json::Value;
use std::path::Path;

/// Which file of a data folder a document is meant to be. The user's own things are named by their id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place<'a> {
    /// `state/<name>.json`: alerts, displays, connections, settings or library.
    State(&'a str),
    Screen(&'a str),
    Widget(&'a str),
    Theme(&'a str),
    /// What the user changed in a theme: its package, and its id there.
    Changes(&'a str, &'a str),
}

impl Place<'_> {
    /// Where the file lies, from the data folder down.
    pub fn file(&self) -> String {
        match self {
            Self::State(name) => format!("state/{name}.json"),
            Self::Screen(id) => format!("mine/screens/{id}/screen.json"),
            Self::Widget(id) => format!("mine/widgets/{id}/widget.json"),
            Self::Theme(id) => format!("mine/themes/{id}/theme.json"),
            Self::Changes(package, theme) => format!("mine/changes/{package}/{theme}.json"),
        }
    }

    /// The format it is held to.
    pub fn title(&self) -> &'static str {
        match self {
            Self::State(name) => state::title(name),
            Self::Screen(_) => "Screen",
            Self::Widget(_) => "Widget",
            Self::Theme(_) => "Theme",
            Self::Changes(..) => "ThemeChanges",
        }
    }
}

/// Everything wrong with this document, were it written to its place in the data folder `root`. What is found about the
/// connections, the settings or anything that looks like a secret says where it is and which rule it breaks, and never what it holds.
pub fn check_document(root: &Path, place: Place<'_>, doc: &Value) -> Vec<Finding> {
    let private = matches!(place, Place::State("connections" | "settings"));
    let mut findings = check(root, place, doc);
    for finding in &mut findings {
        let name = finding.at.rsplit('.').next().unwrap_or_default();
        if private || state::sign(name) != state::Sign::No {
            finding.problem = broken(finding.rule).to_string();
            finding.fix = String::new();
        }
    }
    findings
}

/// A key that this text has twice in one place: a document that was read has only one of them left.
pub fn written_twice(text: &str) -> Option<Finding> {
    let (place, problem, fix) = crate::dups::said(text)?;
    let mut sink = Sink::new(String::new());
    sink.error(Rule::Format, &place, problem, fix);
    sink.findings.pop()
}

/// What a rule asks, for where what breaks it is not shown.
fn broken(rule: Rule) -> &'static str {
    match rule {
        Rule::Format => "this is not written the way the format asks",
        Rule::Names => "this names something that isn't there, or that is there twice",
        Rule::Inside => "this is in a place where it can't be",
        Rule::Roles => "this is not one of the colours",
        Rule::Meaning => "this is written right and can't be used like this",
        Rule::Complete => "something that is needed isn't there",
        Rule::Credit => "this needs its credit",
        Rule::Readable => "this can't be read well where it lies",
        Rule::Flash => "this flashes more than it may",
        Rule::Visible => "something that has to be seen is out of sight",
        Rule::Fast => "this is too much, or too large, to be fast",
        Rule::Stop => "a script broke or ran too long",
    }
}

fn check(root: &Path, place: Place<'_>, doc: &Value) -> Vec<Finding> {
    let mut sink = Sink::new(place.file());
    explain::check(place.title(), doc, &mut sink);
    if sink.capped {
        return sink.findings;
    }
    if let Place::State(name) = place {
        state::check_one(root, name, doc, &mut sink);
        return sink.findings;
    }
    let mine = Known::read(&root.join("mine"), "mine");
    if let Place::Changes(package, theme) = place {
        changes::lies(doc, package, theme, &mut sink);
        let installed = Known::installed(root);
        let known = installed.iter().chain([&mine, embedded_known()]);
        let theme = known
            .filter(|k| k.id == package)
            .find_map(|k| k.themes.get(theme));
        if let Some(theme) = theme {
            changes::waits(doc, theme, &mut sink);
        }
        return sink.findings;
    }
    let file = root.join(place.file());
    let dir = file.parent().unwrap_or(root);
    let scope = names::Scope::new(embedded_catalog());
    let mut used = Used::default();
    let mut packages = vec![&mine, embedded_known()];
    match place {
        Place::Widget(_) => {
            let package = plugin_of(doc);
            let found = package.and_then(|of| Known::installed_of(root, |id| id == of).pop());
            let found = found.filter(|known| known.plugin.is_some());
            let scope = match (&found, package) {
                (Some(known), _) => names::Scope::new(known.whole()),
                (None, Some(package)) => scope.without(package),
                (None, None) => scope,
            };
            widget::check(doc, dir, &scope, false, &mut used, &mut sink);
        }
        Place::Theme(_) => theme::check(doc, dir, None, &packages, &mut sink),
        _ => {
            let installed = Known::installed(root);
            packages.extend(&installed);
            let around = Around {
                packages,
                own: "mine",
                in_package: false,
                needs: None,
                is_all: false,
            };
            screen::check(doc, dir, &scope, &around, &mut used, &mut sink);
        }
    }
    sink.findings
}
