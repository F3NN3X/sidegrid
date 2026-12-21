//! The checker against the built-in files, and against the mistakes it exists to catch.
use serde_json::{Value, json};
use sidegrid_formats::{check_package, types};
use std::fs;
use std::path::{Path, PathBuf};

fn builtin() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../builtin")
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).expect("a built-in file")).expect("valid JSON")
}

#[test]
fn builtin_passes_clean() {
    let report = check_package(&builtin());
    assert!(report.findings.is_empty(), "{}", report.to_text());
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

fn round_trip<T: serde::de::DeserializeOwned + serde::Serialize>(path: &str) {
    let original = read(&builtin().join(path));
    let typed: T = serde_json::from_value(original.clone())
        .unwrap_or_else(|e| panic!("{path} does not read: {e}"));
    let written = serde_json::to_value(typed).expect("written again");
    assert_eq!(
        same_numbers(&written),
        same_numbers(&original),
        "{path} changes when it is read and written"
    );
}

#[test]
fn builtin_files_read_into_their_types_and_back() {
    round_trip::<types::Source>("sources/pc/source.json");
    round_trip::<types::Widget>("widgets/cpu/widget.json");
    round_trip::<types::Theme>("themes/classic/theme.json");
}

#[derive(Clone, Copy)]
enum File {
    Widget,
    Theme,
    Source,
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
fn package(case: usize, file: File, text: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("sidegrid-checker-{}-{case}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let (folder, path) = match file {
        File::Widget => ("f3nn3x.demo", "widgets/cpu/widget.json"),
        File::Theme => ("f3nn3x.demo", "themes/classic/theme.json"),
        File::Source => ("builtin", "sources/pc/source.json"),
    };
    let dir = root.join(folder);
    fs::create_dir_all(dir.join(path).parent().expect("a folder")).expect("scratch folder");
    fs::write(dir.join(path), text).expect("scratch file");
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
    }))
}

fn gauge() -> &'static str {
    "/view/col/1/row/0"
}

#[test]
fn mistakes_are_found_where_they_are_and_said_plainly() {
    use File::{Source, Theme, Widget};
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
            "has to be a number",
        ),
        mistake(
            Widget,
            vec![(g("grow"), Some(json!(99)))],
            "view.col[1].row[0].grow",
            "above the highest allowed, 20",
        ),
        mistake(
            Widget,
            vec![(g("size"), Some(json!("Large")))],
            "view.col[1].row[0].size",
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
            vec![("/format", Some(json!(2)))],
            "format",
            "exactly 1",
        ),
        mistake(Widget, vec![("/view", Some(json!("x")))], "view", "is text"),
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
            "needs a top",
        ),
        mistake(
            Widget,
            vec![("/view/col/2/trend", Some(json!("cpu.name")))],
            "view.col[2].trend",
            "keeps its history",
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
            vec![("/view/col/2/id", Some(json!("power")))],
            "view.col[2].id",
            "used twice",
        ),
        mistake(
            Widget,
            vec![(g("tap"), Some(json!({ "page": "next" })))],
            "view.col[1].row[0]",
            "\"box\": \"tile\"",
        ),
        mistake(
            Widget,
            vec![("/needs", Some(json!("cpu.load")))],
            "needs",
            "\"idle\"",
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
            "no credits",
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
        // Sources
        mistake(
            Source,
            vec![("/values/cpu.load/max", Some(json!("cpu.mx")))],
            "values.cpu.load.max",
            "not a value of this source",
        ),
        mistake(
            Source,
            vec![("/values/cpu.name/history", Some(json!(true)))],
            "values.cpu.name.history",
            "only for numbers",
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
        let report = check_package(&dir);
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

#[test]
fn a_file_that_is_not_json_says_where() {
    let dir = package(
        100,
        File::Widget,
        "{\n  \"format\": 1,\n  \"title\": \"x\" \"icon\": \"cpu\"\n}",
    );
    let report = check_package(&dir);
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
    let report = check_package(&dir);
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
