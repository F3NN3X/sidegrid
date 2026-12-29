//! Shared parts are filled in as in the studio: `web/engine/piece.test.ts` goes through the same examples.
use serde_json::{Value, json};
use sidegrid_formats::{Helper, Known, Level, Place, Setup, check_document, check_with, piece};
use std::fs;
use std::path::PathBuf;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("sidegrid-pieces-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("a folder");
        Self(folder)
    }

    fn has(&self, place: Place<'_>, doc: &Value) {
        let file = self.0.join(place.file());
        fs::create_dir_all(file.parent().expect("a folder")).expect("made");
        fs::write(file, doc.to_string()).expect("written");
    }

    fn wrong(&self, place: Place<'_>, doc: &Value) -> Vec<(Level, String)> {
        let all = check_document(&self.0, place, doc).into_iter();
        all.map(|own| (own.level, own.at)).collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_examples() {
    let all: Vec<Value> = serde_json::from_str(include_str!("pieces.json")).expect("read");
    for one in all {
        let folder = Folder::new("examples");
        for (id, piece) in one["pieces"].as_object().expect("pieces") {
            folder.has(Place::Piece(id), piece);
        }
        let place = Place::Widget("w");
        folder.has(place, &one["widget"]);
        let known = Known::read(&folder.0.join("mine"), "mine");
        assert_eq!(known.widgets["w"], one["filled"], "{}", one["name"]);
        let said = folder.wrong(place, &one["widget"]);
        for at in one["problems"].as_array().into_iter().flatten() {
            let at = (Level::Error, at.as_str().expect("a place").to_string());
            assert!(said.contains(&at), "{at:?} isn't in {said:?}");
        }
    }
}

#[test]
fn what_is_checked() {
    let folder = Folder::new("checked");
    let tile = json!({
        "format": 1, "title": "Tile", "icon": "cpu",
        "takes": [{ "id": "value", "title": "Value", "type": "value", "default": "cpu.load" }],
        "view": { "gauge": "take.value" }
    });
    let place = Place::Piece("tile");
    assert_eq!(folder.wrong(place, &tile), []);
    folder.has(place, &tile);
    let widget = |with: &str| json!({ "format": 1, "title": "W", "icon": "cpu", "view": { "piece": "tile", "with": { "value": with } } });
    assert_eq!(folder.wrong(Place::Widget("w"), &widget("gpu.load")), []);
    // Held to what comes out: there is no such value, and this one is no number.
    for no in ["cpu.nothing", "cpu.name", "take.value"] {
        assert_ne!(folder.wrong(Place::Widget("w"), &widget(no)), [], "{no}");
    }
    // What it no longer takes is only left over: the widget can still be saved.
    let mut more = widget("gpu.load");
    more["view"]["with"]["before"] = "x".into();
    let said = folder.wrong(Place::Widget("w"), &more);
    assert_eq!(said, [(Level::Warning, "view.with.before".into())]);
    let mut many = tile.clone();
    many["view"] =
        json!({ "col": [{ "piece": "tile" }, { "text": "x", "id": "x", "optional": "X" }] });
    let said = folder.wrong(place, &many);
    for at in [
        "view.col[0].piece",
        "view.col[1].id",
        "view.col[1].optional",
    ] {
        assert!(
            said.contains(&(Level::Error, at.into())),
            "{at} isn't in {said:?}"
        );
    }
    assert!(said.contains(&(Level::Warning, "takes".into())), "{said:?}");
}

#[test]
fn a_small_file_never_says_a_very_large_one() {
    let line = json!({ "text": "x".repeat(300) });
    let piece = json!({ "format": 1, "title": "P", "view": { "col": vec![line; 50] } });
    let pieces = piece::Pieces::from([("p".to_string(), piece)]);
    let widget = json!({ "format": 1, "title": "W", "view": { "col": vec![json!({ "piece": "p" }); 5000] } });
    let filled = piece::filled_in(widget, &pieces);
    let all = filled["view"]["col"].as_array().expect("all");
    assert_eq!(all.iter().filter(|one| one["col"].is_array()).count(), 200);
}

/// Each widget has to say its own `take.name`, so nobody knows yet what it is. The rest is held to the rules all the same.
#[test]
fn one_that_needs_something_of_each_widget_is_checked_too() {
    let folder = Folder::new("needs");
    let part = |view: Value| {
        json!({ "format": 1, "title": "P", "view": view, "takes": [
            { "id": "name", "title": "Name", "type": "value" },
            { "id": "all", "title": "All", "type": "value" },
            { "id": "word", "title": "Word", "type": "text" },
        ] })
    };
    let read = json!({ "text": "{take.name}, {take.word}" });
    let each = json!({ "repeat": "take.all", "as": { "text": "{item.anything}" } });
    let only_theirs =
        json!({ "text": "x", "if": "take.name", "state": { "danger": "!take.name" } });
    let scene =
        json!({ "button": "Go", "tap": { "do": "scenes.run", "with": { "scene": "night" } } });
    let good = part(json!({ "col": [read, each, only_theirs, { "gauge": "take.name" }, scene] }));
    assert_eq!(folder.wrong(Place::Piece("p"), &good), []);
    let bad = part(
        json!({ "col": [read, each, { "gauge": "cpu.nothing" }, { "text": "{cpu.nothing}" }] }),
    );
    let said = folder.wrong(Place::Piece("p"), &bad);
    for at in ["view.col[2]", "view.col[3]"] {
        assert!(
            said.iter()
                .any(|(level, own)| *level == Level::Error && own.starts_with(at)),
            "{at} isn't in {said:?}"
        );
    }
    assert!(
        !said.iter().any(|(_, own)| own.starts_with("view.col[1]")),
        "{said:?}"
    );
}

/// The part is looked at several times, and none of its mistakes gets lost in that, however many there are.
#[test]
fn many_mistakes_in_a_shared_part_are_all_said() {
    let folder = Folder::new("many");
    for many in [45, 50, 60, 300] {
        let view = json!({ "col": vec![json!({ "gauge": "cpu.nothing" }); many] });
        let piece = json!({ "format": 1, "title": "P", "view": view });
        let said = folder.wrong(Place::Piece("p"), &piece);
        let errors = said.iter().filter(|(level, _)| *level == Level::Error);
        // The last one says that there are more.
        assert_eq!(errors.count(), many.min(201), "{many}");
    }
}

/// What is wrong with the shared part itself is said, however near it is to something that each widget has to say.
#[test]
fn a_mistake_beside_what_each_widget_says_is_found() {
    let folder = Folder::new("beside");
    let takes = json!([
        { "id": "name", "title": "Name", "type": "value" }, { "id": "all", "title": "All", "type": "value" },
    ]);
    let wrong = json!({ "gauge": "cpu.nothing" });
    let row = json!({ "row": [wrong], "if": "take.name" });
    let each =
        json!({ "repeat": "take.all", "as": { "col": [{ "text": "{item.anything}" }, wrong] } });
    let same = json!({ "gauge": "cpu.nothing", "label": "{take.name}" });
    for (view, at) in [
        (
            json!({ "col": [same, { "text": "{take.all}" }] }),
            "view.col[0]",
        ),
        (
            json!({ "col": [row, { "text": "{take.all}" }] }),
            "view.col[0].row[0]",
        ),
        (
            json!({ "col": [{ "text": "{take.name}" }, each] }),
            "view.col[1].as.col[1]",
        ),
    ] {
        let part = json!({ "format": 1, "title": "P", "takes": takes, "view": view });
        let said = folder.wrong(Place::Piece("p"), &part);
        assert!(
            said.iter().all(|(_, own)| own.starts_with(at)) && !said.is_empty(),
            "only {at}: {said:?}"
        );
    }
}

/// `sidegrid check` on the user's own folder.
#[test]
fn the_folder_with_shared_parts_is_checked_whole() {
    let folder = Folder::new("whole");
    let part = |value: &str| json!({ "format": 1, "title": "P", "view": { "gauge": value } });
    let widget =
        json!({ "format": 1, "title": "W", "icon": "cpu", "view": { "col": [{ "piece": "p" }] } });
    folder.has(Place::Piece("p"), &part("cpu.load"));
    folder.has(Place::Widget("w"), &widget);
    let helper = Helper::new(
        "none",
        env!("CARGO_BIN_EXE_sidegrid-formats-helper"),
        [""; 0],
    );
    let setup = Setup::new(helper).folder(sidegrid_formats::Folder::Mine);
    let look = || check_with(&folder.0.join("mine"), &[], &[], &setup).to_text();
    let good = look();
    assert!(
        !good.contains("pieces") && !good.contains("widget.json"),
        "{good}"
    );
    folder.has(Place::Piece("p"), &part("cpu.nothing"));
    let bad = look();
    assert!(bad.contains("pieces/p/piece.json"), "{bad}");
    fs::remove_dir_all(folder.0.join("mine/pieces/p")).expect("removed");
    let gone = look();
    assert!(gone.contains("no shared part called \"p\""), "{gone}");
}
