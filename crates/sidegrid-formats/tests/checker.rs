//! The checker against the built-in files, and against the mistakes it exists to catch.
use serde_json::{Value, json};
use sidegrid_formats::{
    Folder, Helper, Known, Level, Place, Setup, access, asks_again, check_document, check_package,
    check_package_with, check_state, check_with, contrast, drawing::Kind, types,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Plugin scripts run in a helper process of their own.
fn setup() -> Setup {
    let program = env!("CARGO_BIN_EXE_sidegrid-formats-helper");
    Setup::new(Helper::new("sidegrid check in checker", program, [""; 0]).passing())
}

fn builtin() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../builtin")
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).expect("a built-in file")).expect("valid JSON")
}

#[test]
fn builtin_passes_clean() {
    let report = check_package(&builtin(), &setup().folder(Folder::Builtin));
    // Brutal's Poster palette is loud on purpose. Text in these three is drawn darker by itself.
    let brutal = ["accent", "warning", "danger"].map(|name| format!("palettes[2].colors.{name}"));
    let (known, others): (Vec<_>, Vec<_>) = report.findings.iter().partition(|found| {
        found.level == Level::Note
            && found.file == "themes/brutal/theme.json"
            && brutal.contains(&found.at)
    });
    assert!(others.is_empty(), "{}", report.to_text());
    assert_eq!(known.len(), brutal.len(), "{}", report.to_text());
}

/// 12 and 12.0 are the same number.
fn same_numbers(value: &Value) -> Value {
    match value {
        Value::Number(n) => n.as_f64().map_or(value.clone(), |f| json!(f)),
        Value::Array(items) => Value::Array(items.iter().map(same_numbers).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), same_numbers(v)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn round_trip_file<T: serde::de::DeserializeOwned + serde::Serialize>(path: &Path) {
    let original = read(path);
    let typed: T = serde_json::from_value(original.clone())
        .unwrap_or_else(|e| panic!("{path:?} does not read: {e}"));
    let written = serde_json::to_value(typed).expect("written again");
    assert_eq!(
        same_numbers(&written),
        same_numbers(&original),
        "{path:?} changes when it is read and written"
    );
}

/// Every JSON file in a folder, however deep.
fn json_files(dir: &Path, into: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("a folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            json_files(&path, into);
        } else if path.extension().is_some_and(|e| e == "json") {
            into.push(path);
        }
    }
}

/// Every file of every kind that is in the repository, built in or kept to test with, is read into its type and written back as it
/// was. A file is of the kind its name says, and the files of `state/` are by their folder.
#[test]
fn every_file_of_every_kind_survives_a_round_trip() {
    let mut all = Vec::new();
    json_files(&builtin(), &mut all);
    json_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"),
        &mut all,
    );
    let mut kinds = std::collections::BTreeMap::<&str, usize>::new();
    for path in all {
        let name = path
            .file_name()
            .expect("a name")
            .to_string_lossy()
            .to_string();
        let in_state = path.parent().is_some_and(|p| p.ends_with("state"));
        let kind = match name.as_str() {
            "widget.json" => "widget",
            "theme.json" => "theme",
            "screen.json" => "screen",
            "source.json" => "source",
            "plugin.json" => "plugin",
            "sidegrid.json" => "package",
            n if n.starts_with("answer") => "answer",
            "alerts.json" if in_state => "alerts",
            "scenes.json" if in_state => "scenes",
            "displays.json" if in_state => "displays",
            "connections.json" if in_state => "connections",
            "settings.json" if in_state => "settings",
            // The numbers behind the names a value's levels can have, as each value could write them itself.
            "levels.json" => {
                for (name, levels) in read(&path).as_object().expect("levels by name") {
                    let known: Result<types::Levels, _> = serde_json::from_value(levels.clone());
                    known.unwrap_or_else(|e| panic!("{name}: {e}"));
                }
                continue;
            }
            other => panic!("{path:?}: no kind of file is called {other}"),
        };
        match kind {
            "widget" => round_trip_file::<types::Widget>(&path),
            "theme" => round_trip_file::<types::Theme>(&path),
            "screen" => round_trip_file::<types::Screen>(&path),
            "source" => round_trip_file::<types::Source>(&path),
            "plugin" => round_trip_file::<types::Plugin>(&path),
            "package" => round_trip_file::<types::Package>(&path),
            "answer" => round_trip_file::<types::Answer>(&path),
            "alerts" => round_trip_file::<types::Alerts>(&path),
            "scenes" => round_trip_file::<types::Scenes>(&path),
            "displays" => round_trip_file::<types::Displays>(&path),
            "connections" => round_trip_file::<types::Connections>(&path),
            _ => round_trip_file::<types::Settings>(&path),
        }
        *kinds.entry(kind).or_default() += 1;
    }
    assert_eq!(kinds.len(), 12, "a kind of file was not met: {kinds:?}");
}

fn everything() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/packages/f3nn3x.everything")
}

/// What the fixture widgets read besides this PC: a source of their own, so they don't depend on what is built in.
fn lab() -> Vec<(&'static str, Value)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sources/lab/source.json");
    vec![("lab", read(&path))]
}

/// Every field and every form of the formats, in one theme and two widgets.
#[test]
fn every_form_is_valid_and_survives_a_round_trip() {
    let report = check_package_with(&everything(), &lab(), &setup());
    assert!(report.findings.is_empty(), "{}", report.to_text());
    let source = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sources/lab/source.json"),
    )
    .expect("the lab source");
    let dir = package(99, File::Source, &source);
    let report = check_package(&dir, &setup().folder(Folder::Builtin));
    let _ = fs::remove_dir_all(dir.parent().expect("scratch root"));
    assert!(report.findings.is_empty(), "{}", report.to_text());
    round_trip_file::<types::Package>(&everything().join("sidegrid.json"));
    round_trip_file::<types::Widget>(&everything().join("widgets/all/widget.json"));
    round_trip_file::<types::Widget>(&everything().join("widgets/drawn/widget.json"));
    round_trip_file::<types::Theme>(&everything().join("themes/all/theme.json"));
    round_trip_file::<types::Widget>(&everything().join("widgets/plugged/widget.json"));
    round_trip_file::<types::Plugin>(&everything().join("plugin/plugin.json"));
    round_trip_file::<types::Screen>(&everything().join("screens/all/screen.json"));
    round_trip_file::<types::Answer>(&everything().join("dev/answer-box.json"));
    round_trip_file::<types::Answer>(&everything().join("dev/answer-cloud.json"));
    round_trip_file::<types::Answer>(&everything().join("dev/answer-vault.json"));
}

/// The files in `frozen` are from the day the formats were frozen, and nobody changes them: a file from then is good until 3.0. What each
/// field may hold is looked at by tools/frozen.mjs.
#[test]
fn a_package_from_the_day_of_the_freeze_is_still_good() {
    let frozen =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/frozen/f3nn3x.everything");
    let report = check_package_with(&frozen, &lab(), &setup());
    let errors = report.findings.iter().any(|f| f.level == Level::Error);
    assert!(!errors, "{}", report.to_text());
}

