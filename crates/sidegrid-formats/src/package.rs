//! Walks a package folder: what is in it, where, and what each file says.
use crate::access::Access;
use crate::bundle;
use crate::explain;
use crate::finding::{Finding, Level, Report, Rule, Sink};
use crate::known::{Known, plugin_of};
use crate::later::{COOKIES_SINCE, EARLIER_SINCE, LIVE_SINCE, SNMP_SINCE, came_with, has_to_need};
use crate::limit;
use crate::names::{Catalog, PLUGIN, Scope, device, is_id, reserved};
use crate::screen::{self, Around};
use crate::used::Used;
use crate::worn::builtin_files;
use crate::{changes, piece, plugin, plugin_run, source, theme, theme_files, widget};
use serde_json::Value;
use sidegrid_scripts::Helper;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/catalog.rs"));
}

/// Every file of the themes that come with Sidegrid, as `<theme>/<file>`.
pub(crate) const BUILTIN_THEME_FILES: &[(&str, &[u8])] = embedded::BUILTIN_THEME_FILES;

/// Whether this is the drawing of this name that Classic has, whichever way its lines end.
pub(crate) fn is_classics(name: &str, text: &str) -> bool {
    builtin_files("classic")
        .find(|(file, _)| file.strip_prefix("drawings/") == Some(name))
        .and_then(|(_, own)| std::str::from_utf8(own).ok())
        .is_some_and(|own| own.lines().eq(text.lines()))
}

/// Files bigger than this are not read.
const LARGEST_FILE: u64 = 4 * 1024 * 1024;
/// Folders nested deeper than this are an error.
pub(crate) const DEEPEST: usize = 8;
/// A package has no more folders than this.
pub(crate) const MOST_FOLDERS: usize = 500;
/// A file larger than this is an error, whatever it is.
pub const LARGEST_ANY: u64 = 20_000_000;

const TOP_FILES: [&str; 5] = [
    "sidegrid.json",
    "README.md",
    "LICENSE",
    "icon.svg",
    "preview.png",
];
/// What may lie in a package's folder for whoever writes it, and is not part of the package: it is not packed.
pub(crate) const WRITER_FILES: [&str; 1] = ["AGENTS.md"];
const TOP_FOLDERS: [&str; 4] = ["plugin", "widgets", "themes", "screens"];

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
/// The shared parts of the user's own. A package has none.
const PIECES: Kind = Kind {
    folder: "pieces",
    file: "piece.json",
    title: "Piece",
    beside: &[],
};
const THEMES: Kind = Kind {
    folder: "themes",
    file: "theme.json",
    title: "Theme",
    beside: &["fonts", "icons", "images", "drawings", "effects"],
};
const SCREENS: Kind = Kind {
    folder: "screens",
    file: "screen.json",
    title: "Screen",
    beside: &["files"],
};
const SOURCES: Kind = Kind {
    folder: "sources",
    file: "source.json",
    title: "Source",
    beside: &[],
};

/// The extensions a file may have in each folder a part holds, apart from its own file: anything else is not part of a package.
fn extensions(folder: &str) -> &'static [&'static str] {
    match folder {
        "files" | "images" => &["webp", "png", "jpg", "jpeg", "svg", "mp4", "webm"],
        "fonts" => &["woff2", "txt"],
        "drawings" | "icons" => &["svg"],
        "effects" => &["js"],
        _ => &[],
    }
}

fn kind_of(folder: &str) -> Option<&'static Kind> {
    [&WIDGETS, &THEMES, &SCREENS]
        .into_iter()
        .find(|k| k.folder == folder)
}

/// Whether a file at this place, given by the names from the package's folder down and spelled exactly, is part of a package.
/// What is not (`dev/`, hidden files, a file with an extension its folder doesn't take, anything the format has no place for)
/// is not packed, and an archive that has it is refused.
pub fn belongs(parts: &[&str]) -> bool {
    if parts.iter().any(|p| p.starts_with('.')) {
        return false;
    }
    match parts {
        [file] => TOP_FILES.contains(file) || is_notice(file),
        ["plugin", file] => matches!(*file, "plugin.json" | "plugin.js"),
        [folder, _item, rest @ ..] if !rest.is_empty() => {
            let Some(kind) = kind_of(folder) else {
                return false;
            };
            match rest {
                [file] if *file == kind.file => true,
                [file] if kind.beside.contains(file) => *file == "view.js",
                [first, .., file] if kind.beside.contains(first) => {
                    let extension = file.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
                    extension.is_some_and(|e| extensions(first).contains(&e.as_str()))
                }
                _ => false,
            }
        }
        _ => false,
    }
}

/// Whether a folder at this place may be in a package, even with nothing in it.
pub(crate) fn belongs_folder(parts: &[&str]) -> bool {
    if parts.iter().any(|p| p.starts_with('.')) {
        return false;
    }
    match parts {
        [] => true,
        [folder] => TOP_FOLDERS.contains(folder),
        ["plugin", ..] => false,
        [folder, _item] => kind_of(folder).is_some(),
        [folder, _item, first, ..] => kind_of(folder).is_some_and(|k| k.beside.contains(first)),
    }
}

