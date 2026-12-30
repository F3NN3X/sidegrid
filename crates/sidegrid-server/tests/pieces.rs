//! A shared part of the user's own: whoever draws, reads or gets a widget with one sees what is in it.
use crate::support;

use serde_json::{Value, json};
use std::fs;
use std::io::{Cursor, Read};
use support::{Page, Server, code, told};

fn piece(value: &str) -> Value {
    json!({
        "format": 1, "title": "Load tile",
        "takes": [{ "id": "label", "title": "Label", "type": "text", "default": "Mine" }],
        "view": { "col": [{ "text": "{take.label}" }, { "number": value }] }
    })
}

fn put(server: &Server, name: &str, doc: &Value) {
    let path = format!("/api/files/{name}");
    let now = server.as_app("GET", &path, &[], b"");
    let from = now.header("etag").filter(|_| now.status == 200);
    let from = from.map_or(("If-None-Match", "*"), |version| ("If-Match", version));
    let done = server.as_app("PUT", &path, &[from], doc.to_string().as_bytes());
    assert!([200, 201].contains(&done.status), "{name}: {}", code(&done));
    let findings = told(&done)["findings"].clone();
    assert_eq!(
        findings.as_array().map(Vec::len),
        Some(0),
        "{name}: {findings}"
    );
}

#[test]
fn a_shared_part_is_in_every_widget_that_names_it() {
    let server = Server::start("pieces");
    put(&server, "pieces/tile", &piece("cpu.load"));
    let widget = json!({ "format": 1, "title": "Desk load", "icon": "cpu", "view": { "piece": "tile", "with": { "label": "Desk" } } });
    put(&server, "widgets/load", &widget);
    put(
        &server,
        "screens/desk",
        &json!({
            "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
            "theme": "sidegrid/classic",
            "pages": [{ "id": "one", "title": "One", "cards": [{ "id": "a", "widget": "mine/load", "at": [0, 0, 2, 2] }] }]
        }),
    );

    // A display is given what is in it, and a value that comes with a change of it.
    let key = format!("Bearer {}", server.pair("displays"));
    let given = || told(&server.ask("GET", "/api/screen", &[("Authorization", &key)], b""));
    let view = |value: &str| json!({ "col": [{ "text": "Desk" }, { "number": value }] });
    let own = given();
    assert_eq!(own["widgets"]["mine/load"]["view"], view("cpu.load"));
    assert_eq!(own["values"], json!(["cpu.load"]));
    let mut page = Page::with(&server, &key, "names=");
    assert!(page.until("event: screen").is_some());
    put(&server, "pieces/tile", &piece("gpu.load"));
    assert!(page.until("event: screen").is_some(), "it is told");
    let own = given();
    assert_eq!(own["widgets"]["mine/load"]["view"], view("gpu.load"));
    assert_eq!(own["values"], json!(["gpu.load"]));

    // The studio gets both as they are written, to change them, and finds the value in the shared part.
    let parts = told(&server.as_app("GET", "/api/parts", &[], b""));
    assert_eq!(parts["pieces"][0]["name"], "mine/tile");
    let widgets = parts["widgets"].as_array().expect("widgets").iter();
    let own = widgets.filter(|own| own["name"] == "mine/load");
    assert_eq!(
        own.map(|own| &own["doc"]["view"]).collect::<Vec<_>>(),
        [&widget["view"]]
    );
    let uses = told(&server.as_app("GET", "/api/value-uses?name=gpu.load", &[], b""));
    let kinds = uses["uses"].as_array().expect("uses").iter();
    assert_eq!(
        kinds.map(|own| &own["kind"]).collect::<Vec<_>>(),
        ["screens", "pieces"]
    );

    // Whoever gets the widget needs no shared part, and hears nothing of it.
    let asked = json!({ "kind": "widget", "name": "mine/load" }).to_string();
    let made = told(&server.as_app("POST", "/api/export", &[], asked.as_bytes()));
    let path = format!(
        "/api/export/{}",
        made["export"].as_str().expect("an export")
    );
    let bytes = server.as_app("GET", &path, &[], b"").body;
    let mut file = zip::ZipArchive::new(Cursor::new(bytes)).expect("a package");
    let mut all = String::new();
    for at in 0..file.len() {
        let mut one = file.by_index(at).expect("a file");
        all.push_str(&one.name().expect("a name"));
        let _ = one.read_to_string(&mut all);
    }
    assert!(all.contains("gpu.load") && all.contains("Desk"), "{all}");
    assert!(!all.contains("piece") && !all.contains("take."), "{all}");

    // A backup brings it back.
    let backup = told(&server.as_app("POST", "/api/backups", &[], b""));
    let gone = server.root.join("mine/pieces/tile/piece.json");
    fs::remove_file(&gone).expect("away");
    let path = format!(
        "/api/backups/{}/restore",
        backup["name"].as_str().expect("a name")
    );
    assert_eq!(
        server
            .as_app("POST", &path, &[], br#"{ "accept": true }"#)
            .status,
        200
    );
    let back: Value = serde_json::from_slice(&fs::read(gone).expect("it is back")).expect("JSON");
    assert_eq!(back["view"], piece("gpu.load")["view"]);
}