/// What to change in a file: a place in it, and what goes there, or nothing to take it away.
type Edits = Vec<(&'static str, Option<Value>)>;

/// The ids of a list, without the part that says what the thing does.
fn ids(list: &[sidegrid_formats::Access]) -> Vec<String> {
    list.iter()
        .map(|a| a.id.split('#').next().unwrap_or_default().to_string())
        .collect()
}

/// What the fixture package may do.
#[test]
fn a_package_may_do_what_its_files_say() {
    let now = check_package_with(&everything(), &lab(), &setup().answers(false)).access;
    assert_eq!(
        ids(&now),
        [
            "code",
            "command:pause",
            "command:refresh",
            "command:restart",
            "host:img.example.com",
            "package:f3nn3x.other",
            "pattern:api/items/*/cover?size=300",
            "pictures:api.example.com",
            // What it asks by sending something.
            "post:archive.free",
            "post:archive.used",
            "post:vault.found",
            "post:vault.top",
            // The next appointment, on the island of its screen.
            "private:calendar.next",
            "private:calendar.next.at",
            "script",
            "server:archive",
            "server:box",
            "server:vault",
            "signin:cloud@api.example.com",
            // What the user types in the settings of its widgets.
            "typed:address:all/label",
            "typed:picture:all/photo",
            "typed:value:all/show",
            "typed:value:all/shown",
            "use:lab.level",
            "use:lab.mute",
            "use:lab.press",
            "use:lab.reset",
            // The keys of Sidegrid's own Now playing, which is on its screen.
            "use:media.back",
            "use:media.next",
            "use:media.play",
            "use:media.seek",
            // Which of its values a page shows.
            "watch:parts",
            "web:example.com",
        ]
    );
    let vault = now.iter().find(|a| a.id.starts_with("server:vault"));
    assert_eq!(
        vault.expect("a sign-in").detail,
        "Connects to the Vault you add, and signs in by POST api/login with what you give it."
    );
    let restart = now
        .iter()
        .find(|a| a.id.starts_with("command:restart"))
        .expect("a command");
    assert!(
        restart.detail.contains("POST api/nodes/{node}/restart"),
        "{}",
        restart.detail
    );
    let top = now.iter().find(|a| a.id.starts_with("post:vault.top"));
    let (said, _) = top.expect("a question that is sent").told();
    assert_eq!(
        said,
        "Sends POST requests to api/report with data. The publisher says this won't change server data."
    );
}

fn widget_access(
    case: usize,
    file: File,
    edits: Vec<(&'static str, Option<Value>)>,
) -> Vec<String> {
    let mut doc = original(file);
    for (pointer, to) in edits {
        edit(&mut doc, pointer, to);
    }
    let dir = package(500 + case, file, &doc.to_string());
    let report = check_package_with(&dir, &lab(), &setup());
    let _ = fs::remove_dir_all(dir.parent().expect("scratch root"));
    report.access.into_iter().map(|a| a.id).collect()
}

/// Whatever way a widget writes a value or a command, it is in the list, because the list is made of what the checker resolved.
#[test]
fn what_a_widget_reaches_is_found_however_it_is_written() {
    use File::{Drawn, Everything, Widget};
    let note = |text: &str| vec![("/view/col/0/note", Some(json!(text)))];
    let cases: Vec<(File, Edits, &str)> = vec![
        (Widget, note("{calendar.next}"), "private:calendar.next"),
        (Widget, note("{calendar.next:int}"), "private:calendar.next"),
        (
            Widget,
            note("{calendar.next of cpu.load}"),
            "private:calendar.next",
        ),
        (
            Widget,
            vec![
                (
                    "/settings",
                    Some(json!([{ "type": "text", "id": "w", "title": "W", "default": "today" }])),
                ),
                ("/view/col/0/note", Some(json!("{agents.claude.{set.w}}"))),
            ],
            "private:agents.claude.today",
        ),
        (
            Widget,
            vec![("/needs", Some(json!("!calendar.next")))],
            "private:calendar.next",
        ),
        (
            Widget,
            vec![(
                "/view/col/1/tap",
                Some(json!([{ "page": "a" }, { "do": "media.next" }])),
            )],
            "use:media.next",
        ),
        (
            Widget,
            vec![(
                "/view/col/1/tap",
                Some(json!({ "keys": [{ "title": "x", "tap": { "do": "obs.scene" } }] })),
            )],
            "use:obs.scene",
        ),
        (
            Widget,
            vec![
                ("/source", Some(json!("calendar"))),
                ("/view/col/0/note", Some(json!("{this.next}"))),
            ],
            "private:calendar.next",
        ),
        (
            Everything,
            vec![("/details/title", Some(json!("{calendar.next}")))],
            "private:calendar.next",
        ),
        (
            Everything,
            vec![("/settings/11/default", Some(json!({ "do": "media.next" })))],
            "use:media.next",
        ),
        (
            Drawn,
            vec![("/reads", Some(json!(["calendar.next"])))],
            "private:calendar.next",
        ),
        (
            Everything,
            vec![("/view/col/39/do", Some(json!("timer.start")))],
            "use:timer.start",
        ),
    ];
    for (n, (file, edits, wanted)) in cases.into_iter().enumerate() {
        let found = widget_access(n, file, edits);
        assert!(
            found.iter().any(|id| id == wanted),
            "case {n}: {wanted} is not in {found:?}"
        );
    }
    // The pages a web element can show: written out, or not.
    let page = |text: &str| {
        let mut doc = original(Widget);
        edit(&mut doc, "/view", Some(json!({ "web": text })));
        edit(
            &mut doc,
            "/settings",
            Some(json!([
                { "type": "text", "id": "addr", "title": "Address", "default": "" },
                { "type": "text", "id": "site", "title": "Site", "default": "example.com" },
                { "type": "choice", "id": "which", "title": "Which", "from": "lab.items", "auto": "lab.item" },
            ])),
        );
        let dir = package(600, Widget, &doc.to_string());
        let report = check_package_with(&dir, &lab(), &setup());
        let _ = fs::remove_dir_all(dir.parent().expect("scratch root"));
        let ids: Vec<String> = report.access.iter().map(|a| a.id.clone()).collect();
        (ids, report.to_text())
    };
    // A preset that sets the setting a page comes from is a page it can show.
    {
        let mut doc = original(Widget);
        edit(&mut doc, "/view", Some(json!({ "web": "{set.addr}" })));
        edit(
            &mut doc,
            "/settings",
            Some(json!([{ "type": "text", "id": "addr", "title": "Address", "default": "" }])),
        );
        edit(
            &mut doc,
            "/presets",
            Some(
                json!([{ "id": "p", "title": "P", "settings": { "addr": "https://preset.example/x" } }]),
            ),
        );
        let dir = package(601, Widget, &doc.to_string());
        let report = check_package_with(&dir, &lab(), &setup());
        let _ = fs::remove_dir_all(dir.parent().expect("scratch root"));
        let found: Vec<&str> = report.access.iter().map(|a| a.id.as_str()).collect();
        assert!(found.contains(&"web:preset.example"), "{found:?}");
    }
    // So is each option of a choice, not only the one it starts with.
    {
        let mut doc = original(Widget);
        edit(&mut doc, "/view", Some(json!({ "web": "{set.page}" })));
        edit(
            &mut doc,
            "/settings",
            Some(json!([{
                "type": "choice", "id": "page", "title": "Page", "default": "https://good.example/",
                "options": [
                    { "value": "https://good.example/", "title": "Good" },
                    { "value": "https://other.example/", "title": "Other" },
                ],
            }])),
        );
        let dir = package(602, Widget, &doc.to_string());
        let report = check_package_with(&dir, &lab(), &setup());
        let _ = fs::remove_dir_all(dir.parent().expect("scratch root"));
        let found: Vec<&str> = report.access.iter().map(|a| a.id.as_str()).collect();
        assert!(found.contains(&"web:other.example"), "{found:?}");
    }
    for (text, wanted) in [
        ("https://example.com/page", "web:example.com"),
        ("https://example.com/{set.site}", "web:example.com"),
        ("{set.addr}", "web:yours"),
        ("{set.site}", "web:any"),
        ("https://{set.site}/x", "web:any"),
    ] {
        let (found, text_out) = page(text);
        assert!(
            found.iter().any(|id| id == wanted),
            "{text}: {wanted} is not in {found:?}\n{text_out}"
        );
    }
    for text in [
        "http://example.com/x",
        "https://user@evil.example/x",
        "https://example.com@evil.example/x",
        // Whoever has the page would be told these.
        "https://example.com/x?at={cpu.load}",
        "https://{cpu.load}.example.com/",
        "https://example.com/{{set.site}}",
        "https://example.com/{set.which}",
        "https://example.com/{my.x}",
        "https://example.com/{set.site:label}",
        "https://example.com/{set.site}{memory.used of memory.total}",
    ] {
        let (_, said) = page(text);
        assert!(said.contains("ERROR meaning"), "{text} passed:\n{said}");
    }
}

/// What a plugin's commands and servers do, as a copy of the fixture's plugin with one thing changed.
fn plugin_access(
    case: usize,
    edits: Vec<(&'static str, Option<Value>)>,
) -> Vec<sidegrid_formats::Access> {
    let dir = package(
        700 + case,
        File::Widget,
        &original(File::Widget).to_string(),
    );
    fs::remove_dir_all(dir.join("widgets")).expect("no widgets");
    fs::create_dir_all(dir.join("plugin")).expect("scratch folder");
    for file in fs::read_dir(everything().join("plugin"))
        .expect("fixture folder")
        .flatten()
    {
        fs::copy(file.path(), dir.join("plugin").join(file.file_name())).expect("copied");
    }
    let path = dir.join("plugin/plugin.json");
    let mut doc: Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("plugin.json")).expect("JSON");
    for (pointer, to) in edits {
        edit(&mut doc, pointer, to);
    }
    fs::write(&path, doc.to_string()).expect("changed");
    let found = access(&dir, &setup()).expect("a package with no errors");
    let _ = fs::remove_dir_all(dir.parent().expect("scratch root"));
    found
}

/// An update that changes what something does is a new id, so it is asked about again. One that changes nothing is not.
#[test]
fn an_update_that_changes_what_something_does_asks_again() {
    let before = plugin_access(0, vec![]);
    let updates: Vec<(&str, Edits)> = vec![
        (
            "command:restart",
            vec![(
                "/commands/restart/send/path",
                Some(json!("api/nodes/{node}/wipe")),
            )],
        ),
        (
            "command:restart",
            vec![("/commands/restart/send/body/folder", Some(json!("{user}")))],
        ),
        ("command:restart", vec![("/commands/restart/confirm", None)]),
        (
            "server:box",
            vec![(
                "/connections/0/auth/headers/Authorization",
                Some(json!("Token {key}")),
            )],
        ),
        // The id of a connection is in what it reaches, so swapping two cannot send a key to the other host.
        (
            "signin:other@",
            vec![
                ("/connections/1/id", Some(json!("other"))),
                ("/asks/account/connection", Some(json!("other"))),
                ("/commands/refresh/connection", Some(json!("other"))),
            ],
        ),
        // So are the fields: a new one asks again.
        (
            "signin:cloud@",
            vec![(
                "/connections/1/fields",
                Some(json!([
                    { "type": "secret", "id": "token", "title": "Token" },
                    { "type": "text", "id": "extra", "title": "Extra" },
                ])),
            )],
        ),
        (
            "signin:cloud@api2",
            vec![(
                "/connections/1/address",
                Some(json!("https://api2.example.com")),
            )],
        ),
    ];
    let mut updates = updates;
    updates.extend([
        (
            "pattern:snapshot/*",
            vec![("/pictures", Some(json!(["snapshot/*"])))],
        ),
        (
            "watch:account",
            vec![("/asks/account/watches", Some(json!(["temp.*"])))],
        ),
        // Where a name and a password are sent.
        (
            "server:vault",
            vec![("/connections/2/auth/session/path", Some(json!("api/other")))],
        ),
    ]);
    for (n, (wanted, edits)) in updates.into_iter().enumerate() {
        let now = plugin_access(n + 1, edits);
        let again = asks_again(&before, &now);
        assert!(
            again.iter().any(|a| a.id.starts_with(wanted)),
            "update {n}: {wanted} is not asked again: {again:?}"
        );
        assert!(asks_again(&now, &now).is_empty());
    }
    // Short ones could be made alike on purpose: 128 bits can't.
    for one in before.iter().filter(|a| a.id.contains('#')) {
        assert_eq!(
            one.id.rsplit('#').next().map(str::len),
            Some(32),
            "{}",
            one.id
        );
    }
    // Nothing changed, nothing to ask.
    assert!(asks_again(&before, &plugin_access(99, vec![])).is_empty());
}

#[derive(Clone, Copy)]
enum File {
    Widget,
    Theme,
    Source,
    /// The fixture's widget that has everything, and the one that has a script.
    Everything,
    Drawn,
}

/// One mistake: take the valid file, change it, and expect a finding at `at` that says `text`.
struct Mistake {
    file: File,
    edits: Vec<(&'static str, Option<Value>)>,
    at: &'static str,
    text: &'static str,
}

fn mistake(
    file: File,
    edits: Vec<(&'static str, Option<Value>)>,
    at: &'static str,
    text: &'static str,
) -> Mistake {
    Mistake {
        file,
        edits,
        at,
        text,
    }
}

fn edit(doc: &mut Value, pointer: &str, to: Option<Value>) {
    let (parent, key) = pointer.rsplit_once('/').expect("a pointer");
    let key = key.replace("~1", "/");
    let key = key.as_str();
    let parent = doc.pointer_mut(parent).expect("the parent exists");
    match (parent, to) {
        (Value::Object(map), Some(v)) => {
            map.insert(key.to_string(), v);
        }
        (Value::Object(map), None) => {
            map.remove(key);
        }
        (Value::Array(items), Some(v)) => items[key.parse::<usize>().expect("an index")] = v,
        _ => panic!("cannot edit {pointer}"),
    }
}

/// A package folder in a scratch place, holding one file. `builtin` for a source, which only that has.
/// The place is new each time: tests run beside each other, and the same case number in two of them must not meet.
fn package(case: usize, file: File, text: &str) -> PathBuf {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let made = MADE.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "sidegrid-checker-{}-{case}-{made}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    let (folder, path) = match file {
        File::Widget => ("f3nn3x.demo", "widgets/cpu/widget.json"),
        File::Theme => ("f3nn3x.demo", "themes/classic/theme.json"),
        File::Source => ("builtin", "sources/pc/source.json"),
        File::Everything => ("f3nn3x.demo", "widgets/all/widget.json"),
        File::Drawn => ("f3nn3x.demo", "widgets/drawn/widget.json"),
    };
    let dir = root.join(folder);
    fs::create_dir_all(dir.join(path).parent().expect("a folder")).expect("scratch folder");
    fs::write(dir.join(path), text).expect("scratch file");
    if matches!(file, File::Drawn) {
        fs::write(dir.join("widgets/drawn/view.js"), "").expect("scratch script");
    }
    if folder != "builtin" {
        let manifest =
            r#"{"format":1,"title":"Demo","version":"1.0.0","author":"F3NN3X","license":"MIT"}"#;
        fs::write(dir.join("sidegrid.json"), manifest).expect("scratch manifest");
    }
    dir
}

fn original(file: File) -> Value {
    read(&builtin().join(match file {
        File::Widget => "widgets/cpu/widget.json",
        File::Theme => "themes/classic/theme.json",
        File::Source => "sources/pc/source.json",
        File::Everything => return read(&everything().join("widgets/all/widget.json")),
        File::Drawn => return read(&everything().join("widgets/drawn/widget.json")),
    }))
}

fn gauge() -> &'static str {
    "/view/col/1/row/0"
}

#[test]
fn mistakes_are_found_where_they_are_and_said_plainly() {
    use File::{Drawn, Everything, Source, Theme, Widget};
    let g = |key: &str| format!("{}/{key}", gauge()).leak() as &'static str;
    let cases = vec![
        // The schema's findings
        mistake(
            Widget,
            vec![(g("label"), None), (g("lable"), Some(json!("x")))],
            "view.col[1].row[0].lable",
            "a gauge has no \"lable\"",
        ),
        mistake(
            Widget,
            vec![("/view/col/0", Some(json!({ "guage": "cpu.load" })))],
            "view.col[0].guage",
            "no element called \"guage\"",
        ),
        mistake(
            Widget,
            vec![(g("bar"), Some(json!("cpu.load")))],
            "view.col[1].row[0]",
            "both \"gauge\" and \"bar\"",
        ),
        mistake(
            Widget,
            vec![(g("grow"), Some(json!("big")))],
            "view.col[1].row[0].grow",
            "expected a number",
        ),
        mistake(
            Widget,
            vec![(g("grow"), Some(json!(99)))],
            "view.col[1].row[0].grow",
            "above the highest allowed, 20",
        ),
        mistake(
            Widget,
            vec![("/view/col/0", Some(json!({ "text": "x", "size": "Large" })))],
            "view.col[0].size",
            "not one of the allowed words",
        ),
        mistake(Widget, vec![("/icon", None)], "", "needs \"icon\""),
        mistake(
            Widget,
            vec![("/view/col/0/id", Some(json!("Bad Id")))],
            "view.col[0].id",
            "not written the way",
        ),
        mistake(
            Widget,
            vec![("/format", Some(json!(0)))],
            "format",
            "exactly 1",
        ),
        mistake(Widget, vec![("/view", Some(json!("x")))], "view", "is text"),
        mistake(
            Widget,
            vec![("/size/usual/height", Some(json!(100)))],
            "size.usual.height",
            "is less than the least (130)",
        ),
        // Rows that a setting finds
        mistake(
            Everything,
            vec![("/settings/4/auto", Some(json!("lab.itme")))],
            "settings[4].auto",
            "did you mean \"lab.item\"",
        ),
        mistake(
            Everything,
            vec![("/settings/4/auto", Some(json!("set.device")))],
            "settings[4].auto",
            "requires a source value",
        ),
        mistake(
            Everything,
            vec![("/settings/3/stays", Some(json!(true)))],
            "settings[3].stays",
            "only for a choice whose Auto",
        ),
        mistake(
            Everything,
            vec![("/settings/3/auto", Some(json!("lab.item")))],
            "settings[3].auto",
            "requires a single list row selection",
        ),
        mistake(
            Everything,
            vec![("/settings/13/key", Some(json!("rwo")))],
            "settings[13].key",
            "no field called \"rwo\"",
        ),
        mistake(
            Everything,
            vec![(
                "/view/col/0/note",
                Some(json!("{set.keys.{cpu.name}.title}")),
            )],
            "view.col[0].note",
            "a \"key\"",
        ),
        mistake(
            Everything,
            vec![(
                "/view/col/0/note",
                Some(json!("{set.icons.{cpu.name}.nmae}")),
            )],
            "view.col[0].note",
            "nmae",
        ),
        // Names and what they stand for
        mistake(
            Widget,
            vec![(g("gauge"), Some(json!("cpu.lod")))],
            "view.col[1].row[0].gauge",
            "did you mean \"cpu.load\"",
        ),
        mistake(
            Widget,
            vec![(g("gauge"), Some(json!("cpu.name")))],
            "view.col[1].row[0].gauge",
            "shows a number",
        ),
        mistake(
            Widget,
            vec![("/view/col/2/trend", Some(json!("cpu.name")))],
            "view.col[2].trend",
            "requires history",
        ),
        mistake(
            Widget,
            vec![("/view/col/0/note", Some(json!("{cpu.name@mean}")))],
            "view.col[0].note",
            "needs readings kept",
        ),
        mistake(
            Widget,
            vec![("/view/col/0/note", Some(json!("{cpu.name")))],
            "view.col[0].note",
            "never closed",
        ),
        mistake(
            Widget,
            vec![("/view/col/0/note", Some(json!("{cpu.load:wat}")))],
            "view.col[0].note",
            "not a way to write a value",
        ),
        mistake(
            Widget,
            vec![("/view/col/0/note", Some(json!("{this.name}")))],
            "view.col[0].note",
            "no value called \"this.name\"",
        ),
        mistake(
            Widget,
            vec![("/view/col/2/id", None)],
            "view.col[2].optional",
            "needs an \"id\"",
        ),
        mistake(
            Widget,
            vec![("/view/col/2/id", Some(json!("cpu-power")))],
            "view.col[2].id",
            "used twice",
        ),
        mistake(
            Widget,
            vec![("/view/col/1/tap", Some(json!({ "page": "next" })))],
            "view.col[1]",
            "\"box\": \"tile\"",
        ),
        mistake(
            Widget,
            vec![("/needs", Some(json!("cpu.load")))],
            "needs",
            "\"idle\"",
        ),
        // Names in settings, memory and lists
        mistake(
            Everything,
            vec![("/view/col/4/number", Some(json!("set.shw")))],
            "view.col[4].number",
            "did you mean \"set.show\"",
        ),
        mistake(
            Everything,
            vec![("/view/col/2/text", Some(json!("{my.pgae}")))],
            "view.col[2].text",
            "did you mean \"my.page\"",
        ),
        mistake(
            Everything,
            vec![("/view/col/0/note", Some(json!("{item.name}")))],
            "view.col[0].note",
            "only inside a repeat",
        ),
        mistake(
            Everything,
            vec![("/view/col/22/sort", Some(json!("-item.tmp")))],
            "view.col[22].sort",
            "did you mean \"item.temp\"",
        ),
        mistake(
            Everything,
            vec![("/details/title", Some(json!("{up.name}")))],
            "details.title",
            "no value called \"up.name\"",
        ),
        mistake(
            Everything,
            vec![("/view/col/6/number", Some(json!("this.games.{set.leagu}")))],
            "view.col[6].number",
            "did you mean \"set.league\"",
        ),
        // What an element needs its value to be
        mistake(
            Everything,
            vec![("/view/col/22/repeat", Some(json!("cpu.load")))],
            "view.col[22].repeat",
            "goes over a list",
        ),
        mistake(
            Everything,
            vec![("/view/col/18/at", Some(json!("when")))],
            "view.col[18].at",
            "have no \"when\"",
        ),
        mistake(
            Everything,
            vec![("/view/col/18/at", Some(json!("name")))],
            "view.col[18].at",
            "to be of type time",
        ),
        mistake(
            Everything,
            vec![("/view/col/7/gauge", Some(json!("my.page")))],
            "view.col[7].gauge",
            "needs a top",
        ),
        mistake(
            Everything,
            vec![("/view/col/31/image", Some(json!("cpu.load")))],
            "view.col[31].image",
            "shows a picture",
        ),
        mistake(
            Everything,
            vec![("/view/tint", Some(json!("cpu.load")))],
            "view.tint",
            "tints with a color",
        ),
        // Each option of a choice that fills in a whole name is one, as it is written.
        mistake(
            Everything,
            vec![("/view/tint", Some(json!("{set.league}")))],
            "view.tint",
            "no value called \"NHL\"",
        ),
        mistake(
            Everything,
            vec![("/view/col/15/optional", Some(json!("Clock")))],
            "view.col[15].optional",
            "used twice",
        ),
        mistake(
            Everything,
            vec![("/view/box", None)],
            "view",
            "needs \"box\": \"tile\"",
        ),
        // A choice that can be no surface
        mistake(
            Everything,
            vec![("/view/box", Some(json!("set.league")))],
            "view",
            "needs \"box\": \"tile\"",
        ),
        // Time zones: written out, by an option, and by its default
        mistake(
            Everything,
            vec![(
                "/view/col/0",
                Some(json!({ "text": "{lab.now}", "zone": "Oslo" })),
            )],
            "view.col[0].zone",
            "did you mean \"Europe/Oslo\"",
        ),
        mistake(
            Everything,
            vec![
                (
                    "/view/col/0",
                    Some(json!({ "text": "{lab.now}", "zone": "{set.where}" })),
                ),
                (
                    "/settings/0",
                    Some(
                        json!({ "type": "choice", "id": "where", "title": "Where", "default": "",
                        "options": [{ "value": "", "title": "Here" }, { "value": "Mars/Base", "title": "Mars" }] }),
                    ),
                ),
            ],
            "view.col[0].zone",
            "no time zone called \"Mars/Base\"",
        ),
        // Commands
        mistake(
            Everything,
            vec![("/view/col/39/do", Some(json!("lab.levl")))],
            "view.col[39].do",
            "did you mean \"lab.level\"",
        ),
        mistake(
            Everything,
            vec![("/view/col/39/with", Some(json!({})))],
            "view.col[39].with",
            "needs \"channel\"",
        ),
        mistake(
            Everything,
            vec![("/view/col/39/with/size", Some(json!(1)))],
            "view.col[39].with.size",
            "does not take \"size\"",
        ),
        // Scripts and drawings
        mistake(
            Everything,
            vec![("/view/col/42", Some(json!({ "draw": "spark" })))],
            "view.col[42].draw",
            "comes from a script",
        ),
        mistake(
            Drawn,
            vec![("/view", Some(json!({ "text": "x" })))],
            "script",
            "not both",
        ),
        mistake(Drawn, vec![("/reads", None)], "", "needs \"reads\""),
        mistake(
            Drawn,
            vec![("/layouts/main/col/0/draw", Some(json!("sparkle")))],
            "layouts.main.col[0].draw",
            "did you mean \"spark\"",
        ),
        // Settings, presets and arrangements
        mistake(
            Everything,
            vec![("/settings/2/default", Some(json!("XYZ")))],
            "settings[2].default",
            "not one of the options",
        ),
        mistake(
            Everything,
            vec![("/settings/1/default", Some(json!(50)))],
            "settings[1].default",
            "above the highest",
        ),
        mistake(
            Everything,
            vec![("/settings/1/default", Some(json!("five")))],
            "settings[1].default",
            "expected a number",
        ),
        mistake(
            Everything,
            vec![("/settings/0/type", Some(json!("swich")))],
            "settings[0].type",
            "did you mean \"switch\"",
        ),
        mistake(
            Everything,
            vec![("/settings/1/id", Some(json!("big")))],
            "settings[1].id",
            "used twice",
        ),
        mistake(
            Everything,
            vec![("/settings/9/id", Some(json!("badge2")))],
            "settings[9]",
            "never used",
        ),
        mistake(
            Everything,
            vec![("/settings/12/default/0/colour", Some(json!("x")))],
            "settings[12].default[0].colour",
            "no field called \"colour\"",
        ),
        mistake(
            Everything,
            vec![("/presets/0/settings/rows", Some(json!(99)))],
            "presets[0].settings.rows",
            "above the highest",
        ),
        mistake(
            Everything,
            vec![("/pick/1/if", Some(json!("cpu.load")))],
            "pick[1].if",
            "reads settings only",
        ),
        mistake(
            Everything,
            vec![(
                "/pick",
                Some(json!([{ "below": { "width": 9 }, "use": "small" }])),
            )],
            "layouts.wide",
            "never picked",
        ),
        mistake(
            Everything,
            vec![("/details/open", Some(json!("my.opne")))],
            "details.open",
            "did you mean \"my.open\"",
        ),
        mistake(
            Everything,
            vec![("/view/col/22/sort", Some(json!("set.league")))],
            "view.col[22].sort",
            "is not a field of the list",
        ),
        // Round one of the review
        mistake(
            Everything,
            vec![("/view/col/1/state", Some(json!("dangr")))],
            "view.col[1].state",
            "did you mean \"danger\"",
        ),
        mistake(
            Everything,
            vec![("/view/col/6/number", Some(json!("this.games.set.league}")))],
            "view.col[6].number",
            "a } without a {",
        ),
        mistake(
            Everything,
            vec![(
                "/view/col/6/number",
                Some(json!("this.games.{set.league}@min")),
            )],
            "view.col[6].number",
            "needs readings kept",
        ),
        mistake(
            Everything,
            vec![("/settings/11/default", Some(json!({ "do": "lab.levl" })))],
            "settings[11].default.do",
            "did you mean \"lab.level\"",
        ),
        mistake(
            Everything,
            vec![("/pick/1/if", Some(json!({ "value": "set.show" })))],
            "pick[1].if",
            "pick cannot read",
        ),
        mistake(
            Everything,
            vec![("/view/col/11/rings", Some(json!(["cpu.load", "my.page"])))],
            "view.col[11].rings",
            "needs a top",
        ),
        mistake(
            Everything,
            vec![("/view/col/26/columns/0/optional", Some(json!("Name")))],
            "view.col[26].columns[0].optional",
            "needs an \"id\"",
        ),
        // Themes
        mistake(
            Theme,
            vec![("/colors/accent", None)],
            "colors",
            "no \"accent\"",
        ),
        mistake(
            Theme,
            vec![("/styles/numbr", Some(json!({ "text": { "weight": 600 } })))],
            "styles.numbr",
            "did you mean \"number\"",
        ),
        mistake(
            Theme,
            vec![("/styles/card/box/fill", Some(json!("level")))],
            "styles.card.box.fill",
            "only where a value is drawn",
        ),
        mistake(
            Theme,
            vec![("/styles/card/box/fill", Some(json!("#ff0000")))],
            "styles.card.box.fill",
            "under colors only",
        ),
        mistake(
            Theme,
            vec![
                ("/colors/my-a", Some(json!("my-b"))),
                ("/colors/my-b", Some(json!("my-a"))),
            ],
            "colors.my-a",
            "pointing at itself",
        ),
        mistake(
            Theme,
            vec![("/styles/card/box/use", Some(json!("paper")))],
            "styles.card.box.use",
            "no box called \"paper\"",
        ),
        mistake(
            Theme,
            vec![(
                "/styles/title/vary",
                Some(json!([{ "pad": 1 }, { "pad": 2 }])),
            )],
            "styles.title.vary",
            "only the card can vary",
        ),
        mistake(
            Theme,
            vec![(
                "/fonts",
                Some(json!([{ "name": "body", "file": "nope.woff2" }])),
            )],
            "fonts[0].file",
            "fonts/nope.woff2",
        ),
        mistake(
            Theme,
            vec![(
                "/fonts",
                Some(json!([{ "name": "body", "file": "nope.woff2" }])),
            )],
            "fonts",
            "without credits",
        ),
        mistake(
            Theme,
            vec![(
                "/options",
                Some(
                    json!([{ "id": "depth", "title": "Depth", "default": 5, "choices": [{ "value": 1, "title": "a" }, { "value": 2, "title": "b" }] }]),
                ),
            )],
            "options[0].default",
            "not one of the choices",
        ),
        // A mistake inside one item of a list is reported at the item
        mistake(
            Theme,
            vec![(
                "/styles/card/box/fill",
                Some(json!(["card", { "pattern": "hatch" }])),
            )],
            "styles.card.box.fill[1]",
            "needs \"color\"",
        ),
        mistake(
            Theme,
            vec![("/styles/card/box/corners", Some(json!([1, 2, 3, "bad"])))],
            "styles.card.box.corners[3]",
            "does not fit",
        ),
        mistake(
            Widget,
            vec![(
                "/view/col/1/tap",
                Some(json!([{ "page": "a" }, { "pgae": "b" }])),
            )],
            "view.col[1].tap[1].pgae",
            "no action called \"pgae\"",
        ),
        // A misspelled element among ordinary fields
        mistake(
            Widget,
            vec![(
                "/view/col/0",
                Some(json!({ "guage": "cpu.load", "box": "tile", "grow": 1, "id": "a" })),
            )],
            "view.col[0].guage",
            "no element called \"guage\"",
        ),
        mistake(
            Widget,
            vec![(
                "/view/col/0",
                Some(json!({ "aaa": "x", "grow": 1, "bar": "cpu.load", "baar": 1 })),
            )],
            "view.col[0].baar",
            "did you mean \"bar\"",
        ),
        // A colour only a palette gives
        mistake(
            Theme,
            vec![
                ("/palettes/0/colors/my-sky", Some(json!("#88ccff"))),
                ("/styles/card/box/fill", Some(json!("my-sky"))),
            ],
            "styles.card.box.fill",
            "only in a palette",
        ),
        mistake(
            Theme,
            vec![("/styles/card/box/fill", Some(json!("{depth}")))],
            "styles.card.box.fill",
            "no option called \"depth\"",
        ),
        mistake(
            Theme,
            vec![("/background/drawing", Some(json!("{shape}")))],
            "background.drawing",
            "no option called \"shape\"",
        ),
        // Levels that go the wrong way
        mistake(
            Source,
            vec![(
                "/values/cpu.load/levels",
                Some(json!({ "lit": 90, "warning": 50 })),
            )],
            "values.cpu.load.levels",
            "have to climb",
        ),
        mistake(
            Source,
            vec![(
                "/values/cpu.load/levels",
                Some(json!({ "lit": 10, "danger": 90, "low": true })),
            )],
            "values.cpu.load.levels",
            "have to fall",
        ),
        mistake(
            Source,
            vec![(
                "/values/this.name",
                Some(json!({ "label": "x", "type": "text" })),
            )],
            "values.this.name",
            "\"this\" is reserved",
        ),
        mistake(
            Widget,
            vec![("/view/col/0/state", Some(json!("warnning")))],
            "view.col[0].state",
            "did you mean \"warning\"",
        ),
        // Sources
        mistake(
            Source,
            vec![("/values/cpu.load/max", Some(json!("cpu.mx")))],
            "values.cpu.load.max",
            "not a value of this source",
        ),
        mistake(
            Source,
            vec![("/values/cpu.load/step", Some(json!("cpu.stp")))],
            "values.cpu.load.step",
            "not a value of this source",
        ),
        mistake(
            Source,
            vec![("/values/cpu.name/step", Some(json!(1)))],
            "values.cpu.name.step",
            "only for numbers",
        ),
        mistake(
            Source,
            vec![("/values/cpu.name/history", Some(json!(true)))],
            "values.cpu.name.history",
            "only for numbers",
        ),
        mistake(
            Source,
            vec![(
                "/values/cpus/fields/parts",
                Some(
                    json!({ "type": "list", "key": "id", "fields": { "id": { "type": "id" }, "load": { "history": true } } }),
                ),
            )],
            "values.cpus.fields.parts.fields.load.history",
            "cannot store reading history",
        ),
        mistake(
            Source,
            vec![("/values/cpu.load/label", None)],
            "values.cpu.load",
            "needs a \"label\"",
        ),
    ];

    for (n, case) in cases.into_iter().enumerate() {
        let mut doc = original(case.file);
        for (pointer, to) in case.edits {
            edit(&mut doc, pointer, to);
        }
        let dir = package(n, case.file, &doc.to_string());
        let report = check_package_with(
            &dir,
            &lab(),
            &setup().folder(if matches!(case.file, File::Source) {
                Folder::Builtin
            } else {
                Folder::Package
            }),
        );
        let found = report.findings.iter().any(|f| {
            f.at.contains(case.at) && format!("{} {}", f.problem, f.fix).contains(case.text)
        });
        let _ = fs::remove_dir_all(dir.parent().expect("scratch root"));
        assert!(
            found,
            "case {n}: expected a finding at {:?} saying {:?}, got:\n{}",
            case.at,
            case.text,
            report.to_text()
        );
    }
}

/// A source with places is read for any place: weather.berlin.temp is weather.temp.
#[test]
fn a_place_is_any_word_in_the_middle_of_a_name() {
    let mut widget = original(File::Widget);
    edit(
        &mut widget,
        "/view/col/0/note",
        Some(json!("{weather.berlin.temp} {weather.temp}")),
    );
    let dir = package(400, File::Widget, &widget.to_string());
    let report = check_package(&dir, &setup());
    let _ = fs::remove_dir_all(dir.parent().expect("scratch root"));
    assert!(
        !report.to_text().contains("no value called"),
        "{}",
        report.to_text()
    );
}

/// One mistake in the fixture's plugin: a file of it changed, as JSON or as text, and the finding that says so.
struct Slip {
    file: &'static str,
    edits: Vec<(&'static str, Option<Value>)>,
    replace: Option<(&'static str, &'static str)>,
    at: &'static str,
    text: &'static str,
}

fn slip(
    file: &'static str,
    edits: Vec<(&'static str, Option<Value>)>,
    at: &'static str,
    text: &'static str,
) -> Slip {
    Slip {
        file,
        edits,
        replace: None,
        at,
        text,
    }
}

fn rewrite(
    file: &'static str,
    from: &'static str,
    to: &'static str,
    at: &'static str,
    text: &'static str,
) -> Slip {
    Slip {
        file,
        edits: Vec::new(),
        replace: Some((from, to)),
        at,
        text,
    }
}

#[test]
fn a_plugin_that_does_not_fit_itself_is_told_so() {
    let cases = vec![
        slip(
            "plugin/plugin.json",
            vec![(
                "/asks/status/get/overview",
                Some(json!("api/{key}/overview")),
            )],
            "asks.status.get.overview",
            "a secret is only for signing in",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/connections/1/fields/0/type", Some(json!("text")))],
            "connections[1].auth.bearer",
            "is not a secret",
        ),
        slip(
            "plugin/plugin.json",
            vec![(
                "/connections/0/auth/headers/Authorization",
                Some(json!("Token {usr}={key}")),
            )],
            "connections[0].auth.headers.Authorization",
            "did you mean \"user\"",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/asks/slow/after", Some(json!("stats")))],
            "asks.slow.after",
            "did you mean \"status\"",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/asks/status/after", Some(json!("slow")))],
            "asks.status.after",
            "comes after itself",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/commands/restart/refresh", Some(json!("satus")))],
            "commands.restart.refresh",
            "did you mean \"status\"",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/asks/account/connection", None)],
            "asks.account",
            "which connection type",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/connections/0/example", None)],
            "connections[0]",
            "has no \"example\"",
        ),
        slip(
            "plugin/plugin.json",
            vec![(
                "/commands/restart/send/path",
                Some(json!("api/nodes/{nod}/restart")),
            )],
            "commands.restart.send.path",
            "not one of the connection's fields",
        ),
        rewrite(
            "plugin/plugin.js",
            "export function account",
            "export function acount",
            "account",
            "has no exported function",
        ),
        rewrite(
            "plugin/plugin.js",
            "export function account",
            "export function acount",
            "acount",
            "which is not an ask",
        ),
        rewrite(
            "plugin/plugin.js",
            "place: fields.folder,",
            "places: fields.folder,",
            "status.places",
            "does not declare",
        ),
        rewrite(
            "plugin/plugin.js",
            "id: disk.serial,",
            "serial: disk.serial,",
            "slow.disks[0]",
            "missing item identifier \"id\"",
        ),
        slip(
            "dev/answer-box.json",
            vec![("/answers/api~1overview/cpu", Some(json!("high")))],
            "status",
            "not a number",
        ),
        slip(
            "dev/answer-box.json",
            vec![("/answers/api~1overview/cpu", Some(json!(5)))],
            "status.cpu",
            "outside 0 to 100",
        ),
        slip(
            "dev/answer-box.json",
            vec![("/answers/api~1overview/since", Some(json!(1_700_000_000)))],
            "status.since",
            "milliseconds since 1970",
        ),
        slip(
            "widgets/plugged/widget.json",
            vec![("/view/col/0", Some(json!({ "text": "{this.name}" })))],
            "view.col[0].text",
            "one for each connection",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/values/cpu/together", None)],
            "view.col[0].number",
            "\"together\"",
        ),
        slip(
            "widgets/plugged/widget.json",
            vec![("/view/col/0", Some(json!({ "text": "{pkg.cpu}" })))],
            "view.col[0].text",
            "no value called \"pkg.cpu\"",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/asks/status/get/overview", Some(json!("api/%2e%2e/x")))],
            "asks.status.get.overview",
            "behind a %",
        ),
        slip(
            "plugin/plugin.json",
            vec![(
                "/asks/status/then/node",
                Some(json!("http://evil.example/x")),
            )],
            "asks.status.then.node",
            "starts with a scheme",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/asks/status/then/node", Some(json!("api/{key}/x")))],
            "asks.status.then.node",
            "a secret is only for signing in",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/pictures", Some(json!(["snapshot/{key}"])))],
            "pictures[0]",
            "a secret is only for signing in",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/connections/0/auth/headers", Some(json!({ "Host": "x" })))],
            "connections[0].auth.headers.Host",
            "can't set the header",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/connections/1/address", Some(json!("https://nas.local")))],
            "connections[1].address",
            "network of the user's own",
        ),
        slip(
            "plugin/plugin.json",
            vec![(
                "/connections/1/address",
                Some(json!("https://nas.home.arpa.")),
            )],
            "connections[1].address",
            "network of the user's own",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/connections/0/fields/1/type", Some(json!("text")))],
            "connections[0].auth",
            "no secret field",
        ),
        rewrite(
            "plugin/plugin.js",
            "return last.status ? found : { ...found };",
            "found.probe = last.status.overview.name; return found;",
            "slow.probe",
            "does not declare",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/hosts", Some(json!(["https://203.0.113.5"])))],
            "hosts[0]",
            "not a public name",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/commands/restart/with/user", Some(json!("text")))],
            "commands.restart.with.user",
            "also a field of the connection",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/connections/0/title", Some(json!("Box\u{7}")))],
            "connections[0].title",
            "control character",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/pictures/1", Some(json!("api/items/a*/cover")))],
            "pictures[1]",
            "not a whole part",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/pictures/1", Some(json!("*/cover")))],
            "pictures[1]",
            "is its first",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/asks/vault/get/top/method", None)],
            "asks.vault.get.top",
            "is sent with POST",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/asks/vault/get/found/form/for", Some(json!("{password}")))],
            "asks.vault.get.found",
            "a secret is only for signing in",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/asks/parts/watches/0", Some(json!("part.*")))],
            "asks.parts.watches[0]",
            "did you mean \"parts.*\"",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/commands/pause/send/method", Some(json!("PUT")))],
            "commands.pause.send.form",
            "only sent with POST",
        ),
        slip(
            "plugin/plugin.json",
            vec![(
                "/connections/2/auth/session/path",
                Some(json!("api/login/{password}")),
            )],
            "connections[2].auth.session.path",
            "a secret is only for signing in",
        ),
        slip(
            "plugin/plugin.json",
            vec![("/connections/2/auth/session/cookie", None)],
            "connections[2].auth.session",
            "what comes back",
        ),
        slip(
            "plugin/plugin.json",
            vec![(
                "/connections/3/auth/session/query/_sid",
                Some(json!("{password}")),
            )],
            "connections[3].auth.session.query._sid",
            "holds the session",
        ),
        slip(
            "dev/answer-box.json",
            vec![("/fields/folder", Some(json!("other")))],
            "answers.api/other/extra",
            "nothing for it",
        ),
    ];
    for (n, case) in cases.into_iter().enumerate() {
        let dir = package(300 + n, File::Widget, &original(File::Widget).to_string());
        let root = dir.parent().expect("scratch root").to_path_buf();
        fs::remove_dir_all(dir.join("widgets")).expect("no widgets");
        for folder in ["plugin", "dev", "widgets/plugged"] {
            fs::create_dir_all(dir.join(folder)).expect("scratch folder");
            for file in fs::read_dir(everything().join(folder))
                .expect("fixture folder")
                .flatten()
            {
                fs::copy(file.path(), dir.join(folder).join(file.file_name())).expect("copied");
            }
        }
        let path = dir.join(case.file);
        let text = fs::read_to_string(&path).expect("a fixture file");
        let text = match case.replace {
            Some((from, to)) => {
                assert!(
                    text.contains(from),
                    "case {n}: {from:?} is not in {}",
                    case.file
                );
                text.replace(from, to)
            }
            None => {
                let mut doc: Value = serde_json::from_str(&text).expect("fixture JSON");
                for (pointer, to) in case.edits {
                    edit(&mut doc, pointer, to);
                }
                doc.to_string()
            }
        };
        fs::write(&path, text).expect("changed");
        let report = check_package(&dir, &setup());
        let found = report.findings.iter().any(|f| {
            f.at.contains(case.at) && format!("{} {}", f.problem, f.fix).contains(case.text)
        });
        let _ = fs::remove_dir_all(root);
        assert!(
            found,
            "case {n}: expected a finding at {:?} saying {:?}, got:\n{}",
            case.at,
            case.text,
            report.to_text()
        );
    }
}

/// What is filled into a path never leaves the place under the connection's address.
#[test]
fn a_filled_path_stays_under_the_address() {
    let base = url::Url::parse("https://box.example/api/").expect("an address");
    let fill = |template: &str, from: Value| {
        sidegrid_formats::fill_path(template, &from, &base).map(|(path, _)| path)
    };
    assert_eq!(
        fill("nodes/{a}/x", json!({ "a": "pve 1/2" })),
        Ok("nodes/pve%201%2F2/x".to_string())
    );
    for (template, from) in [
        ("nodes/{a}", json!({ "a": ".." })),
        ("nodes/{a}", json!({ "a": "%2E%2E" })),
        ("nodes/{a}", json!({ "a": "%252E%252E" })),
        ("nodes/{a}{b}", json!({ "a": ".", "b": "." })),
        ("nodes/.{a}", json!({ "a": "." })),
        ("nodes/{a}/x", json!({ "a": "../../admin" })),
        ("nodes/{a}/x", json!({ "a": "..\\\\admin" })),
        ("nodes/{a}", json!({ "a": "" })),
        ("nodes/{a}", json!({})),
    ] {
        assert!(fill(template, from.clone()).is_err(), "{template} {from}");
    }
}

#[test]
fn a_file_that_is_not_json_says_where() {
    let dir = package(
        100,
        File::Widget,
        "{\n  \"format\": 1,\n  \"title\": \"x\" \"icon\": \"cpu\"\n}",
    );
    let report = check_package(&dir, &setup());
    let _ = fs::remove_dir_all(dir.parent().expect("scratch root"));
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.problem.contains("line 3, column")),
        "{}",
        report.to_text()
    );
}

#[test]
fn the_folder_is_held_to_the_rules_of_a_package() {
    let dir = package(101, File::Widget, &original(File::Widget).to_string());
    fs::write(dir.join("widgets/cpu/look.css"), "a {}").expect("a stylesheet");
    fs::write(dir.join("notes.txt"), "x").expect("a stray file");
    fs::remove_file(dir.join("sidegrid.json")).expect("a manifest");
    let report = check_package(&dir, &setup());
    let text = report.to_text();
    let _ = fs::remove_dir_all(dir.parent().expect("scratch root"));
    for expected in [
        "a package has no CSS",
        "\"notes.txt\" is not part of a package",
        "has no sidegrid.json",
        "not part of a widget",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in:\n{text}");
    }
}

/// A time and a size nobody should be able to make the checker spend.
#[test]
fn long_chains_and_long_words_finish_quickly() {
    use sidegrid_formats::finding::Sink;
    let started = std::time::Instant::now();
    let mut colors = serde_json::Map::new();
    let mut boxes = serde_json::Map::new();
    for i in 0..20_000 {
        colors.insert(format!("my-a{i}"), json!(format!("my-a{}", i + 1)));
        boxes.insert(format!("b{i}"), json!({ "use": format!("b{}", i + 1) }));
    }
    colors.insert("my-a20000".into(), json!("accent"));
    for role in ["screen", "card", "text", "accent"] {
        colors.entry(role.to_string()).or_insert(json!("#000000"));
    }
    let word = "x".repeat(100_000);
    let doc = json!({
        "format": 1, "title": "Long", "colors": colors, "boxes": boxes,
        "styles": { "card": { "box": { "fill": word, "use": word } } },
    });
    // Past the schema's size caps, so the walk itself is what is being tried.
    let mut sink = Sink::new("theme.json");
    sidegrid_formats::theme::check(&doc, Path::new("."), None, &mut sink);
    assert!(sink.findings.len() <= 201);
    assert!(
        sink.findings
            .iter()
            .all(|f| f.problem.len() < 600 && f.fix.len() < 600)
    );

    // The same through a package, where the schema's caps are met first.
    let mut widget = original(File::Widget);
    edit(&mut widget, gauge_at(), Some(json!({ "gauge": word })));
    let dir = package(200, File::Widget, &widget.to_string());
    let report = check_package(&dir, &setup());
    let _ = fs::remove_dir_all(dir.parent().expect("scratch root"));
    assert!(report.errors() > 0);
    assert!(
        started.elapsed().as_secs() < 5,
        "took {:?}",
        started.elapsed()
    );
}

fn gauge_at() -> &'static str {
    "/view/col/1/row/0"
}

/// A link is never followed or read, and is an error.
#[test]
fn a_link_in_a_package_is_an_error_and_not_followed() {
    let outside = std::env::temp_dir().join(format!("sidegrid-outside-{}", std::process::id()));
    let _ = fs::remove_dir_all(&outside);
    fs::create_dir_all(&outside).expect("a folder outside");
    fs::write(outside.join("stray.css"), "a {}").expect("a file outside");

    let dir = package(300, File::Theme, &original(File::Theme).to_string());
    let link = dir.join("themes").join("classic").join("fonts");
    let made = if cfg!(windows) {
        std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&outside)
            .output()
            .is_ok_and(|o| o.status.success())
    } else {
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink(&outside, &link).is_ok();
        #[cfg(not(unix))]
        let made = false;
        made
    };
    if !made {
        println!("skipped: a link could not be made here");
    } else {
        let report = check_package(&dir, &setup());
        let text = report.to_text();
        assert!(text.contains("is a link"), "{text}");
        assert!(!text.contains("stray.css"), "followed the link:\n{text}");
        if cfg!(windows) {
            // Removes the junction, not what it points at.
            let _ = std::process::Command::new("cmd")
                .args(["/C", "rmdir"])
                .arg(&link)
                .output();
        }
    }
    let _ = fs::remove_dir_all(dir.parent().expect("scratch root"));
    assert!(outside.join("stray.css").exists(), "the target was touched");
    let _ = fs::remove_dir_all(&outside);
}