/// Whether `name` is one of the `known` names spelled with other letter case: Windows opens the one as the other.
fn twin(name: &str, known: &[&str]) -> bool {
    known
        .iter()
        .any(|k| *k != name && k.eq_ignore_ascii_case(name))
}

/// Whether `rel` (names joined with /) is there below `base`, as the listings of the folders say it, spelled exactly: a path
/// that Windows would open in spite of its letter case does not count. The last name is a file, and the others folders.
pub(crate) fn exact_file(base: &Path, rel: &str) -> bool {
    exact(base, rel, false)
}

/// The same for a folder.
pub(crate) fn exact_folder(base: &Path, rel: &str) -> bool {
    exact(base, rel, true)
}

fn exact(base: &Path, rel: &str, folder: bool) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    let mut dir = base.to_path_buf();
    for (i, part) in parts.iter().enumerate() {
        let wanted = folder || i + 1 < parts.len();
        let Ok(all) = entries(&dir) else {
            return false;
        };
        let Some(found) = all
            .into_iter()
            .find(|e| e.name == *part && !e.link && e.folder == wanted)
        else {
            return false;
        };
        dir = found.path;
    }
    true
}

/// Which folder this is, as the caller says. A folder is the user's own, or Sidegrid's, only when the caller says so: its name
/// is what anyone can choose, so it says nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Folder {
    /// A package someone else made.
    Package,
    /// The user's own: no access list, as nothing in it came from anyone else.
    Mine,
    /// Sidegrid's own files.
    Builtin,
}

/// What the caller decides about a check.
#[derive(Debug, Clone)]
pub struct Setup {
    /// How a plugin's script is run: in a helper process, which the caller says how to start.
    pub helper: Helper,
    pub folder: Folder,
    /// Whether the scripts are run: a plugin's on its saved answers, and an effect's. Off, only what can be read from the files is checked.
    pub answers: bool,
    /// How long it may take, for a package that nobody knows yet. One that takes longer is refused.
    pub within: Option<Duration>,
}

impl Setup {
    pub fn new(helper: Helper) -> Self {
        Self {
            helper,
            folder: Folder::Package,
            answers: true,
            within: None,
        }
    }

    /// For who must never run anything of a package: no script is run, and the helper that could is not named.
    pub fn reading() -> Self {
        Self::new(Helper::new("", "", [""; 0])).answers(false)
    }

    pub fn folder(mut self, folder: Folder) -> Self {
        self.folder = folder;
        self
    }

    pub fn answers(mut self, answers: bool) -> Self {
        self.answers = answers;
        self
    }

    pub fn within(mut self, within: Duration) -> Self {
        self.within = Some(within);
        self
    }

    /// The folder the way the command line decides it: by the folder's own name.
    pub fn folder_named(self, root: &Path) -> Self {
        let folder = match folder_name(root).as_str() {
            "builtin" => Folder::Builtin,
            "mine" => Folder::Mine,
            _ => Folder::Package,
        };
        self.folder(folder)
    }
}

/// Everything wrong with the package in this folder. Never fails: a folder it can't read is a finding too.
pub fn check_package(root: &Path, setup: &Setup) -> Report {
    check_package_with(root, &[], setup)
}

/// The same, with more sources than Sidegrid brings, each named as its folder is: a package under test has no others.
pub fn check_package_with(root: &Path, extra: &[(&str, Value)], setup: &Setup) -> Report {
    check_with(root, extra, &[], setup)
}

/// The same, with other packages given too: what a screen names in them is checked, and what it names in any other is not.
pub fn check_with(root: &Path, extra: &[(&str, Value)], given: &[Known], setup: &Setup) -> Report {
    let name = folder_name(root);
    let kind = setup.folder;
    let package = match kind {
        Folder::Builtin => "sidegrid".to_string(),
        Folder::Mine => "mine".to_string(),
        Folder::Package => name.clone(),
    };
    let mut run = Run {
        root,
        extra,
        setup,
        given,
        findings: Vec::new(),
        plugin_doc: None,
        manifest: Value::Null,
        access: Vec::new(),
        moves: false,
    };
    let ((), in_time) = limit::within(setup.within, || run.package(kind, &name));
    if !in_time {
        // What wasn't looked at can hold anything.
        run.access.clear();
        let seconds = setup.within.unwrap_or_default().as_secs();
        let mut sink = Sink::new(".");
        sink.error(
            Rule::Stop,
            "",
            format!("checking it took longer than {seconds} seconds, so it was stopped"),
            "make it smaller",
        );
        run.take(sink);
    }
    Report {
        package,
        findings: run.findings,
        access: run.access,
        moves: run.moves,
    }
}

