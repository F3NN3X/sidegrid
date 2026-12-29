//! Shared parts are filled in as in the studio: `web/engine/piece.test.ts` goes through the same examples.
use serde_json::{Value, json};
use sidegrid_formats::{Known, Level, Place, check_document, piece};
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