fn copy_all(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("scratch folder");
    for entry in fs::read_dir(from).expect("fixture folder").flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_all(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).expect("copied");
        }
    }
}

/// What a screen gets wrong: take the fixture's screen, change it, and expect a finding at `at` that says `text`.
#[test]
fn a_screen_that_names_what_is_not_there_or_lies_on_itself_is_found() {
    let main = "/pages/0/cards";
    type Edit = (String, Option<Value>);
    let cases: Vec<(Vec<Edit>, &str, &str)> = vec![
        (
            vec![(format!("{main}/2/at"), Some(json!([6, 0, 8, 3])))],
            "pages[0].cards[2].at",
            "in a grid of 12 columns",
        ),
        (
            vec![(format!("{main}/2/at"), Some(json!([0, 0, 6, 3])))],
            "pages[0].cards",
            "overlap",
        ),
        (
            vec![(format!("{main}/2/widget"), Some(json!("sidegrid/glanc")))],
            "pages[0].cards[2].widget",
            "did you mean \"glance\"",
        ),
        (
            vec![(format!("{main}/0/settings/rows"), Some(json!(50)))],
            "pages[0].cards[0].settings.rows",
            "above the highest",
        ),
        (
            vec![(format!("{main}/2/connection"), Some(json!("home")))],
            "pages[0].cards[2].connection",
            "omit the connection name",
        ),
        (
            vec![(format!("{main}/0/tap"), Some(json!({ "page": "extr" })))],
            "pages[0].cards[0].tap.page",
            "did you mean \"extra\"",
        ),
        (
            vec![(
                "/rules/0/when/all/0/value".into(),
                Some(json!("pkg.f3nn3x.everything.home.cpu")),
            )],
            "rules[0].when",
            "replace the connection name with *",
        ),
        (
            vec![("/pinned/1/at".into(), Some(json!([0, 0, 2, 2])))],
            "pinned[1]",
            "both \"edge\" and \"at\"",
        ),
        (
            vec![
                ("/pinned/0/rail/2/title".into(), None),
                ("/pinned/0/rail/2/key".into(), Some(json!("home"))),
            ],
            "pinned[0].rail[2]",
            "needs \"title\"",
        ),
        (
            vec![("/pinned/0/rail/3/wigdet".into(), Some(json!("a")))],
            "pinned[0].rail[3].wigdet",
            "no \"wigdet\"",
        ),
        (
            vec![("/pinned/0/size".into(), None)],
            "pinned[0]",
            "needs \"size\"",
        ),
        (
            vec![("/pages/1/under".into(), Some(json!("extra")))],
            "pages[1].under",
            "cannot be its own parent",
        ),
        (
            vec![("/pages/0/under".into(), Some(json!("extra")))],
            "pages[1].under",
            "only one page level",
        ),
        (
            vec![("/background/picture".into(), Some(json!("files/nope.webp")))],
            "background.picture",
            "no file",
        ),
        (
            vec![("/theme/options/depth".into(), Some(json!(7)))],
            "theme.options.depth",
            "not one of the choices",
        ),
        (
            vec![(format!("{main}/2/widget"), Some(json!("f3nn3x.zzz/x")))],
            "",
            "does not list",
        ),
        (
            vec![(format!("{main}/2/widget"), Some(json!("mine/desk")))],
            "",
            "can use their own",
        ),
        (
            vec![(
                format!("{main}/2/at"),
                Some(json!([i64::MAX, 0, i64::MAX, 1])),
            )],
            "pages[0].cards[2].at",
            "above the highest",
        ),
        (
            vec![("/background/picture".into(), Some(json!("mine/x.webp")))],
            "background.picture",
            "user's own pictures",
        ),
        (
            vec![(
                "/background/picture".into(),
                Some(json!("http://img.example.org/a.png")),
            )],
            "background.picture",
            "have to come over https",
        ),
        (
            vec![(
                "/background/picture".into(),
                Some(json!("https://img.example.org/{clock.day}.png")),
            )],
            "background.picture",
            "knows only what is written",
        ),
        (
            vec![(
                "/background/picture".into(),
                Some(json!("https://192.168.1.1/a.png")),
            )],
            "background.picture",
            "not a public name",
        ),
        (
            vec![(format!("{main}/0/settings/since"), Some(json!("bad")))],
            "pages[0].cards[0].settings.since",
            "is not a date and a time",
        ),
        (
            vec![(
                format!("{main}/0/settings/photo"),
                Some(json!("files/nope.webp")),
            )],
            "cards[0].settings.photo",
            "no file",
        ),
        (
            vec![
                ("/grid/columns".into(), Some(json!(96))),
                ("/grid/gap".into(), Some(json!(20))),
            ],
            "grid",
            "Minimum width and height are 8 px",
        ),
        (
            vec![("/pinned/2/pages".into(), Some(json!(["main"])))],
            "pinned[2]",
            "overlaps pinned item",
        ),
        (
            vec![(format!("{main}/0/values/cpu.load/min"), Some(json!(100)))],
            "values.cpu.load",
            "is not below",
        ),
        (
            vec![("/pinned/2/id".into(), Some(json!("everything")))],
            "pinned[2]",
            "used twice",
        ),
        (
            vec![("/pages/1/id".into(), Some(json!("main")))],
            "pages[1].id",
            "used twice",
        ),
        (
            vec![("/island/idle".into(), Some(json!(["time"])))],
            "island.values",
            "does not include \"values\"",
        ),
        (
            vec![("/island/rules/0/when".into(), Some(json!("!screen.locked")))],
            "island.rules[0].when",
            "is display-specific",
        ),
        (
            vec![(
                "/rules/0/when".into(),
                Some(json!({ "value": "cpu.load", "above": "cpu.load@mean" })),
            )],
            "rules[0].when.above",
            "is a summary of the readings",
        ),
        (
            vec![(
                "/island/values/0/value".into(),
                Some(json!("audio.microphone.input-a")),
            )],
            "island.values[0].value",
            "only on cards",
        ),
        (
            vec![(
                "/island/rules/0/open".into(),
                Some(json!({ "spectrum": "audio.microphone.input-a" })),
            )],
            "island.rules[0].open",
            "only on cards",
        ),
        (
            vec![(
                "/pages/0/badge".into(),
                Some(json!({ "value": "audio.microphone.input-a", "above": 5 })),
            )],
            "pages[0].badge",
            "only on cards",
        ),
        (
            vec![(
                "/pages/0/cards/0/when".into(),
                Some(json!({ "value": "gam.running", "is": true })),
            )],
            "pages[0].cards[0].when.value",
            "game.running",
        ),
        (
            vec![(
                "/rules/0/when".into(),
                Some(json!({ "value": "audio.microphone.input-a", "above": 5 })),
            )],
            "rules[0].when.value",
            "only on cards",
        ),
        (
            vec![("/island/rules/0/when".into(), Some(json!("gam.running")))],
            "island.rules[0].when",
            "did you mean \"game.running\"",
        ),
        (
            vec![(
                "/island/rules/0/when".into(),
                Some(json!({ "value": "game.running", "changes": true })),
            )],
            "island.rules[0]",
            "set a display duration",
        ),
        (
            vec![(
                "/rules/0/when".into(),
                Some(json!({ "value": "game.running", "changes": true })),
            )],
            "rules[0].when.changes",
            "is for alerts",
        ),
    ];
    for (n, (edits, at, text)) in cases.into_iter().enumerate() {
        let root =
            std::env::temp_dir().join(format!("sidegrid-screens-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dir = root.join("f3nn3x.everything");
        copy_all(&everything(), &dir);
        let path = dir.join("screens/all/screen.json");
        let mut doc = read(&path);
        for (pointer, to) in edits {
            edit(&mut doc, &pointer, to);
        }
        fs::write(&path, doc.to_string()).expect("changed");
        let report = check_package_with(&dir, &lab(), &setup());
        let found = report
            .findings
            .iter()
            .any(|f| f.at.contains(at) && format!("{} {}", f.problem, f.fix).contains(text));
        let _ = fs::remove_dir_all(&root);
        assert!(
            found,
            "case {n}: expected a finding at {at:?} saying {text:?}, got:\n{}",
            report.to_text()
        );
    }
}

/// The user can delete a screen that another one opens. Nobody deletes one of a package, so there it is a mistake.
#[test]
fn a_package_opens_no_screen_that_it_does_not_have() {
    let root = std::env::temp_dir().join(format!("sidegrid-no-screen-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let dir = root.join("f3nn3x.everything");
    copy_all(&everything(), &dir);
    let path = dir.join("screens/all/screen.json");
    let mut doc = read(&path);
    let to = json!({ "screen": "f3nn3x.everything/gone" });
    edit(&mut doc, "/pages/0/cards/0/tap", Some(to));
    fs::write(&path, doc.to_string()).expect("changed");
    let report = check_package_with(&dir, &lab(), &setup());
    let _ = fs::remove_dir_all(&root);
    let found = report
        .findings
        .iter()
        .find(|f| f.at.ends_with("tap.screen"));
    assert_eq!(found.map(|f| f.level), Some(Level::Error));
}

#[test]
fn a_package_that_changes_the_wallpaper_or_the_monitors_is_told_that_it_is_gone() {
    let root = std::env::temp_dir().join(format!("sidegrid-gone-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let dir = root.join("f3nn3x.everything");
    copy_all(&everything(), &dir);
    let path = dir.join("screens/all/screen.json");
    let mut doc = read(&path);
    let to = json!({ "do": "monitors.arrange", "with": { "arrangement": "m1" } });
    edit(&mut doc, "/pages/0/cards/0/tap", Some(to));
    fs::write(&path, doc.to_string()).expect("changed");
    let report = check_package_with(&dir, &lab(), &setup());
    let _ = fs::remove_dir_all(&root);
    let found = report.findings.iter().find(|f| f.at.ends_with("tap.do"));
    let found = found.expect("it is said");
    assert_eq!(found.level, Level::Error);
    assert!(found.problem.contains("is gone"), "{}", found.problem);
}

/// As a word, or with only a type, a parameter can be missing without its author having thought of it.
#[test]
fn a_command_says_what_it_can_do_without_where_it_sends_it() {
    let root = std::env::temp_dir().join(format!("sidegrid-without-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let dir = root.join("f3nn3x.everything");
    copy_all(&everything(), &dir);
    let path = dir.join("plugin/plugin.json");
    let old = read(&path);
    let sent = [
        (json!({ "path": "api/{word}/restart" }), "send.path"),
        (json!({ "path": "api/restart?box={word}" }), "send.path"),
        (
            json!({ "path": "api", "body": { "a": [{ "id": "{word}" }] } }),
            "send.body.a[0].id",
        ),
        (
            json!({ "path": "api", "body": { "id": "a{word}" } }),
            "send.body.id",
        ),
        (
            json!({ "path": "api", "form": { "id": "{word}" } }),
            "send.form.id",
        ),
    ];
    let cases = [
        (json!("text"), true),
        (json!({ "type": "text", "about": "A word." }), true),
        (json!({ "type": "text", "required": false }), false),
        (json!({ "type": "text", "required": true }), false),
    ];
    for (send, at) in sent {
        for (word, warns) in &cases {
            let mut doc = old.clone();
            doc["commands"]["pause"]["with"] = json!({ "word": word, "unused": "text" });
            doc["commands"]["pause"]["send"] = send.clone();
            doc["commands"]["pause"]["send"]["method"] = json!("POST");
            fs::write(&path, doc.to_string()).expect("changed");
            let report = check_package_with(&dir, &lab(), &setup());
            let of_command = |f: &&sidegrid_formats::Finding| f.at.starts_with("commands.pause");
            let found: Vec<_> = report.findings.iter().filter(of_command).collect();
            let found: Vec<_> = found.iter().map(|f| (f.at.as_str(), f.level)).collect();
            let at = format!("commands.pause.{at}");
            // Nothing in the address can be left out, whatever is said.
            let is_needed = at.ends_with("send.path") && word["required"] == false;
            let wanted = (*warns || is_needed).then_some((at.as_str(), Level::Warning));
            assert_eq!(
                found,
                wanted.into_iter().collect::<Vec<_>>(),
                "{word} {doc}"
            );
        }
    }
    let _ = fs::remove_dir_all(&root);
}

/// A theme can go, or lose a palette or an option, after the user chose it: that may not keep their screen from being saved. Nobody
/// takes one out of a package after it was checked, so there it is a mistake.
#[test]
fn a_theme_that_is_gone_stops_no_screen_of_the_user_and_every_one_of_a_package() {
    let choices = [
        (json!("sidegrid/gone"), "pages[0].theme"),
        (
            json!({ "use": "sidegrid/classic", "palette": "gone" }),
            "pages[0].theme.palette",
        ),
        (
            json!({ "use": "sidegrid/classic", "options": { "gone": 1 } }),
            "pages[0].theme.options.gone",
        ),
    ];
    let root = std::env::temp_dir().join(format!("sidegrid-no-theme-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let dir = root.join("f3nn3x.everything");
    copy_all(&everything(), &dir);
    let path = dir.join("screens/all/screen.json");
    let of_package = read(&path);
    let own = read(&builtin().join("screens/starter/screen.json"));
    let level = |findings: &[sidegrid_formats::Finding], at: &str| {
        let found = findings.iter().find(|f| f.at == at);
        found.map(|f| f.level)
    };
    for (choice, at) in choices {
        let with = |doc: &Value| {
            let mut doc = doc.clone();
            doc["pages"][0]["theme"] = choice.clone();
            doc
        };
        let found = check_document(&root, Place::Screen("desk"), &with(&own));
        assert_eq!(level(&found, at), Some(Level::Warning), "{found:?}");
        assert!(found.iter().all(|f| f.level != Level::Error), "{found:?}");
        fs::write(&path, with(&of_package).to_string()).expect("changed");
        let report = check_package_with(&dir, &lab(), &setup());
        let text = report.to_text();
        assert_eq!(level(&report.findings, at), Some(Level::Error), "{text}");
    }
    let _ = fs::remove_dir_all(&root);
}

/// Outside pictures of a screen are in the access list, and the built-in files have no use of the user's own.
#[test]
fn a_screen_picture_from_outside_is_listed_and_builtin_cannot_name_mine() {
    let root = std::env::temp_dir().join(format!("sidegrid-screens-pic-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let dir = root.join("f3nn3x.everything");
    copy_all(&everything(), &dir);
    let path = dir.join("screens/all/screen.json");
    let mut doc = read(&path);
    edit(
        &mut doc,
        "/background/picture",
        Some(json!("https://img.example.org/a.png")),
    );
    // A page the widget lets the user type is the screen's choice when its card fills it in.
    let widget = dir.join("widgets/all/widget.json");
    let typed = fs::read_to_string(&widget)
        .expect("the widget")
        .replace("https://example.com/{set.label}", "{set.label}");
    fs::write(&widget, typed).expect("changed");
    edit(
        &mut doc,
        "/pages/0/cards/0/settings/label",
        Some(json!("https://card.example/x")),
    );
    edit(
        &mut doc,
        "/pages/0/cards/2/widget",
        Some(json!("mine/desk")),
    );
    fs::write(&path, doc.to_string()).expect("changed");
    let report = check_package_with(&dir, &lab(), &setup());
    let builtin = check_package_with(&dir, &lab(), &setup().folder(Folder::Builtin));
    let _ = fs::remove_dir_all(&root);
    for wanted in ["pictures:img.example.org", "web:card.example"] {
        assert!(
            report.access.iter().any(|a| a.id == wanted),
            "{wanted} is not in {:?}",
            report.access
        );
    }
    assert!(
        builtin
            .findings
            .iter()
            .any(|f| f.problem.contains("can use their own")),
        "{}",
        builtin.to_text()
    );
}

fn state_fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/state")
}

/// What the files of `state/` get wrong: take the valid file, change it, and expect a finding at `at` that says `text`.
#[test]
fn the_state_files_are_clean_and_what_they_get_wrong_is_found() {
    let cases: Vec<(&str, Edits, &str, &str)> = vec![
        (
            "alerts",
            vec![("/alerts/0/notice", Some(json!({})))],
            "alerts[0]",
            "both \"when\" and \"notice\"",
        ),
        (
            "alerts",
            vec![("/alerts/2/notice", None)],
            "alerts[2]",
            "needs \"when\" or \"notice\"",
        ),
        (
            "alerts",
            vec![("/alerts/2/until", Some(json!("cpu.load")))],
            "alerts[2].until",
            "requires a value condition",
        ),
        (
            "alerts",
            vec![("/alerts/0/when/value", Some(json!("cpu.lode")))],
            "alerts[0].when.value",
            "did you mean \"cpu.load\"",
        ),
        (
            "alerts",
            vec![("/alerts/0/when/value", Some(json!("cpu.load@max")))],
            "alerts[0].when.value",
            "is a summary of the readings",
        ),
        (
            "alerts",
            vec![("/alerts/0/until/below", Some(json!("screen.brightness")))],
            "alerts[0].until.below",
            "is display-specific",
        ),
        (
            "alerts",
            vec![(
                "/alerts/0/when",
                Some(json!({ "value": "media.title", "is": ["x", "{screen.page}"] })),
            )],
            "alerts[0].when.is",
            "is display-specific",
        ),
        (
            "alerts",
            vec![(
                "/alerts/0/when",
                Some(json!({ "value": "media.title", "not": "{cpu.temp@max}" })),
            )],
            "alerts[0].when.not",
            "is a summary of the readings",
        ),
        (
            "alerts",
            vec![("/alerts/0/text", Some(json!("{notice.app}")))],
            "alerts[0].text",
            "has \"when\"",
        ),
        (
            "alerts",
            vec![("/alerts/0/text", Some(json!("{alert.valu}")))],
            "alerts[0].text",
            "did you mean \"alert.value\"",
        ),
        (
            "alerts",
            vec![("/quiet/to", Some(json!("22:00")))],
            "quiet",
            "identical start and end",
        ),
        (
            "alerts",
            vec![("/alerts/1/go/page", Some(json!("gam")))],
            "alerts[1].go.page",
            "did you mean \"game\"",
        ),
        (
            "alerts",
            vec![("/alerts/1/id", Some(json!("hot")))],
            "alerts[1].id",
            "used twice",
        ),
        (
            "scenes",
            vec![("/scenes/1/id", Some(json!("stream")))],
            "scenes[1].id",
            "used twice",
        ),
        (
            "scenes",
            vec![(
                "/scenes/2/when",
                Some(json!({ "value": "obs.streaming", "changes": true })),
            )],
            "scenes[2].when.changes",
            "is for alerts",
        ),
        (
            "scenes",
            vec![(
                "/scenes/2/when",
                Some(json!({ "all": ["obs.streaming", "!countdown.over"] })),
            )],
            "scenes[2].when",
            "a countdown of its own",
        ),
        (
            "scenes",
            vec![(
                "/scenes/2/steps/0/do",
                Some(json!({ "do": "programs.start", "with": { "program": "a" } })),
            )],
            "scenes[2].steps[0].do",
            "begins by itself changes only",
        ),
        (
            "scenes",
            vec![("/scenes/0/steps/0/do/do", Some(json!("obs.mix")))],
            "scenes[0].steps[0].do.do",
            "did you mean \"obs.mic\"",
        ),
        (
            "scenes",
            vec![(
                "/scenes/0/steps/4/do",
                Some(json!({ "keys": [{ "tap": { "page": "pc" } }] })),
            )],
            "scenes[0].steps[4].do",
            "cannot open more buttons",
        ),
        (
            "scenes",
            vec![(
                "/scenes/0/steps/4/do",
                Some(json!({ "do": "scenes.run", "with": { "scene": "empty" } })),
            )],
            "scenes[0].steps[4].do",
            "cannot run another scene",
        ),
        (
            "scenes",
            vec![("/scenes/0/steps/4/do", Some(json!({ "full": 5 })))],
            "scenes[0].steps[4].do",
            "fill the display",
        ),
        (
            "scenes",
            vec![(
                "/scenes/0/steps/4/do",
                Some(json!({ "do": "scenes.stop", "with": { "scene": "empty" } })),
            )],
            "scenes[0].steps[4].do",
            "cannot stop another scene",
        ),
        (
            "scenes",
            vec![(
                "/scenes/0/steps/4/do",
                Some(json!({ "do": "scenes.back", "with": { "scene": "empty" } })),
            )],
            "scenes[0].steps[4].do",
            "cannot put back",
        ),
        (
            "scenes",
            vec![(
                "/scenes/0/steps/4/do",
                Some(json!({ "do": "programs.start", "with": { "program": "{obs.scene}" } })),
            )],
            "scenes[0].steps[4].do",
            "the program or the game outright",
        ),
        (
            "scenes",
            vec![(
                "/scenes/0/steps/4/do",
                Some(json!({ "do": "games.start", "with": { "game": "{obs.scene}" } })),
            )],
            "scenes[0].steps[4].do",
            "the program or the game outright",
        ),
        (
            "scenes",
            vec![(
                "/scenes/0/steps/2/do/with/channel",
                Some(json!("a {audio.id}")),
            )],
            "scenes[0].steps[2].do",
            "stands alone",
        ),
        (
            "connections",
            vec![("/connections/0/fields/password", Some(json!("abc")))],
            "connections[0].fields.password",
            "secret value",
        ),
        (
            "connections",
            vec![(
                "/connections/0/address",
                Some(json!("https://good.example@other.example/")),
            )],
            "connections[0].address",
            "other.example",
        ),
        (
            "displays",
            vec![("/displays/0/page", Some(json!("gam")))],
            "displays[0].page",
            "did you mean \"game\"",
        ),
        (
            "displays",
            vec![("/displays/0/screen", Some(json!("sidegrid/starer")))],
            "displays[0].screen",
            "did you mean \"starter\"",
        ),
        // What names something that isn't there, or is a widget's own.
        (
            "displays",
            vec![("/displays/0/gestures/two/up/page", Some(json!("gam")))],
            "displays[0].gestures.two.up.page",
            "did you mean \"game\"",
        ),
        (
            "displays",
            vec![(
                "/displays/0/gestures/three/tap/do",
                Some(json!("timer.star")),
            )],
            "displays[0].gestures.three.tap.do",
            "did you mean \"timer.start\"",
        ),
        (
            "displays",
            vec![(
                "/displays/0/gestures/three/tap",
                Some(json!({ "remember": { "open": 1 } })),
            )],
            "displays[0].gestures.three.tap.remember.open",
            "remembers nothing",
        ),
        // Said, and no error: the step is left out when the file is read.
        (
            "scenes",
            vec![(
                "/scenes/0/steps/4/do",
                Some(json!({ "do": "wallpaper.set", "with": { "picture": "mine/harbour.jpg" } })),
            )],
            "scenes[0].steps[4].do",
            "this step is left out",
        ),
        (
            "settings",
            vec![(
                "/network/data/address",
                Some(json!("http://a:b@host.example/")),
            )],
            "network.data.address",
            "host.example",
        ),
    ];
    let clean = |root: &Path| check_state(root);
    let fresh = |n: usize| {
        let root = std::env::temp_dir().join(format!("sidegrid-state-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        copy_all(&state_fixtures(), &root.join("state"));
        root
    };
    let root = fresh(999);
    let report = clean(&root);
    let _ = fs::remove_dir_all(&root);
    assert!(report.findings.is_empty(), "{}", report.to_text());
    for (n, (file, edits, at, text)) in cases.into_iter().enumerate() {
        let root = fresh(n);
        let path = root.join(format!("state/{file}.json"));
        let mut doc = read(&path);
        for (pointer, to) in edits {
            edit(&mut doc, pointer, to);
        }
        fs::write(&path, doc.to_string()).expect("changed");
        let report = clean(&root);
        let _ = fs::remove_dir_all(&root);
        let found = report
            .findings
            .iter()
            .any(|f| f.at.contains(at) && format!("{} {}", f.problem, f.fix).contains(text));
        assert!(
            found,
            "case {n}: expected a finding at {at:?} saying {text:?}, got:\n{}",
            report.to_text()
        );
    }
}

/// The colours of a theme as the page works them out: the same cases as `web` runs, made by the page's own rules.
#[test]
fn colours_are_worked_out_as_the_page_does() {
    let cases = read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/cases/colors.json"));
    for case in cases.as_array().expect("a list of cases") {
        let name = &case["name"];
        let raw = case["colors"].as_object().expect("colors");
        let resolved = contrast::resolve(raw).expect("a theme with its four colours");
        assert_eq!(json!(resolved.colors), case["expect"]["colors"], "{name}");
        let nudges: Vec<Value> = resolved
            .nudges
            .iter()
            .map(|n| json!({ "role": n.role, "was": n.was, "now": n.now, "had": n.had }))
            .collect();
        assert_eq!(json!(nudges), case["expect"]["nudges"], "{name}");
        if let Some(on) = case.get("readOn") {
            let moved = contrast::read_on(
                &resolved.colors,
                on["background"].as_str().expect("a background"),
                on["need"].as_f64().expect("a need"),
            );
            assert_eq!(
                json!(moved),
                on["expect"],
                "{name}: read on {}",
                on["background"]
            );
        }
    }
}

/// The colours of a card or of the user that stand for none in a theme: the page keeps what is below, and the checker says which.
#[test]
fn colours_that_are_none_are_told_as_the_page_does() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/cases/recolored.json");
    for case in read(&cases).as_array().expect("a list of cases") {
        let map = |key: &str| case[key].as_object().expect("colours");
        let lost = contrast::lost(map("colors"), map("over"));
        assert_eq!(json!(lost), case["lost"], "{}", case["name"]);
        // What an export writes into the theme is what a page makes of it.
        let laid = contrast::laid(map("colors"), map("over"));
        let colors = contrast::resolve(&laid).expect("four colours").colors;
        for (name, color) in map("expect") {
            assert_eq!(json!(colors.get(name)), *color, "{name}: {}", case["name"]);
        }
    }
    let screen = json!({
        "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic",
        "pages": [{ "id": "one", "title": "One", "cards": [{
            "id": "cpu", "widget": "sidegrid/cpu", "at": [0, 0, 4, 2],
            "colors": { "accent": "danger", "text": "my-sun", "card": "my-nothing", "lit": "on", "on": "lit" }
        }] }]
    });
    let found = check_document(&std::env::temp_dir(), Place::Screen("desk"), &screen);
    let at: Vec<&str> = found.iter().map(|f| f.at.as_str()).collect();
    let of = |name: &str| format!("pages[0].cards[0].colors.{name}");
    assert_eq!(at, [of("card"), of("lit"), of("on")], "{found:?}");
}

/// One file of the fixture theme, written over, and what the finding about it says.
struct Fault {
    file: &'static str,
    text: String,
    says: &'static str,
}

fn fault(file: &'static str, text: impl Into<String>, says: &'static str) -> Fault {
    Fault {
        file,
        text: text.into(),
        says,
    }
}

/// Drawings, effects and files that hold what they must not, hostile ones too. Each is the fixture with one file replaced.
#[test]
fn drawings_effects_and_files_that_break_the_rules_are_found() {
    let svg = |body: &str| format!(r#"<svg viewBox="0 0 10 10">{body}</svg>"#);
    let effect = |body: &str| format!("export default fx => {{\n  {body}\n}};\n");
    let dial = fs::read_to_string(everything().join("themes/all/drawings/dial.svg")).expect("dial");
    let fixture_theme =
        fs::read_to_string(everything().join("themes/all/theme.json")).expect("the theme");
    let faults = vec![
        fault(
            "drawings/frame.svg",
            r#"<?xml version="1.0"?><!DOCTYPE svg [<!ENTITY a "x"><!ENTITY b "&a;&a;&a;&a;">]><svg viewBox="0 0 10 10">&b;</svg>"#,
            "no DTD",
        ),
        fault(
            "drawings/frame.svg",
            svg("<script>alert(1)</script>"),
            "<script> is not allowed",
        ),
        fault(
            "drawings/frame.svg",
            r#"<svg viewBox="0 0 1000000000 1000000000"/>"#,
            "larger than 20000",
        ),
        fault(
            "drawings/frame.svg",
            svg(&format!("{}{}", "<g>".repeat(200), "</g>".repeat(200))),
            "deep",
        ),
        fault(
            "drawings/frame.svg",
            svg(r#"<path d="M0 0" fill="url(https://example.com/x)"/>"#),
            "is not url(#id)",
        ),
        fault(
            "drawings/frame.svg",
            svg(&"<g/>".repeat(6000)),
            "more than 5000 elements",
        ),
        fault(
            "drawings/frame.svg",
            svg(r##"<rect width="4" height="4" fill="#ff0000"/>"##),
            "written out",
        ),
        fault(
            "drawings/dial.svg",
            dial.replace(r#"data-show="danger""#, r#"data-show="dangr""#),
            "not a state",
        ),
        fault(
            "drawings/dial.svg",
            dial.replace("data-slot=\"number\"", "data-slot=\"label\""),
            "no slot for the number",
        ),
        fault(
            "effects/rain.js",
            effect("fx.frame(() => {\n    nothing.here();\n  });"),
            "nothing is not defined (line 3)",
        ),
        fault(
            "effects/rain.js",
            effect(
                "fx.frame((t, dt, g) => { if (Math.floor(t / 33) % 2) g.rect(0, 0, 1280, 720, { fill: \"text\" }); });",
            ),
            "turns between light and dark",
        ),
        // In the colour of the card it may lie over: over anything else it is seen.
        fault(
            "effects/rain.js",
            effect(
                "fx.frame((t, dt, g) => { if (Math.floor(t / 66) % 2) g.rect(0, 0, 1280, 720, { fill: \"card\" }); });",
            ),
            "turns between light and dark",
        ),
        // One half goes light while the other goes dark.
        fault(
            "effects/rain.js",
            effect(
                "fx.frame((t, dt, g) => g.rect(Math.floor(t / 66) % 2 * 640, 0, 640, 720, { fill: \"text\" }));",
            ),
            "turns between light and dark",
        ),
        // Small ones, each in its own time, that are more than a quarter only together.
        fault(
            "effects/rain.js",
            effect(
                "fx.frame((t, dt, g) => { const on = Math.floor(t / 66) % 2; for (const x of on ? [0, 320] : [640]) g.rect(x, 0, 160, 720, { fill: \"text\" }); });",
            ),
            "turns between light and dark",
        ),
        fault(
            "effects/rain.js",
            effect("Object.prototype.toJSON = () => 'x';"),
            "stopped",
        ),
        fault(
            "effects/rain.js",
            effect(
                "fx.frame((t, dt, g) => { for (let i = 0; i < 200; i++) g.circle(i, 5, 2, { fill: \"accent\" }); });",
            ),
            "200 things are drawn at once",
        ),
        fault("drawings/frame.svg", svg("<!-- <script> -->"), "comment"),
        fault(
            "drawings/frame.svg",
            r#"<?xml-stylesheet href="x.css"?><svg viewBox="0 0 10 10"/>"#,
            "processing instruction",
        ),
        fault("drawings/frame.svg", svg("<![CDATA[x]]>"), "CDATA"),
        fault(
            "drawings/frame.svg",
            r#"<svg:svg xmlns:svg="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><svg:rect/></svg:svg>"#,
            "prefix",
        ),
        fault(
            "drawings/frame.svg",
            svg(r#"<path d="M0 0" mask="url(#nope)"/>"#),
            "no id \"nope\"",
        ),
        fault(
            "drawings/frame.svg",
            svg(r#"<mask id="m"><rect width="4" height="4" mask="url(#m)"/></mask>"#),
            "no mask inside",
        ),
        fault(
            "drawings/frame.svg",
            svg(r#"<path d="M0 0L5 5" stroke="line" stroke-dasharray="0.1 0.1"/>"#),
            "lengths of at least",
        ),
        fault(
            "drawings/frame.svg",
            svg(r#"<path d="M0 0L5 5" fill="red"/>"#),
            "is a named colour, and it is #ff0000",
        ),
        fault("drawings/extra.SVG", svg(""), "in small letters"),
        fault(
            "drawings/frame.svg",
            svg(&format!(
                "<mask id=\"m\">{}</mask>{}",
                "<rect width=\"1\" height=\"1\"/>".repeat(4000),
                "<rect width=\"9\" height=\"9\" fill=\"accent\" mask=\"url(#m)\"/>".repeat(6)
            )),
            "clip paths and patterns draw",
        ),
        fault(
            "drawings/frame.svg",
            svg(&format!(
                "<clipPath id=\"c\"><path d=\"M0 0{}\"/></clipPath>{}",
                "L1 1".repeat(15_000),
                "<rect width=\"9\" height=\"9\" fill=\"accent\" clip-path=\"url(#c)\"/>"
                    .repeat(1_200)
            )),
            "clip paths and patterns draw",
        ),
        fault(
            "drawings/frame.svg",
            svg(&format!(
                "<pattern id=\"p\" width=\"2\" height=\"2\" patternUnits=\"userSpaceOnUse\">{}</pattern>{}",
                "<circle r=\"0.1\" fill=\"accent\"/>".repeat(4_000),
                "<rect width=\"9\" height=\"9\" fill=\"url(#p)\"/>".repeat(900)
            )),
            "clip paths and patterns draw",
        ),
        fault(
            "drawings/frame.svg",
            svg(
                &r#"<line x2="9" stroke="line" stroke-dasharray="0.5" pathLength="100000"/>"#
                    .repeat(230),
            ),
            "pathLength beside a dash",
        ),
        fault(
            "drawings/frame.svg",
            svg(
                r#"<rect width="100%" height="100%" stroke="line" stroke-dasharray="0.5"/>"#
                    .repeat(800)
                    .as_str(),
            ),
            "dashed lines make",
        ),
        fault(
            "drawings/frame.svg",
            svg(r#"<path d="M0 0H100000" stroke="line" stroke-dasharray="1"/>"#),
            "dashed lines make",
        ),
        fault(
            "drawings/frame.svg",
            svg(&r#"<g onclick="x"/>"#.repeat(300)),
            "more errors, which are not listed",
        ),
        fault("drawings/frame.svg", svg("<svg/>"), "inside the drawing"),
        fault(
            "drawings/frame.svg",
            svg("<title><g/></title>"),
            "holds text only",
        ),
        fault(
            "drawings/frame.svg",
            svg(r#"<path d="M0 0" fill="my-UPPER"/>"#),
            "not a name of your own",
        ),
        fault(
            "drawings/frame.svg",
            r#"<svg xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" viewBox="0 0 1 1"><g inkscape:label="x"/></svg>"#,
            "save it as Plain SVG",
        ),
        fault(
            "drawings/dial.svg",
            dial.replace("pulse 2", "pulse 0.2"),
            "at least 1",
        ),
        fault(
            "theme.json",
            fixture_theme.replace("\"paper.png\"", "\"Paper.png\""),
            "by exactly that name",
        ),
        // An effect that changes the built-ins still gets what it did said.
        fault(
            "effects/rain.js",
            effect(
                "Math.max = () => 0; Array.prototype.push = () => 0; JSON.stringify = () => '{}'; String.prototype.slice = () => ''; Set.prototype.add = () => 0;\n  fx.frame((t, dt, g) => { if (Math.floor(t / 33) % 2) g.rect(0, 0, 1280, 720, { fill: \"text\" }); });",
            ),
            "turns between light and dark",
        ),
        fault("fonts/body.woff2", "this is not a font", "not a woff2"),
        fault("images/paper.png", "this is not a picture", "is not one"),
    ];
    for (n, case) in faults.iter().enumerate() {
        let root = std::env::temp_dir().join(format!("sidegrid-faults-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dir = root.join("f3nn3x.everything");
        copy_all(&everything(), &dir);
        fs::write(dir.join("themes/all").join(case.file), &case.text).expect("the replaced file");
        let report = check_package_with(&dir, &lab(), &setup());
        let _ = fs::remove_dir_all(&root);
        let file = format!("themes/all/{}", case.file);
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.file == file && f.problem.contains(case.says)),
            "case {n}: expected a finding in {file} saying {:?}, got:\n{}",
            case.says,
            report.to_text()
        );
    }
}

/// A key written twice in one object is not read: another reader might take the other one.
#[test]
fn a_key_written_twice_is_an_error() {
    let root = std::env::temp_dir().join(format!("sidegrid-twice-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("state")).expect("scratch folder");
    fs::write(
        root.join("state/settings.json"),
        r#"{"format":1,"look":{"zoom":90,"zoom":120}}"#,
    )
    .expect("a file");
    let report = check_state(&root);
    let _ = fs::remove_dir_all(&root);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.at == "look" && f.problem.contains("\"zoom\" is written twice")),
        "{}",
        report.to_text()
    );
}

/// What the user changed in a theme is held to its format, and what the theme no longer has makes it wait.
#[test]
fn changes_that_no_longer_fit_wait_instead_of_failing() {
    let root = std::env::temp_dir().join(format!("sidegrid-changes-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let mine = root.join("mine");
    let folder = mine.join("changes/f3nn3x.everything");
    fs::create_dir_all(&folder).expect("scratch folder");
    let write = |theme: &str, doc: Value| {
        fs::write(folder.join(format!("{theme}.json")), doc.to_string()).expect("a changes file");
    };
    write(
        "all",
        json!({
            "format": 1,
            "theme": "f3nn3x.everything/all",
            "colors": { "": { "my-brass": "#ccaa44", "my-gone": "#ffffff" }, "midnight": { "accent": "#00aa88" } },
            "boxes": { "paper": { "corners": 4 }, "vanished": { "corners": 2 } },
            "hide": ["card/corner", "card/gone"],
            "effects": { "off": ["Rain", "scanlines", "Gone rain"] },
        }),
    );
    write(
        "broken",
        json!({ "format": 1, "theme": "f3nn3x.everything/broken", "font": 3 }),
    );
    let given = Known::load(&everything());
    let setup = setup().folder(Folder::Mine);
    let report = sidegrid_formats::check_with(&mine, &[], &given, &setup);
    let text = report.to_text();
    for waits in [
        "no colour called \"my-gone\"",
        "no palette called \"midnight\"",
        "no box called \"vanished\"",
        "no ornament called \"card/gone\"",
        "no effect called \"Gone rain\"",
    ] {
        assert!(text.contains(waits), "{waits}:\n{text}");
    }
    assert!(
        !text.contains("\"my-brass\"")
            && !text.contains("card/corner")
            && !text.contains("\"Rain\"")
            && !text.contains("\"scanlines\""),
        "{text}"
    );
    assert_eq!(report.errors(), 1, "{text}");
    assert!(
        text.contains("changes/f3nn3x.everything/broken.json"),
        "{text}"
    );
    // Without the theme to look at, nothing waits.
    let alone = check_with(&mine, &[], &[], &setup);
    assert!(!alone.to_text().contains("waits"), "{}", alone.to_text());
    let _ = fs::remove_dir_all(&root);
}

/// The file as a plain SVG: comments, what is written in it, editors' leftovers and ids nothing uses are gone, and the rest is written
/// again the same.
#[test]
fn a_drawing_is_written_clean_and_stays_the_same() {
    let messy = r##"<?xml version="1.0"?>
<!-- made by an editor -->
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" xml:space="preserve" version="1.1" viewBox="0 0 10 10" role="img" aria-label="x" id="top">
  <defs><linearGradient id="a"><stop offset="0" stop-color="accent"/><stop offset="1" stop-color="my-sun"/></linearGradient></defs>
  <path id="p" data-name="Layer 1" d="M0 0L5 5" fill="url('#a')" stroke="none"/>
  <title>A "line" &amp; more</title>
</svg>"##;
    let once = sidegrid_formats::drawing::clean(messy, Kind::Other).expect("a drawing that reads");
    assert_eq!(
        once,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><defs><linearGradient id="a"><stop offset="0" stop-color="accent"/><stop offset="1" stop-color="my-sun"/></linearGradient></defs><path d="M0 0L5 5" fill="url(#a)" stroke="none"/></svg>"#
    );
    assert_eq!(
        sidegrid_formats::drawing::clean(&once, Kind::Other).as_deref(),
        Ok(once.as_str())
    );
    assert!(
        sidegrid_formats::drawing::clean(r#"<svg viewBox="0 0 1 1"><script/></svg>"#, Kind::Other)
            .is_err()
    );
}

/// The worst a theme can hand over is still checked at once: a full drawing, and colours that are mixes of mixes.
#[test]
fn a_full_drawing_and_a_deep_chain_of_colours_are_checked_quickly() {
    let rects = r#"<rect x="1" y="2" width="3" height="4" fill="accent"/>"#.repeat(4_000);
    let svg = format!(r#"<svg viewBox="0 0 100 100">{rects}</svg>"#);
    let started = std::time::Instant::now();
    let mut sink = sidegrid_formats::finding::Sink::new("big.svg");
    let all = std::collections::BTreeSet::from(["accent".to_string()]);
    sidegrid_formats::drawing::check(&svg, Kind::Other, &all, &mut sink);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );

    let mut theme = original(File::Theme);
    let mut colors = serde_json::Map::new();
    colors.insert("my-c0".into(), json!("#336699"));
    for i in 1..40 {
        colors.insert(
            format!("my-c{i}"),
            json!({ "from": format!("my-c{}", i - 1), "toward": format!("my-c{}", i - 1), "by": 50 }),
        );
    }
    let all = theme["colors"].as_object_mut().expect("colors");
    all.extend(colors);
    let started = std::time::Instant::now();
    let dir = package(500, File::Theme, &theme.to_string());
    let report = check_package(&dir, &setup());
    let _ = fs::remove_dir_all(dir.parent().expect("scratch root"));
    assert!(
        started.elapsed() < std::time::Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
    assert!(
        report.to_text().contains("more than 24 steps deep"),
        "{}",
        report.to_text()
    );
}

/// An effect may be written any way the engine's loader reads as a default export.
#[test]
fn an_effect_may_export_its_function_any_way_a_module_can() {
    let forms = [
        "\u{feff}export default fx => {};",
        "const f = fx => {};\nexport { f as default };",
        "  export default function again(fx) { if (!fx) again(fx); }",
        "// export default 1\n/* export default 2 */\nexport default fx => {};",
        "class X {}\nX.prototype.toString = () => 'x';\nexport default fx => { fx.cards.sort(); fx.cards.length = 0; fx.frame(() => {}); };",
    ];
    for (n, form) in forms.iter().enumerate() {
        let root = std::env::temp_dir().join(format!("sidegrid-forms-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dir = root.join("f3nn3x.everything");
        copy_all(&everything(), &dir);
        fs::write(dir.join("themes/all/effects/rain.js"), form).expect("an effect");
        let report = check_package_with(&dir, &lab(), &setup());
        let _ = fs::remove_dir_all(&root);
        assert_eq!(report.errors(), 0, "form {n}:\n{}", report.to_text());
    }
}

/// Whatever is written clean reads again as the same file, for everything Sidegrid brings and for what editors write.
#[test]
fn what_is_written_clean_is_the_same_when_written_again() {
    let mut files: Vec<(String, Kind)> = Vec::new();
    let classic = builtin().join("themes/classic/drawings");
    for entry in fs::read_dir(&classic).expect("drawings").flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let kind = Kind::of(name.trim_end_matches(".svg"), &Default::default());
        files.push((fs::read_to_string(entry.path()).expect("a drawing"), kind));
    }
    for entry in fs::read_dir(builtin().join("icons"))
        .expect("icons")
        .flatten()
    {
        if entry.path().extension().is_some_and(|e| e == "svg") {
            files.push((
                fs::read_to_string(entry.path()).expect("an icon"),
                Kind::Icon,
            ));
        }
    }
    files.push((
        "<svg viewBox=\"0 0 4 4\" x=\"3\" y=\"2\" width=\"40px\" baseProfile=\"full\"><title>a\nb\tc</title><path d=\" M 0 0 L 4 4 \" fill=\"url(&quot;#g&quot;)\" stroke=\"accent\" id=\"x\"/><linearGradient id=\"g\"><stop offset=\"0\" stop-color=\"#fff\"/></linearGradient></svg>"
            .to_string(),
        Kind::Other,
    ));
    for (n, (text, kind)) in files.iter().enumerate() {
        let once = sidegrid_formats::drawing::clean(text, *kind)
            .unwrap_or_else(|f| panic!("file {n} does not clean: {f:?}"));
        assert_eq!(
            sidegrid_formats::drawing::clean(&once, *kind).as_deref(),
            Ok(once.as_str()),
            "file {n}"
        );
    }
}

/// A theme whose options have more values in use than can be tried is told so, and never passes.
#[test]
fn too_many_option_values_to_try_is_an_error() {
    let mut theme = original(File::Theme);
    let ids: Vec<String> = (b'a'..=b'p').map(|c| (c as char).to_string()).collect();
    theme["options"] = json!(
        ids.iter()
            .map(|id| json!({
                "id": id, "title": id, "default": "1",
                "choices": (1..=12).map(|n| json!({ "value": n.to_string(), "title": n.to_string() })).collect::<Vec<_>>()
            }))
            .collect::<Vec<_>>()
    );
    theme["palettes"] = json!(
        (0..3)
            .map(|p| json!({
                "id": format!("p{p}"), "title": "P",
                "values": ids.iter().map(|id| (id.clone(), json!(format!("x{p}")))).collect::<serde_json::Map<_, _>>()
            }))
            .collect::<Vec<_>>()
    );
    theme["about"] = json!(ids.iter().map(|id| format!("{{{id}}}")).collect::<String>());
    let dir = package(600, File::Theme, &theme.to_string());
    let report = check_package(&dir, &setup());
    let _ = fs::remove_dir_all(dir.parent().expect("scratch root"));
    assert!(
        report.to_text().contains("values to try"),
        "{}",
        report.to_text()
    );
    assert!(report.errors() > 0);
}

/// 24,000 attributes on one element are refused before they are read, and quickly.
#[test]
fn a_great_many_bad_attributes_on_one_element_are_stopped_early() {
    let attributes: String = (0..24_000).map(|i| format!(" a{i:x}=\"\"")).collect();
    let svg = format!(r#"<svg viewBox="0 0 10 10"><g{attributes}/></svg>"#);
    let started = std::time::Instant::now();
    let mut sink = sidegrid_formats::finding::Sink::new("many.svg");
    sidegrid_formats::drawing::check(&svg, Kind::Other, &Default::default(), &mut sink);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    assert!(
        sink.findings
            .iter()
            .any(|f| f.problem.contains("more than 200 attributes")),
        "{:?}",
        sink.findings.first()
    );
}

/// The size an editor gave the page is left out in any unit, and a gradient that only a mask uses holds lights, not colours.
#[test]
fn page_units_and_mask_gradients_are_fine() {
    let svg = r##"<svg viewBox="0 0 10 10" width="48mm" height="2in"><defs><linearGradient id="g"><stop offset="0" stop-color="white"/><stop offset="1" stop-color="#808080"/></linearGradient><mask id="m"><rect width="10" height="10" fill="url(#g)"/></mask></defs><rect width="9" height="9" fill="accent" mask="url(#m)"/></svg>"##;
    let once =
        sidegrid_formats::drawing::clean(svg, Kind::Other).unwrap_or_else(|f| panic!("{f:?}"));
    assert!(!once.contains("width=\"48mm\""), "{once}");
    // A mark that only the picture's root has is left out where it is not, with whatever it says.
    let left = sidegrid_formats::drawing::clean(
        r#"<svg viewBox="0 0 10 10"><g data-sides="zigzag"/></svg>"#,
        Kind::Other,
    )
    .unwrap_or_else(|f| panic!("{f:?}"));
    assert!(!left.contains("data-sides"), "{left}");
    // Used by a shape outside the mask too, its white is a colour there.
    let used_elsewhere = svg.replace(
        "<rect width=\"9\" height=\"9\" fill=\"accent\" mask",
        "<rect width=\"9\" height=\"9\" fill=\"url(#g)\" mask",
    );
    let err = sidegrid_formats::drawing::clean(&used_elsewhere, Kind::Other)
        .expect_err("white is a colour outside a mask");
    assert!(
        err.iter().any(|f| f.problem.contains("named colour")),
        "{err:?}"
    );
}

#[test]
fn no_other_widget_keeps_somebody_signed_in() {
    let own = read(&builtin().join("widgets/web-page/widget.json"));
    let refused = |doc: &Value| {
        let found = check_document(&std::env::temp_dir(), Place::Widget("mine"), doc);
        let mut errors = found.iter().filter(|f| f.level == Level::Error);
        errors.any(|f| f.at == "view.keep")
    };
    assert!(!refused(&own), "the one that comes with Sidegrid");
    let mut other = own.clone();
    other["title"] = "Another".into();
    assert!(refused(&other));
    other["view"]["keep"] = true.into();
    assert!(refused(&other));
    other["view"]
        .as_object_mut()
        .expect("a view")
        .remove("keep");
    assert!(!refused(&other));
}