/// What a package may do, worked out from its files and from what the checker resolves in them.
///
/// A package with errors in it has no list that can be trusted, as what the checker could not read, it could not count. So
/// then what comes back is what it found, and a caller can't take an empty list for "asks for nothing".
pub fn access(root: &Path, setup: &Setup) -> Result<Vec<Access>, Vec<Finding>> {
    let setup = setup.clone().answers(false);
    let report = check_package(root, &setup);
    if report.errors() > 0 {
        let errors = report.findings.into_iter();
        return Err(errors.filter(|f| f.level == Level::Error).collect());
    }
    Ok(report.access)
}

/// The values and commands of a plugin as a source: each name has the source's in front, which no name a person writes can reach.
pub(crate) fn as_source(plugin: &Value, source: &str) -> Value {
    let named = |key: &str| {
        plugin
            .get(key)
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .map(|(name, def)| (format!("{source}.{name}"), def.clone()))
            .collect::<serde_json::Map<String, Value>>()
    };
    serde_json::json!({ "values": named("values"), "commands": named("commands") })
}

pub(crate) fn folder_name(root: &Path) -> String {
    let full = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    full.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

#[derive(Clone)]
pub(crate) struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub folder: bool,
    pub link: bool,
    /// Hidden or a system file: by its name, or by the attributes Windows keeps.
    pub hidden: bool,
}

pub(crate) fn is_link(meta: &fs::Metadata) -> bool {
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

/// Whether this is a folder and not a link to one.
pub(crate) fn real_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !is_link(&m))
}

fn is_hidden(name: &str, meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x6 != 0 {
            return true;
        }
    }
    let _ = meta;
    name.starts_with('.')
}

