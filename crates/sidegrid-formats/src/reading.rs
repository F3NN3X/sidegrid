//! What a packed package is, for who has to know that without running any of it: Themely, before it signs one.
use crate::access::Access;
use crate::finding::{Finding, Level, Report, Sink};
use crate::pack::unpack_file;
use crate::package::{Setup, check_with, entries, read_json};
use crate::plugin_run;
use serde::Serialize;
use serde_json::Value;
use sidegrid_scripts::clean;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

/// This rises when a rule is added or changed, so that it can be told by which ones a package was checked.
const CHECKS: u32 = 1;
/// Checking a file nobody knows yet takes no longer.
const LONGEST: Duration = Duration::from_secs(30);

/// The same file gives the same one on every system. What could not be read is null.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reading {
    pub checks_version: u32,
    pub id: Option<String>,
    pub title: Option<String>,
    pub version: Option<String>,
    pub needs: Needs,
    /// What lies in it: `plugin`, `widgets`, `themes`, `screens`.
    pub kinds: Vec<&'static str>,
    /// Whether a theme in it has something that moves.
    pub moves: bool,
    /// What it may do. Null when there are errors: what could not be read could not be counted.
    pub may: Option<Vec<Access>>,
    /// The number the app holds the unpacked folder against.
    pub digest: Option<String>,
    /// The scripts in it. None of them was run, so nothing is said of what they do.
    pub not_run: Vec<String>,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Needs {
    pub sidegrid: Option<String>,
    pub packages: BTreeMap<String, String>,
}

/// Reads a packed package: everything the checker can say of it without running a script. Its findings name the files from the
/// package's folder down.
pub fn read_file(file: &Path) -> Reading {
    let unpacked = match unpack_file(file) {
        Ok(unpacked) => unpacked,
        Err(refused) => return Reading::new(refused),
    };
    let root = unpacked.path();
    let mut report = check_with(root, &[], &[], &Setup::reading().within(LONGEST));
    let kinds = kinds(root);
    if kinds.contains(&"plugin") {
        report.findings.extend(plugin_run::look(root).findings);
    }
    // What is wrong with it is in the report already.
    let manifest = read_json(&root.join("sidegrid.json"), &mut Sink::new("")).unwrap_or_default();
    let text = |at: &str| manifest.pointer(at).and_then(Value::as_str).map(clean);
    let packages = manifest
        .pointer("/needs/packages")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(id, version)| Some((clean(id), clean(version.as_str()?))))
        .collect();
    let mut not_run = Vec::new();
    scripts(root, "", &mut not_run);
    Reading {
        id: root.file_name().map(|n| n.to_string_lossy().to_string()),
        title: text("/title"),
        version: text("/version"),
        needs: Needs {
            sidegrid: text("/needs/sidegrid"),
            packages,
        },
        kinds,
        digest: Some(unpacked.digest().to_string()),
        not_run,
        ..Reading::new(report)
    }
}

impl Reading {
    /// What a report says by itself.
    fn new(report: Report) -> Self {
        let has_errors = report.errors() > 0;
        // An id stays as it is, since it is compared. The rest is read by people.
        let may = report.access.into_iter().map(|one| Access {
            title: clean(&one.title),
            detail: clean(&one.detail),
            ..one
        });
        Self {
            checks_version: CHECKS,
            id: None,
            title: None,
            version: None,
            needs: Needs::default(),
            kinds: Vec::new(),
            moves: report.moves,
            may: (!has_errors).then(|| may.collect()),
            digest: None,
            not_run: Vec::new(),
            findings: report.findings,
        }
    }

    /// The same for a person.
    pub fn to_text(&self) -> String {
        let report = Report {
            package: self.id.clone().unwrap_or("the file".to_string()),
            findings: self.findings.clone(),
            access: self.may.clone().unwrap_or_default(),
            moves: self.moves,
        };
        let scripts = if self.not_run.is_empty() {
            "It has no scripts.".to_string()
        } else {
            format!("Its scripts were not run: {}", self.not_run.join(", "))
        };
        format!("{}{scripts}\n", report.to_text())
    }

    pub fn count(&self, level: Level) -> usize {
        self.findings.iter().filter(|f| f.level == level).count()
    }
}

fn kinds(root: &Path) -> Vec<&'static str> {
    let holds = |kind: &str| {
        let inside = entries(&root.join(kind)).unwrap_or_default();
        inside.iter().any(|e| e.folder || kind == "plugin")
    };
    ["plugin", "widgets", "themes", "screens"]
        .into_iter()
        .filter(|kind| holds(kind))
        .collect()
}

/// Every script in it, by its name from the package's folder down. No folder in an unpacked package is a link.
fn scripts(folder: &Path, within: &str, found: &mut Vec<String>) {
    for entry in entries(folder).unwrap_or_default() {
        let name = format!("{within}{}", entry.name);
        if entry.folder {
            scripts(&entry.path, &format!("{name}/"), found);
        } else if name.ends_with(".js") {
            found.push(name);
        }
    }
}