pub(crate) fn entries(dir: &Path) -> Result<Vec<Entry>, String> {
    let mut found: Vec<Entry> = fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter_map(|e| {
            let meta = fs::symlink_metadata(e.path()).ok()?;
            let name = e.file_name().to_string_lossy().to_string();
            Some(Entry {
                hidden: is_hidden(&name, &meta),
                name,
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
    extra: &'a [(&'a str, Value)],
    setup: &'a Setup,
    given: &'a [Known],
    findings: Vec<Finding>,
    plugin_doc: Option<Value>,
    manifest: Value,
    access: Vec<Access>,
    moves: bool,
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

    fn package(&mut self, kind: Folder, name: &str) {
        let mut folder = Sink::new(".");
        if kind == Folder::Package {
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
        let mut needs: Option<BTreeSet<String>> = None;
        // A link is said where the folder is scanned, and never read.
        let has_manifest = top.iter().any(|e| e.name == "sidegrid.json");
        let manifest_is_link = top.iter().any(|e| e.name == "sidegrid.json" && e.link);
        match (kind, has_manifest) {
            (Folder::Package, true) if manifest_is_link => {}
            (Folder::Package, false) => {
                let mut sink = Sink::new("sidegrid.json");
                sink.error(
                    Rule::Complete,
                    "",
                    "the package has no sidegrid.json",
                    "add it: who made the package, its version and its licence",
                );
                self.take(sink);
            }
            (Folder::Package, true) => {
                let mut sink = self.sink(&manifest);
                if let Some(doc) = read_json(&manifest, &mut sink) {
                    explain::check("Package", &doc, &mut sink);
                    needs = Some(
                        doc.pointer("/needs/packages")
                            .and_then(Value::as_object)
                            .map(|n| n.keys().cloned().collect())
                            .unwrap_or_default(),
                    );
                    credited = Some(
                        doc.get("credits")
                            .and_then(Value::as_array)
                            .is_some_and(|c| !c.is_empty()),
                    );
                    self.manifest = doc;
                }
                self.take(sink);
                if crate::later("Package", &self.manifest).is_some() {
                    // What else is in it has fields that only that one knows.
                    return;
                }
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
                    || (kind == Folder::Builtin
                        && matches!(entry.name.as_str(), "sources" | "icons"))
                    || (kind == Folder::Mine && matches!(entry.name.as_str(), "changes" | "pieces"))
            } else {
                TOP_FILES.contains(&entry.name.as_str())
                    || is_notice(&entry.name)
                    || (kind == Folder::Builtin && entry.name == "levels.json")
                    || WRITER_FILES.contains(&entry.name.as_str())
            };
            if !entry.link && !known && !entry.name.to_ascii_lowercase().ends_with(".css") {
                let mut sink = Sink::new(&entry.name);
                let names: Vec<&str> = TOP_FOLDERS
                    .iter()
                    .chain(&TOP_FILES)
                    .chain(&WRITER_FILES)
                    .copied()
                    .chain(["dev"])
                    .collect();
                if twin(&entry.name, &names) {
                    sink.error(
                        Rule::Names,
                        "",
                        format!(
                            "\"{}\" is a part of a package spelled with other letters: Windows would open it as the one it looks like, and nothing else would",
                            entry.name
                        ),
                        "spell it exactly as the format does, in small letters",
                    );
                } else {
                    sink.warning(
                        Rule::Inside,
                        "",
                        format!("\"{}\" is not part of a package", entry.name),
                        "remove it, or put it in dev/",
                    );
                }
                self.take(sink);
            }
        }

        // A plugin's values and commands are known to the widgets of its package as `this.`, and to nobody else.
        let plugin_source = if kind == Folder::Package {
            self.plugin(&top)
        } else {
            None
        };
        // Checking builtin itself, its own sources are the catalog; anywhere else it is the ones built into the binary.
        let own;
        let catalog = if kind == Folder::Builtin {
            let found = self.items(&top, &SOURCES, &mut |_, doc, sink| source::check(doc, sink));
            own = Catalog::from_sources(found.iter().map(|(id, doc)| (id.as_str(), doc)));
            self.sources_meet(&found, &own);
            &own
        } else if self.extra.is_empty() && plugin_source.is_none() {
            embedded_catalog()
        } else {
            let more = self.extra.iter().map(|(id, doc)| (*id, doc));
            let plugin = plugin_source.iter().map(|doc| (PLUGIN, doc));
            own = Catalog::from_sources(
                embedded_sources()
                    .iter()
                    .map(|(id, doc)| (id.as_str(), doc))
                    .chain(more)
                    .chain(plugin),
            );
            &own
        };
        let scope = Scope::new(catalog);
        // What a screen may name: the package itself, Sidegrid, and the packages given.
        let own_id = match kind {
            Folder::Builtin => "sidegrid",
            Folder::Mine => "mine",
            Folder::Package => name,
        };
        let itself = Known::read(self.root, own_id);
        let mut packages = vec![&itself];
        if kind != Folder::Builtin {
            packages.push(embedded_known());
        }
        let others = self
            .given
            .iter()
            .filter(|k| k.id != own_id && k.id != "sidegrid");
        packages.extend(others);
        let mut used = Used::default();
        let mut scripts = false;
        if kind == Folder::Mine {
            self.items(&top, &PIECES, &mut |dir, doc, sink| {
                piece::check(doc, sink, &mut |alone, sink| {
                    widget::check(alone, dir, &scope, false, &mut used, sink);
                });
            });
        }
        let of_widgets = for_widgets(kind, Scope::new(catalog));
        let widgets = self.items(&top, &WIDGETS, &mut |dir, doc, sink| {
            let filled = match kind {
                Folder::Mine => piece::to_check(doc, &itself.pieces, sink),
                _ => None,
            };
            if sink.capped {
                return;
            }
            let doc = filled.as_ref().unwrap_or(doc);
            scripts |= doc.get("script").is_some();
            // One that was made from a widget of another package reads the plugin of that. In a package that one is among those it needs.
            let Some(from) = plugin_of(doc).filter(|_| kind != Folder::Builtin) else {
                return widget::check(
                    doc,
                    dir,
                    &of_widgets,
                    plugin_source.is_some(),
                    &mut used,
                    sink,
                );
            };
            // The user's own widgets have no sidegrid.json that could list it.
            let needed = needs.as_ref().is_some_and(|needs| needs.contains(from));
            if kind == Folder::Package && !needed {
                return sink.error(
                    Rule::Names,
                    "source",
                    format!(
                        "the widget reads {from}, which sidegrid.json does not list under \"needs\""
                    ),
                    format!(
                        "add {from} to \"needs\": {{ \"packages\": ... }}, or name another source"
                    ),
                );
            }
            let given = self.given.iter().find(|known| known.id == from);
            let scope = match given.filter(|known| known.plugin.is_some()) {
                Some(known) => Scope::new(known.whole()),
                None => Scope::new(embedded_catalog()).without(from),
            };
            let scope = for_widgets(kind, scope);
            widget::check(doc, dir, &scope, false, &mut used, sink);
            // Here nothing is installed or broken: the folder alone was looked at.
            if kind == Folder::Mine && given.is_none_or(|known| known.plugin.is_none()) {
                let notes = sink.findings.iter_mut();
                for note in notes.filter(|f| f.level == Level::Note && f.at == "source") {
                    note.problem =
                        format!("skipped validation of readings from {from}. Package unavailable");
                    note.fix = "give its folder with --with".into();
                }
            }
        });
        let themes = self.items(&top, &THEMES, &mut |dir, doc, sink| {
            scripts |= doc
                .pointer("/effects/own")
                .and_then(Value::as_array)
                .is_some_and(|own| !own.is_empty());
            theme::check(doc, dir, credited, sink)
        });
        for (theme, doc) in themes.iter().take_while(|_| !limit::is_over()) {
            let dir = self.root.join("themes").join(theme);
            let classic = kind == Folder::Builtin && theme == "classic";
            let (sinks, moves) = theme_files::check(self.root, &dir, doc, self.setup, classic);
            self.moves |= moves;
            for sink in sinks {
                self.take(sink);
            }
        }
        if kind == Folder::Builtin {
            self.icons(&top);
        }
        self.pictures(&top);
        if kind == Folder::Mine {
            self.changes(&top);
        }
        let around = Around {
            packages,
            own: own_id,
            in_package: kind == Folder::Package,
            needs: needs.as_ref(),
            is_all: false,
        };
        let screens = self.items(&top, &SCREENS, &mut |dir, doc, sink| {
            screen::check(doc, dir, &scope, &around, &mut used, sink)
        });
        if kind == Folder::Package {
            let all = [
                (&WIDGETS, &widgets),
                (&THEMES, &themes),
                (&SCREENS, &screens),
            ];
            let parts = all
                .iter()
                .flat_map(|(kind, docs)| docs.iter().map(|(_, doc)| (kind.title, doc)));
            let found: BTreeSet<_> = parts
                .flat_map(|(title, doc)| came_with(title, doc))
                .collect();
            for (what, since) in found {
                self.has_to_say("package", what, since);
            }
            self.access = crate::access::list(
                name,
                &self.manifest,
                self.plugin_doc.as_ref(),
                &used,
                scripts,
            );
        }

        self.scan(self.root, &mut Vec::new());
    }

    /// The package has something that an older Sidegrid refuses, so it has to say which one it needs.
    fn has_to_say(&mut self, whose: &str, what: &str, since: &'static str) {
        if !has_to_need(&self.manifest, since) {
            return;
        }
        let mut sink = self.sink(&self.root.join("sidegrid.json"));
        sink.error(
            Rule::Complete,
            "needs.sidegrid",
            format!("the {whose} has {what}, and an older Sidegrid can't read those"),
            format!(
                "write \"needs\": {{ \"sidegrid\": \"{since}\" }}, so that it says what it needs"
            ),
        );
        self.take(sink);
    }

    /// The plugin of the package: its file, its script and the answers saved for it. Gives its values and commands as a source
    /// of their own, when the file reads.
    fn plugin(&mut self, top: &[Entry]) -> Option<Value> {
        let folder = top
            .iter()
            .find(|e| e.name == "plugin" && e.folder && !e.link)?;
        if let Ok(inside) = entries(&folder.path) {
            for other in inside
                .iter()
                .filter(|e| !e.link && !matches!(e.name.as_str(), "plugin.json" | "plugin.js"))
            {
                let mut sink = self.sink(&other.path);
                if twin(&other.name, &["plugin.json", "plugin.js"]) {
                    sink.error(
                        Rule::Names,
                        "",
                        format!("\"{}\" is spelled with other letters than the plugin's file it looks like", other.name),
                        "spell it exactly: plugin.json or plugin.js, in small letters",
                    );
                } else {
                    sink.warning(
                        Rule::Inside,
                        "",
                        format!("\"{}\" is not part of a plugin", other.name),
                        "remove it",
                    );
                }
                self.take(sink);
            }
        }
        let file = folder.path.join("plugin.json");
        let mut sink = self.sink(&file);
        let listed = entries(&folder.path).is_ok_and(|all| {
            all.iter()
                .any(|e| e.name == "plugin.json" && !e.folder && !e.link)
        });
        let doc = if listed {
            read_json(&file, &mut sink)
        } else {
            sink.error(
                Rule::Complete,
                "",
                "the plugin has no plugin.json",
                "add it: what the plugin asks for, and the values it brings",
            );
            None
        };
        let mut brought = None;
        if let Some(doc) = &doc {
            explain::check("Plugin", doc, &mut sink);
            if !sink.capped {
                let embedded = embedded_catalog();
                plugin::check(doc, &|name| embedded.knows(name), &mut sink);
                brought = Some(as_source(doc, PLUGIN));
            }
        }
        let valid = brought.is_some() && sink.findings.iter().all(|f| f.level != Level::Error);
        self.take(sink);
        let has = |is_used: fn(&Value) -> bool| doc.as_ref().is_some_and(is_used);
        for (is_used, what, since) in [
            (
                has(plugin::live::is_used),
                "\"live\" or \"whenDown\"",
                LIVE_SINCE,
            ),
            (
                has(plugin::snmp::is_used),
                "\"speaks\", \"oids\" or \"table\"",
                SNMP_SINCE,
            ),
            (
                has(plugin::has_cookies),
                "a list in \"cookie\"",
                COOKIES_SINCE,
            ),
            (has(plugin::earlier::is_used), "\"earlier\"", EARLIER_SINCE),
        ] {
            if is_used {
                self.has_to_say("plugin", what, since);
            }
        }
        if let Some(doc) = doc.as_ref().filter(|_| valid) {
            let sinks = if self.setup.answers {
                plugin_run::run(self.root, doc, &self.setup.helper).0
            } else if plugin_run::is_there(self.root) {
                vec![plugin_run::look(self.root)]
            } else {
                Vec::new()
            };
            for sink in sinks {
                self.take(sink);
            }
        }
        self.plugin_doc = doc;
        brought
    }

    /// What the sources say about each other: where a scale's end points, and a name two of them both declare.
    fn sources_meet(&mut self, found: &[(String, Value)], catalog: &Catalog) {
        let mut owner: std::collections::HashMap<(&str, &str), &str> =
            std::collections::HashMap::new();
        for (id, doc) in found {
            let mut sink = Sink::new(format!("sources/{id}/source.json"));
            source::bounds(doc, &|name| catalog.knows(name), &mut sink);
            for kind in ["values", "commands"] {
                for name in doc
                    .get(kind)
                    .and_then(Value::as_object)
                    .into_iter()
                    .flatten()
                    .map(|(k, _)| k.as_str())
                {
                    if let Some(first) = owner.insert((kind, name), id.as_str()) {
                        let word = kind.trim_end_matches('s');
                        sink.error(
                            Rule::Names,
                            &format!("{kind}.{name}"),
                            format!("the {word} \"{name}\" is also in the source \"{first}\""),
                            "each name belongs to one source",
                        );
                    }
                }
            }
            self.take(sink);
        }
    }

    /// The pictures that aren't part of a theme: the package's icon, and what lies in a widget's or a screen's `files/`.
    fn pictures(&mut self, top: &[Entry]) {
        let mut found: Vec<Entry> = top
            .iter()
            .filter(|e| e.name == "icon.svg" && !e.folder && !e.link)
            .cloned()
            .collect();
        for kind in [&WIDGETS, &SCREENS] {
            let parts = top
                .iter()
                .find(|e| e.name == kind.folder && e.folder && !e.link)
                .and_then(|e| entries(&e.path).ok())
                .unwrap_or_default();
            for part in parts.iter().filter(|p| p.folder && !p.link) {
                files_pictures(&part.path.join("files"), 0, &mut found);
            }
        }
        for entry in found.into_iter().take_while(|_| !limit::is_over()) {
            let mut sink = self.sink(&entry.path);
            theme_files::picture(&entry, &mut sink);
            self.take(sink);
        }
    }

    /// The icons of Sidegrid itself: one for every name an icon has, drawn as an icon is, with the notice of the set they come from.
    fn icons(&mut self, top: &[Entry]) {
        let Some(folder) = top
            .iter()
            .find(|e| e.name == "icons" && e.folder && !e.link)
        else {
            return;
        };
        let named = bundle::words("IconName");
        let no_colours = BTreeSet::new();
        let mut have = BTreeSet::new();
        for entry in entries(&folder.path)
            .into_iter()
            .flatten()
            .filter(|e| !e.link)
        {
            let mut sink = self.sink(&entry.path);
            if entry.name == "LICENSE.txt" && !entry.folder {
            } else if entry.folder {
                sink.warning(
                    Rule::Inside,
                    "",
                    format!("\"{}\" is a folder, and icons/ holds files", entry.name),
                    "remove it",
                );
            } else {
                have.extend(entry.name.strip_suffix(".svg").map(str::to_string));
                theme_files::icon(&entry, &named, &no_colours, &mut sink);
            }
            self.take(sink);
        }
        let mut sink = self.sink(&folder.path);
        for name in named.iter().filter(|n| !have.contains(**n)) {
            sink.error(
                Rule::Complete,
                "",
                format!("there is no icon called \"{name}\""),
                format!("add icons/{name}.svg"),
            );
        }
        self.take(sink);
    }

    /// `changes/<package>/<theme>.json`: what the user changed in a theme. Against the theme too, when it is one of those given.
    fn changes(&mut self, top: &[Entry]) {
        let Some(folder) = top
            .iter()
            .find(|e| e.name == "changes" && e.folder && !e.link)
        else {
            return;
        };
        for package in entries(&folder.path)
            .into_iter()
            .flatten()
            .filter(|e| !e.link)
        {
            let others = entries(&package.path).unwrap_or_default();
            if !package.folder {
                let mut sink = self.sink(&package.path);
                sink.warning(
                    Rule::Inside,
                    "",
                    format!("\"{}\" is not a package folder", package.name),
                    "changes lie in changes/<package>/<theme>.json",
                );
                self.take(sink);
                continue;
            }
            for file in others.into_iter().filter(|e| !e.link) {
                let mut sink = self.sink(&file.path);
                let theme = file.name.strip_suffix(".json").filter(|_| !file.folder);
                let Some(theme) = theme else {
                    sink.warning(
                        Rule::Inside,
                        "",
                        format!("\"{}\" is not a theme's changes", file.name),
                        "changes lie in changes/<package>/<theme>.json",
                    );
                    self.take(sink);
                    continue;
                };
                if let Some(doc) = read_json(&file.path, &mut sink) {
                    explain::check("ThemeChanges", &doc, &mut sink);
                    if !sink.capped {
                        changes::lies(&doc, &package.name, theme, &mut sink);
                        let known = self
                            .given
                            .iter()
                            .chain(std::iter::once(embedded_known()))
                            .find(|k| k.id == package.name);
                        if let Some(theme) = known.and_then(|k| k.themes.get(theme)) {
                            changes::waits(&doc, theme, &mut sink);
                        }
                    }
                }
                self.take(sink);
            }
        }
    }

    /// A folder that could not be listed was not checked, and that is an error.
    fn unreadable(&mut self, path: &Path, why: &str) {
        let mut sink = self.sink(path);
        sink.error(
            Rule::Inside,
            "",
            format!("Couldn't check folder. Check read access. Details: {why}"),
            "check that it can be opened",
        );
        self.take(sink);
    }

    fn link(&mut self, entry: &Entry) {
        let mut sink = self.sink(&entry.path);
        sink.error(
            Rule::Inside,
            "",
            format!(
                "\"{}\" is a link, and a package holds real files only",
                entry.name
            ),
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
    ) -> Vec<(String, Value)> {
        let mut kept = Vec::new();
        let Some(folder) = top
            .iter()
            .find(|e| e.name == kind.folder && e.folder && !e.link)
        else {
            return kept;
        };
        let items = match entries(&folder.path) {
            Ok(items) => items,
            Err(why) => {
                self.unreadable(&folder.path, &why);
                return kept;
            }
        };
        for item in items {
            if limit::is_over() {
                break;
            }
            if item.link {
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

            let inside = match entries(&item.path) {
                Ok(inside) => inside,
                Err(why) => {
                    self.unreadable(&item.path, &why);
                    continue;
                }
            };
            // One of the user's own has no package's folder round it, so what its writer needs lies in it.
            let is_mine = self.setup.folder == Folder::Mine;
            let is_of_writer = |name: &str| is_mine && WRITER_FILES.contains(&name);
            let others = inside.iter().filter(|e| e.name != kind.file);
            for other in others.filter(|e| !is_of_writer(&e.name)) {
                if !other.link && !kind.beside.contains(&other.name.as_str()) {
                    let mut sink = self.sink(&other.path);
                    let mut known = kind.beside.to_vec();
                    known.push(kind.file);
                    if twin(&other.name, &known) {
                        sink.error(
                            Rule::Names,
                            "",
                            format!(
                                "\"{}\" is spelled with other letters than the part of a {} it looks like",
                                other.name,
                                kind.title.to_lowercase()
                            ),
                            "spell it exactly, in small letters",
                        );
                    } else {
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
                    }
                    self.take(sink);
                }
            }
            let file = item.path.join(kind.file);
            match inside.iter().find(|e| e.name == kind.file) {
                Some(found) if !found.folder && !found.link => {
                    let mut sink = self.sink(&file);
                    if let Some(doc) = read_json(&file, &mut sink) {
                        explain::check(kind.title, &doc, &mut sink);
                        if !sink.capped {
                            check(&item.path, &doc, &mut sink);
                        }
                        kept.push((item.name.clone(), doc));
                    }
                    self.take(sink);
                }
                Some(found) if found.link => {}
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

    /// What no part of a package may hold, at any depth: a link, a stylesheet, a folder that goes too deep, and what would not be
    /// packed: a hidden file, or a file its folder doesn't take.
    fn scan(&mut self, dir: &Path, parts: &mut Vec<String>) {
        let found = match entries(dir) {
            Ok(found) => found,
            Err(why) => {
                self.unreadable(dir, &why);
                return;
            }
        };
        let depth = parts.len();
        for entry in found {
            if depth == 0 && entry.name == "dev" {
                continue;
            }
            if entry.link {
                self.link(&entry);
            } else if entry.folder && depth >= DEEPEST {
                let mut sink = self.sink(&entry.path);
                sink.error(
                    Rule::Inside,
                    "",
                    format!("folders go no deeper than {DEEPEST}"),
                    "move it up",
                );
                self.take(sink);
            } else if entry.folder {
                parts.push(entry.name.clone());
                self.scan(&entry.path, parts);
                parts.pop();
            } else if fs::metadata(&entry.path).is_ok_and(|m| m.len() > LARGEST_ANY) {
                let mut sink = self.sink(&entry.path);
                sink.error(
                    Rule::Fast,
                    "",
                    "the file is larger than 20 MB",
                    "make it smaller: a theme or widget should be quick to download and open",
                );
                self.take(sink);
            } else if entry.name.to_ascii_lowercase().ends_with(".css") {
                let mut sink = self.sink(&entry.path);
                sink.error(
                    Rule::Format,
                    "",
                    "a package has no CSS",
                    "describe the look in theme.json instead",
                );
                self.take(sink);
            } else if depth >= 3 || entry.hidden {
                // The files of the top and of a part's own folder are said to be unknown where the folder is listed.
                let mut names: Vec<&str> = parts.iter().map(String::as_str).collect();
                names.push(&entry.name);
                let in_known = depth >= 3
                    && kind_of(&parts[0]).is_some()
                    && kind_of(&parts[0]).is_some_and(|k| k.beside.contains(&parts[2].as_str()));
                if (in_known || entry.hidden) && !belongs(&names) {
                    let mut sink = self.sink(&entry.path);
                    sink.warning(
                        Rule::Inside,
                        "",
                        if entry.hidden {
                            "a hidden file is left out when the package is packed".to_string()
                        } else {
                            format!(
                                "a file like \"{}\" is not taken in {}/, and is left out when the package is packed",
                                entry.name, parts[2]
                            )
                        },
                        "remove it, or put it in dev/",
                    );
                    self.take(sink);
                }
            }
        }
    }
}

/// The `.svg` files in a folder and in the folders in it, not following links.
fn files_pictures(dir: &Path, depth: usize, into: &mut Vec<Entry>) {
    if depth > DEEPEST {
        return;
    }
    for entry in entries(dir)
        .into_iter()
        .flatten()
        .filter(|e| !e.link && !e.hidden)
    {
        if entry.folder {
            files_pictures(&entry.path, depth + 1, into);
        } else if [".svg", ".png", ".webp", ".jpg", ".jpeg"]
            .iter()
            .any(|end| entry.name.to_ascii_lowercase().ends_with(end))
        {
            into.push(entry);
        }
    }
}

/// `LICENSE-<name>.txt`: the notice of work of others that the package holds.
fn is_notice(name: &str) -> bool {
    name.strip_prefix("LICENSE-")
        .and_then(|n| n.strip_suffix(".txt"))
        .is_some_and(|n| {
            !n.is_empty()
                && n.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        })
}

/// The same rule everywhere: the `Id` schema. A package is two of them with a dot between.
pub(crate) fn check_id(name: &str, sink: &mut Sink) {
    let parts: Vec<&str> = name.split('.').collect();
    let is_package = sink.file == ".";
    let fits = if is_package {
        parts.len() == 2 && parts.iter().all(|p| is_id(p))
    } else {
        parts.len() == 1 && is_id(name)
    };
    if !fits {
        let (shape, fix) = if is_package {
            (
                "publisher.name, in small letters, digits and dashes, none starting with a dash",
                "rename the folder, for example f3nn3x.proxmox",
            )
        } else {
            (
                "small letters, digits and dashes, at most 48, not starting with a dash",
                "rename the folder",
            )
        };
        sink.error(
            Rule::Names,
            "",
            format!("\"{name}\" is not a name: it has to be {shape}"),
            fix,
        );
        return;
    }
    for part in &parts {
        if device(part) {
            sink.error(
                Rule::Names,
                "",
                format!("\"{part}\" is a name Windows keeps for a device"),
                "use another name",
            );
        } else if is_package && reserved(part) {
            sink.error(
                Rule::Names,
                "",
                format!("\"{part}\" is reserved: it is Sidegrid's, or the user's own"),
                "use your own name",
            );
        }
    }
    if is_package && parts[1] == "json" {
        sink.error(
            Rule::Names,
            "",
            format!("\"{name}\" ends like a file, and a package is a folder"),
            "use another name",
        );
    }
}

/// The file's text as JSON, or a finding that says where it breaks.
pub(crate) fn read_json(path: &Path, sink: &mut Sink) -> Option<Value> {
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
    let text = text.trim_start_matches('\u{feff}');
    match serde_json::from_str(text) {
        Ok(doc) => {
            if let Some((place, problem, fix)) = crate::dups::said(text) {
                sink.error(Rule::Format, &place, problem, fix);
                return None;
            }
            Some(doc)
        }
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

/// The source.json files built in, by the id of their source.
pub fn embedded_sources() -> &'static [(String, Value)] {
    static SOURCES: OnceLock<Vec<(String, Value)>> = OnceLock::new();
    SOURCES.get_or_init(|| {
        embedded::BUILTIN_SOURCES
            .iter()
            .filter_map(|(id, text)| Some((id.to_string(), serde_json::from_str(text).ok()?)))
            .collect()
    })
}

/// The screens built in, by id.
pub(crate) fn embedded_screens() -> &'static std::collections::BTreeMap<String, Value> {
    static SCREENS: OnceLock<std::collections::BTreeMap<String, Value>> = OnceLock::new();
    SCREENS.get_or_init(|| {
        embedded::BUILTIN_SCREENS
            .iter()
            .filter_map(|(id, text)| Some((id.to_string(), serde_json::from_str(text).ok()?)))
            .collect()
    })
}

pub(crate) fn embedded_catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        Catalog::from_sources(
            embedded_sources()
                .iter()
                .map(|(id, doc)| (id.as_str(), doc)),
        )
    })
}

/// The names that the widgets of such a folder may use.
fn for_widgets(kind: Folder, scope: Scope<'_>) -> Scope<'_> {
    match kind {
        Folder::Package => scope.of_package(),
        _ => scope,
    }
}

pub(crate) fn embedded_known() -> &'static Known {
    static KNOWN: OnceLock<Known> = OnceLock::new();
    KNOWN.get_or_init(|| {
        let read = |all: &[(&str, &str)]| -> std::collections::BTreeMap<String, Value> {
            all.iter()
                .filter_map(|(id, text)| Some((id.to_string(), serde_json::from_str(text).ok()?)))
                .collect()
        };
        Known {
            id: "sidegrid".to_string(),
            widgets: read(embedded::BUILTIN_WIDGETS),
            themes: read(embedded::BUILTIN_THEMES),
            screens: read(embedded::BUILTIN_SCREENS),
            pieces: crate::piece::Pieces::new(),
            values: None,
            plugin_problem: None,
            plugin: None,
            whole: OnceLock::new(),
            shown: OnceLock::new(),
        }
    })
}
