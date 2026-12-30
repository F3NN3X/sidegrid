//! What the studio asks for beside the documents: the list of all there is, a copy, a check, and which files are others now.
use crate::support;

use serde_json::{Value, json};
use sidegrid_formats::{Helper, Kind, Level, Setup, check_document, create, packed, types};
use std::fs;
use std::path::Path;
use std::time::Duration;
use support::{Page, Server, code, told};

const NEW: [(&str, &str); 1] = [("If-None-Match", "*")];
const FIXTURES: &str = "../sidegrid-formats/tests/fixtures/packages";

fn screen(cards: &Value) -> Value {
    json!({
        "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic", "pages": [{ "id": "one", "title": "One", "cards": cards }]
    })
}

fn post(server: &Server, path: &str, body: &Value) -> (u16, Value) {
    let reply = server.as_app("POST", path, &[], body.to_string().as_bytes());
    (reply.status, told(&reply))
}

fn copy(server: &Server, kind: &str, to: &str, body: &Value) -> Value {
    let (status, said) = post(server, &format!("/api/files/{kind}/{to}/copy"), body);
    assert_eq!(status, 201, "{body}: {said}");
    let _: types::WireSaved = serde_json::from_value(said.clone()).expect("as the schema has it");
    said
}

fn read(server: &Server, path: &str) -> Value {
    serde_json::from_slice(&fs::read(server.root.join(path)).expect("the file")).expect("JSON")
}

fn parts(server: &Server) -> Value {
    let all = told(&server.as_app("GET", "/api/parts", &[], b""));
    let _: types::WireParts = serde_json::from_value(all.clone()).expect("as the schema has it");
    all
}

fn named<'a>(all: &'a Value, kind: &str, name: &str) -> &'a Value {
    let mut all = all[kind].as_array().expect("a list").iter();
    all.find(|part| part["name"] == name).expect(name)
}

fn all_files(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("made");
    for entry in fs::read_dir(from).expect("a folder").flatten() {
        let to = to.join(entry.file_name());
        if entry.path().is_dir() {
            all_files(&entry.path(), &to);
        } else {
            fs::copy(entry.path(), to).expect("copied");
        }
    }
}

#[test]
fn a_screen_that_was_thrown_away_is_put_back_with_its_picture() {
    let server = Server::start("put-back");
    let save = |title: &str| {
        let mut doc = screen(&json!([]));
        doc["title"] = title.into();
        let doc = doc.to_string();
        let done = server.as_app("PUT", "/api/files/screens/desk", &NEW, doc.as_bytes());
        assert_eq!(done.status, 201);
        done.header("etag").expect("a version").to_string()
    };
    let delete = |version: &str| {
        let from = [("If-Match", version)];
        let done = server.as_app("DELETE", "/api/files/screens/desk", &from, b"");
        assert_eq!(done.status, 204);
    };
    let back = |to: &str, version: &str| {
        let path = format!("/api/files/screens/{to}/back");
        server.as_app("POST", &path, &[("If-Match", version)], b"")
    };
    let older = save("Older");
    assert_eq!(back("desk", &older).status, 404);
    delete(&older);
    let version = save("Newer");
    let beside = server.root.join("mine/screens/desk/files/a.png");
    fs::create_dir_all(beside.parent().expect("a folder")).expect("made");
    fs::write(&beside, b"a").expect("written");
    delete(&version);
    assert!(!beside.exists());

    let done = back("desk", &version);
    assert_eq!((done.status, done.header("etag")), (201, Some(&*version)));
    assert!(beside.is_file());
    let doc = read(&server, "mine/screens/desk/screen.json");
    assert_eq!(doc["title"], "Newer");
    // The one that was asked for, and not the last one. Nothing is put over one that is there: it gets another name.
    assert_eq!(back("desk", &older).status, 409);
    let done = back("desk-2", &older);
    assert_eq!((done.status, done.header("etag")), (201, Some(&*older)));
    let titles = ["desk", "desk-2"].map(|id| {
        let doc = read(&server, &format!("mine/screens/{id}/screen.json"));
        doc["title"].clone()
    });
    assert_eq!(titles, ["Newer", "Older"]);
    assert_eq!(back("desk-3", &older).status, 404);
}

#[test]
fn a_theme_goes_and_comes_back_with_what_was_changed_in_it() {
    let server = Server::start("put-back-theme");
    let theme = json!({ "format": 1, "title": "Neon", "colors": {
        "screen": "#101418", "card": "#1a2027", "text": "#f1f4f7", "accent": "#4fb3a5"
    } });
    let changed = |color: &str| json!({ "format": 1, "theme": "mine/neon", "colors": { "": { "accent": color } } });
    let put = |path: &str, doc: &Value| {
        let path = format!("/api/files/{path}");
        let done = server.as_app("PUT", &path, &NEW, doc.to_string().as_bytes());
        (
            done.status,
            done.header("etag").unwrap_or_default().to_string(),
        )
    };
    let changes = "changes/mine%2Fneon";
    let (status, version) = put("themes/neon", &theme);
    assert_eq!((status, put(changes, &changed("#ff8800")).0), (201, 201));
    let from = [("If-Match", version.as_str())];
    let delete = || {
        server
            .as_app("DELETE", "/api/files/themes/neon", &from, b"")
            .status
    };
    assert_eq!(delete(), 204);
    assert!(
        !server
            .root
            .join("mine/changes/mine")
            .join("neon.json")
            .exists()
    );
    // Another window was changing it. It keeps what it has, and offers it.
    assert_eq!(put(changes, &changed("#00ff00")).0, 409);

    let back = |id: &str| {
        let path = format!("/api/files/themes/{id}/back");
        server.as_app("POST", &path, &from, b"").status
    };
    assert_eq!(back("neon"), 201);
    // As it was written, beside who wrote it.
    let kept = |name: &str| {
        let mut kept = read(&server, &format!("mine/changes/mine/{name}.json"));
        let by = kept.as_object_mut().and_then(|kept| kept.remove("savedBy"));
        assert_eq!(by, Some(sidegrid_formats::VERSION.into()));
        kept
    };
    assert_eq!(kept("neon"), changed("#ff8800"));

    // Another one has its name by then, with changes of its own.
    assert_eq!(delete(), 204);
    let mut other = theme.clone();
    other["title"] = "Other".into();
    assert_eq!(put("themes/neon", &other).0, 201);
    assert_eq!(put(changes, &changed("#0000ff")).0, 201);
    assert_eq!((back("neon"), back("neon-2")), (409, 201));
    let mut moved = changed("#ff8800");
    moved["theme"] = "mine/neon-2".into();
    assert_eq!(kept("neon-2"), moved);
    assert_eq!(kept("neon"), changed("#0000ff"));
    let trash = fs::read_dir(server.root.join("state/trash"));
    assert_eq!(trash.map_or(0, Iterator::count), 0);
}

#[test]
fn of_two_with_the_same_document_the_one_that_is_asked_for_is_put_back() {
    let server = Server::start("put-back-same");
    let body = json!({ "from": "sidegrid/clock", "title": "My Clock" });
    let beside = |id: &str| server.root.join(format!("mine/widgets/{id}/widget.js"));
    let throw_away = |id: &str, script: &str| {
        let made = copy(&server, "widgets", id, &body);
        let version = format!("\"{}\"", made["version"].as_str().expect("a version"));
        fs::write(beside(id), script).expect("written");
        let path = format!("/api/files/widgets/{id}");
        let done = server.as_app("DELETE", &path, &[("If-Match", &version)], b"");
        assert_eq!(done.status, 204);
        version
    };
    let version = throw_away("one", "older");
    assert_eq!(throw_away("one", "newer"), version);
    assert_eq!(throw_away("two", "another"), version);
    let back = |id: &str| {
        let path = format!("/api/files/widgets/{id}/back");
        let done = server.as_app("POST", &path, &[("If-Match", &version)], b"");
        assert_eq!(done.status, 201);
        fs::read_to_string(beside(id)).expect("its script")
    };
    assert_eq!(back("one"), "newer");
    // Under a name that none of them had it is the newest.
    assert_eq!(back("three"), "another");
    assert_eq!(back("four"), "older");
}

#[test]
fn undo_brings_back_the_one_that_was_deleted_also_under_another_name() {
    let server = Server::start("put-back-entry");
    let theme = json!({ "format": 1, "title": "Neon", "colors": {
        "screen": "#101418", "card": "#1a2027", "text": "#f1f4f7", "accent": "#4fb3a5"
    } });
    let send = |method: &str, path: &str, headers: &[(&str, &str)], body: &Value| {
        let path = format!("/api/files/{path}");
        server.as_app(method, &path, headers, body.to_string().as_bytes())
    };
    let changes = |id: &str, colour: &str| json!({ "format": 1, "theme": format!("mine/{id}"), "colors": { "": { "accent": colour } } });
    let deleted = |id: &str, colour: &str| {
        let made = send("PUT", &format!("themes/{id}"), &NEW, &theme);
        assert_eq!(made.status, 201);
        let path = format!("changes/mine%2F{id}");
        assert_eq!(send("PUT", &path, &NEW, &changes(id, colour)).status, 201);
        let version = made.header("etag").expect("its version").to_string();
        let path = format!("/api/files/themes/{id}");
        let gone = server.as_app("DELETE", &path, &[("If-Match", &version)], b"");
        let entry = gone
            .header("sidegrid-thrown-away")
            .expect("what it goes by");
        (version, entry.to_string())
    };
    let (version, first) = deleted("a", "#ff8800");
    let (same, second) = deleted("b", "#0000ff");
    assert!(version == same && first != second);
    // Another one has its name by then.
    let mut other = theme.clone();
    other["title"] = "Other".into();
    assert_eq!(send("PUT", "themes/a", &NEW, &other).status, 201);
    let back = |id: &str, entry: &str| {
        let headers = [
            ("If-Match", version.as_str()),
            ("sidegrid-thrown-away", entry),
        ];
        let path = format!("/api/files/themes/{id}/back");
        server.as_app("POST", &path, &headers, b"").status
    };
    assert_eq!((back("a", &first), back("a-2", &first)), (409, 201));
    let kept = read(&server, "mine/changes/mine/a-2.json");
    assert_eq!(kept["colors"][""]["accent"], "#ff8800");
    // It is no path, and it is there once.
    assert_eq!((back("c", &first), back("c", "../trash")), (404, 404));
    assert_eq!(back("b", &second), 201);
}

#[test]
fn what_names_a_screen_that_was_deleted_can_still_be_saved() {
    let server = Server::start("names-gone");
    let tap = |to: &str| {
        let card = json!({ "id": "a", "widget": "sidegrid/clock", "at": [0, 0, 1, 1], "tap": { "screen": to } });
        screen(&json!([card]))
    };
    let save = |path: &str, doc: &Value| {
        let doc = doc.to_string();
        let done = server.as_app("PUT", path, &NEW, doc.as_bytes());
        (done.status, told(&done))
    };
    assert_eq!(
        copy(
            &server,
            "screens",
            "hall",
            &json!({ "from": "sidegrid/starter" })
        )["findings"],
        json!([])
    );
    let (status, said) = save("/api/files/screens/desk", &tap("mine/gone"));
    let found = &said["findings"][0];
    assert_eq!(
        (status, &found["level"], &found["at"]),
        (
            201,
            &json!("warning"),
            &json!("pages[0].cards[0].tap.screen")
        ),
        "{said}"
    );
    let alert = json!({
        "id": "hot", "title": "Hot", "severity": "info", "when": { "value": "cpu.load", "above": 90 },
        "screens": ["mine/gone"], "go": { "screen": "mine/gone", "page": "one" }
    });
    let (status, said) = save(
        "/api/files/alerts",
        &json!({ "format": 1, "alerts": [alert] }),
    );
    assert_eq!(status, 201, "{said}");
    // What isn't the user's to delete is still a mistake.
    let (status, _) = save("/api/files/screens/other", &tap("sidegrid/gone"));
    assert_eq!(status, 422);
}

#[test]
fn a_copy_of_a_screen_can_be_in_another_size() {
    let server = Server::start("sized");
    let size = json!({ "width": 600, "height": 1024 });
    let from = json!({ "from": "sidegrid/starter", "title": "Hall", "size": size });
    copy(&server, "screens", "hall", &from);
    let doc = read(&server, "mine/screens/hall/screen.json");
    assert_eq!((&doc["size"], &doc["title"]), (&size, &json!("Hall")));

    let from = json!({ "from": "sidegrid/starter", "size": { "width": 99, "height": 1024 } });
    let path = "/api/files/screens/small/copy";
    let body = serde_json::to_vec(&from).unwrap();
    assert_eq!(server.as_app("POST", path, &[], &body).status, 422);
    assert!(!server.root.join("mine/screens/small").exists());
}

#[test]
fn the_monitors_of_this_pc_are_told() {
    let server = Server::start("monitors");
    let reply = server.as_app("GET", "/api/monitors", &[], b"");
    assert_eq!(reply.status, 200);
    let all = told(&reply);
    // Which ones is not said here: they are those of whoever runs this.
    let is_right = serde_json::from_value::<types::WireMonitors>(all).is_ok();
    assert!(is_right, "not as the schema has it");
}

/// Installs a package that has the widgets, the theme and the screen of the test package.
fn install(server: &Server, id: &str, change: impl FnOnce(&Path)) {
    // Two tests can make one at the same time.
    let made = server.root.with_extension("made");
    let _ = fs::remove_dir_all(&made);
    let folder = made.join(id);
    all_files(&Path::new(FIXTURES).join(id), &folder);
    change(&folder);
    // Its plugin is signed by nobody, so it goes in from its folder.
    let body = json!({ "folder": folder }).to_string();
    let offer = told(&server.as_app("POST", "/api/package-folder", &[], body.as_bytes()));
    let _ = fs::remove_dir_all(&made);
    assert!(offer["offer"].is_string(), "{offer}");
    let path = format!(
        "/api/package-offers/{}",
        offer["offer"].as_str().expect("an offer")
    );
    let done = server.as_app("POST", &path, &[], br#"{"yes":true}"#);
    assert_eq!(done.status, 204);
}

/// A folder that comes with the app, as many as there are in it.
fn built_in(kind: &str) -> usize {
    fs::read_dir(Path::new("../../builtin").join(kind))
        .expect("a folder")
        .count()
}

#[test]
fn everything_there_is_can_be_copied_and_still_names_the_same() {
    let server = Server::start("parts");
    install(&server, "f3nn3x.everything", |folder| {
        // These read a source that only the checker's own tests have.
        for widget in ["all", "drawn"] {
            fs::remove_dir_all(folder.join("widgets").join(widget)).expect("away");
        }
        let file = folder.join("screens/all/screen.json");
        let mut doc: Value = serde_json::from_slice(&fs::read(&file).expect("read")).expect("JSON");
        doc["pages"][0]["cards"][0] = json!({
            "id": "everything", "widget": "sidegrid/value", "at": [0, 0, 6, 6],
            "settings": { "value": "pkg.f3nn3x.everything.*.cpu" },
            "hold": [{ "screen": "f3nn3x.everything/all" }, { "page": "main" }]
        });
        fs::write(file, doc.to_string()).expect("written");
        let file = folder.join("sidegrid.json");
        let mut doc: Value = serde_json::from_slice(&fs::read(&file).expect("read")).expect("JSON");
        doc["needs"] = json!({ "sidegrid": "2.0.0" });
        fs::write(file, doc.to_string()).expect("written");
    });
    // One connection of each of the two kinds the plugin has.
    let home = json!({ "id": "home", "title": "Home", "for": "f3nn3x.everything/box", "address": "https://box.local:8006" });
    let acct = json!({ "id": "acct", "title": "Account", "for": "f3nn3x.everything/cloud" });
    let connected = |all: &Value| {
        let file = json!({ "format": 1, "connections": all });
        fs::write(server.root.join("state/connections.json"), file.to_string()).expect("written");
    };
    connected(&json!([home, acct]));

    let all = parts(&server);
    for kind in ["widgets", "themes", "screens"] {
        let list = all[kind].as_array().expect("a list").iter();
        let ours = list.filter(|p| {
            p["name"]
                .as_str()
                .is_some_and(|n| n.starts_with("sidegrid/"))
        });
        assert_eq!(ours.count(), built_in(kind), "{kind}");
    }
    let restart = named(&all, "commands", "pkg.f3nn3x.everything.*.restart");
    assert!(restart["command"].get("send").is_none(), "{restart}");
    named(&all, "commands", "timer.start");
    let script = "/api/widgets/f3nn3x.everything/memory-map/view.js";
    let script = server.as_app("GET", script, &[], b"");
    let own = Path::new(FIXTURES).join("f3nn3x.everything/widgets/memory-map/view.js");
    assert_eq!(
        (script.status, script.body),
        (200, fs::read(own).expect("read"))
    );

    // Each of them can be copied, and nothing is wrong with the copy.
    let mut each = Vec::new();
    for kind in ["widgets", "themes", "screens"] {
        let list = all[kind].as_array().expect("a list").iter();
        each.extend(list.map(|part| (kind, part["name"].as_str().expect("a name"))));
    }
    let numbered: Vec<_> = each.iter().enumerate().collect();
    let server = &server;
    std::thread::scope(|scope| {
        for some in numbered.chunks(numbered.len().div_ceil(6)) {
            scope.spawn(move || {
                for (i, (kind, name)) in some {
                    let from = json!({ "from": name });
                    let said = copy(server, kind, &format!("copy-{i}"), &from);
                    let found = said["findings"].as_array().expect("a list").iter();
                    let wrong: Vec<_> = found.filter(|f| f["level"] != "note").collect();
                    assert!(wrong.is_empty(), "{name}: {wrong:?}");
                }
            });
        }
    });
    let after = parts(server);
    let files = |all: &Value, kind: &str, name: &str| -> Vec<String> {
        let files = named(all, kind, name)["files"]
            .as_array()
            .expect("a list")
            .iter();
        files
            .map(|f| f["name"].as_str().expect("a name").to_string())
            .collect()
    };
    for (i, (kind, name)) in each.iter().enumerate() {
        let (mut own, mut copied) = (
            files(&all, kind, name),
            files(&after, kind, &format!("mine/copy-{i}")),
        );
        own.sort();
        copied.sort();
        assert_eq!(own, copied, "{kind} {name}");
    }

    // The widget reads the plugin of its package, and the card of the screen names whose.
    copy(
        server,
        "widgets",
        "plugged",
        &json!({ "from": "f3nn3x.everything/plugged", "title": "Mine" }),
    );
    let widget = read(server, "mine/widgets/plugged/widget.json");
    assert_eq!(
        (&widget["source"], &widget["title"]),
        (&json!("pkg.f3nn3x.everything"), &json!("Mine"))
    );
    // A card gets the connection of the kind its widget reads. What can't be told gets none until one is named.
    let of_screen = |to: &str, connections: Value| {
        let from = json!({ "from": "f3nn3x.everything/all", "connections": connections });
        copy(server, "screens", to, &from);
        let doc = read(server, &format!("mine/screens/{to}/screen.json"));
        let cards = doc["pages"][0]["cards"].as_array().expect("cards").clone();
        let plugged = cards.iter().find(|c| c["id"] == "plugged").expect("a card");
        (
            plugged["connection"].clone(),
            cards[0]["settings"]["value"].clone(),
        )
    };
    assert_eq!(
        of_screen("bare", json!({})),
        (json!("home"), json!("pkg.f3nn3x.everything.*.cpu"))
    );
    connected(&json!([acct]));
    assert_eq!(
        of_screen("cloudy", json!({})).0,
        Value::Null,
        "another kind"
    );
    connected(&json!([home, acct]));
    let other = json!({ "f3nn3x.everything/box": "acct" });
    let from = json!({ "from": "f3nn3x.everything/all", "connections": other });
    assert_eq!(post(server, "/api/files/screens/no/copy", &from).0, 422);
    of_screen("rack", json!({ "f3nn3x.everything/box": "home" }));
    assert!(
        !server.root.join("state/alerts.json").exists(),
        "nobody asked for them"
    );
    let rack = read(server, "mine/screens/rack/screen.json");
    assert!(!rack.to_string().contains("box.local"), "no address");
    let now = server.as_app("GET", "/api/files/screens/rack", &[], b"");
    let listed = parts(server);
    let listed = &named(&listed, "screens", "mine/rack")["version"];
    assert_eq!(
        now.header("etag").map(|tag| tag.trim_matches('"')),
        listed.as_str()
    );
    let card = |id: &str| {
        let cards = rack["pages"][0]["cards"].as_array().expect("cards");
        cards
            .iter()
            .find(|c| c["id"] == id)
            .expect("a card")
            .clone()
    };
    assert_eq!(card("plugged")["widget"], "f3nn3x.everything/plugged");
    assert_eq!(card("plugged")["connection"], "home");
    assert_eq!(
        card("everything")["settings"]["value"],
        "pkg.f3nn3x.everything.home.cpu"
    );
    assert_eq!(
        card("everything")["hold"][0]["screen"],
        "mine/rack",
        "itself"
    );
    assert_eq!(
        rack["theme"]["use"], "f3nn3x.everything/all",
        "and not the screen of that name"
    );
    assert_eq!(
        rack["rules"][0]["when"]["all"][0]["value"],
        "pkg.f3nn3x.everything.home.cpu"
    );
    assert!(rack.get("template").is_none() && rack.get("alerts").is_none());
    let picture = "/api/screens/mine/rack/files/desk.webp";
    let of_package = server.as_app(
        "GET",
        "/api/screens/f3nn3x.everything/all/files/desk.webp",
        &[],
        b"",
    );
    assert_eq!(
        (of_package.status, of_package.header("content-type")),
        (200, Some("image/webp"))
    );
    assert_eq!(
        server.as_app("GET", picture, &[], b"").body,
        of_package.body
    );

    // A display that shows the copy is given what the one of the package would give it.
    let shows = |widget: &str| {
        let card = json!({ "id": "a", "widget": widget, "at": [0, 0, 2, 2], "connection": "home" });
        let shown = sidegrid_formats::screen::shown(&server.root, screen(&json!([card])));
        let commands: Vec<_> = shown
            .uses
            .commands
            .iter()
            .map(|c| c.command.clone())
            .collect();
        (shown.uses.values, commands)
    };
    let own = shows("mine/plugged");
    assert!(
        own.0.contains("pkg.f3nn3x.everything.home.cpu") && own.1.len() == 1,
        "{own:?}"
    );
    assert_eq!(own, shows("f3nn3x.everything/plugged"));
    // It can be saved again, and a mistake in what it reads is found.
    let place = sidegrid_formats::Place::Widget("plugged");
    let mut wrong = widget.clone();
    wrong["view"]["col"][0]["number"] = "this.cpv".into();
    let found = |doc: &Value| check_document(&server.root, place, doc).len();
    assert_eq!((found(&widget), found(&wrong)), (0, 1));

    // Without its package only what is read of it goes unchecked, and the screen says what it lacks.
    fs::remove_dir_all(server.root.join("packages/f3nn3x.everything")).expect("away");
    wrong["view"]["col"][0]["number"] = "set.nope".into();
    let errors = |doc: &Value| {
        let found = check_document(&server.root, place, doc).into_iter();
        let found = found.filter(|f| f.level == Level::Error);
        found.map(|f| (f.at, f.problem)).collect::<Vec<_>>()
    };
    assert_eq!(errors(&widget), []);
    assert_eq!(errors(&wrong).len(), 1, "{:?}", errors(&wrong));
    let card = json!({ "id": "a", "widget": "mine/plugged", "at": [0, 0, 2, 2] });
    let shown = sidegrid_formats::screen::shown(&server.root, screen(&json!([card])));
    assert!(
        shown.lacks.contains_key("f3nn3x.everything"),
        "{:?}",
        shown.lacks
    );
}

#[test]
fn a_theme_gets_what_an_agent_needs_and_stays_the_theme_it_was() {
    let server = Server::start("guide");
    let copied = json!({ "from": "sidegrid/classic", "title": "Dusk" });
    copy(&server, "themes", "dusk", &copied);
    let before = named(&parts(&server), "themes", "mine/dusk").clone();
    let (status, said) = post(&server, "/api/files/themes/dusk/guide", &Value::Null);
    assert_eq!(status, 200, "{said}");
    let folder = Path::new(said["folder"].as_str().expect("a folder"));
    let guide = fs::read_to_string(folder.join("AGENTS.md")).expect("the guide");
    assert!(guide.contains("theme.json"), "{guide}");
    // Its own is written again, and what somebody else wrote there is kept.
    let again = || post(&server, "/api/files/themes/dusk/guide", &Value::Null).1;
    assert_eq!(again().get("aside"), None);
    for text in ["My own rules.".to_string(), guide.replace("theme", "look")] {
        fs::write(folder.join("AGENTS.md"), &text).expect("written");
        let said = again();
        let aside = said["aside"].as_str().expect("where it is");
        assert_eq!(fs::read_to_string(aside).expect("kept"), text);
        let now = fs::read_to_string(folder.join("AGENTS.md")).expect("the guide");
        assert_eq!(now, guide);
    }
    assert_eq!(named(&parts(&server), "themes", "mine/dusk"), &before);
    // The next backup has it, and says nothing about it.
    let made = told(&server.as_app("POST", "/api/backups", &[], b""));
    assert_eq!(made["left"], json!([]), "{made}");
    for other in ["themes/none", "screens/dusk"] {
        let path = format!("/api/files/{other}/guide");
        assert_eq!(post(&server, &path, &Value::Null).0, 404, "{other}");
    }
}

#[test]
fn a_copy_is_whole_or_not_there_and_no_name_leaves_its_folder() {
    let server = Server::start("copies");
    let desk = screen(&json!([])).to_string();
    let put = server.as_app("PUT", "/api/files/screens/desk", &NEW, desk.as_bytes());
    assert_eq!(put.status, 201);
    let from = json!({ "from": "sidegrid/starter" });
    let (status, said) = post(&server, "/api/files/screens/desk/copy", &from);
    assert_eq!((status, &said["error"]["code"]), (409, &json!("stale")));
    assert_eq!(
        read(&server, "mine/screens/desk/screen.json")["title"],
        "Desk"
    );

    // A file that another program holds.
    let files = server.root.join("mine/screens/desk/files");
    fs::create_dir_all(&files).expect("made");
    fs::write(files.join("a.png"), b"a").expect("written");
    let held = {
        use std::os::windows::fs::OpenOptionsExt;
        fs::File::options()
            .read(true)
            .share_mode(0)
            .open(files.join("a.png"))
            .expect("held")
    };
    let mine = json!({ "from": "mine/desk" });
    let (status, _) = post(&server, "/api/files/screens/two/copy", &mine);
    assert_eq!(status, 503);
    let is_left =
        |folder: &str| fs::read_dir(server.root.join(folder)).is_ok_and(|all| all.count() > 0);
    assert!(!server.root.join("mine/screens/two").exists() && !is_left("cache"));
    drop(held);
    copy(&server, "screens", "two", &mine);
    assert!(server.root.join("mine/screens/two/files/a.png").is_file());

    for from in [
        "mine/..",
        "../mine/desk",
        "mine/desk/files",
        "mine/none",
        "a.b/../x",
        "sidegrid/none",
        "mine\\desk",
    ] {
        let (status, _) = post(
            &server,
            "/api/files/screens/three/copy",
            &json!({ "from": from }),
        );
        assert!([400, 404].contains(&status), "{from}: {status}");
    }
    for path in [
        "/api/files/screens/..%2fx/copy",
        "/api/files/screens/con/copy",
        "/api/files/changes/sidegrid%2fclassic/copy",
        "/api/check/screens/..%2f..%2fstate",
    ] {
        let (status, _) = post(&server, path, &mine);
        assert!([400, 404].contains(&status), "{path}: {status}");
    }
    for path in [
        "/api/screens/mine/desk/screen.json",
        "/api/screens/mine/desk/files/..%2fscreen.json",
        "/api/screens/mine/desk/files/%2e%2e/%2e%2e/two/files/a.png",
        "/api/screens/mine/..%2fscreens%2fdesk/files/a.png",
        "/api/screens/mine/desk/files/c:a.png",
    ] {
        assert_eq!(server.as_app("GET", path, &[], b"").status, 404, "{path}");
    }

    // Looked at, and nothing is written.
    let (status, said) = post(&server, "/api/check/screens/four", &json!({ "format": 1 }));
    let _: types::WireChecked = serde_json::from_value(said.clone()).expect("as the schema has it");
    assert_eq!(
        (status, &said["findings"][0]["level"]),
        (200, &json!("error"))
    );
    assert!(!server.root.join("mine/screens/four").exists());

    // What was changed about a theme goes, and can be had back from the trash.
    let changes = "/api/files/changes/sidegrid%2Fclassic";
    let doc = json!({ "format": 1, "theme": "sidegrid/classic" }).to_string();
    let put = server.as_app("PUT", changes, &NEW, doc.as_bytes());
    let tag = put.header("etag").expect("a version").to_string();
    let stale = server.as_app("DELETE", changes, &[("If-Match", "\"0\"")], b"");
    assert_eq!((stale.status, code(&stale).as_str()), (409, "stale"));
    assert_eq!(
        server
            .as_app("DELETE", changes, &[("If-Match", &tag)], b"")
            .status,
        204
    );
    assert!(
        !server
            .root
            .join("mine/changes/sidegrid/classic.json")
            .exists()
    );
    let trash = fs::read_dir(server.root.join("state/trash")).expect("the trash");
    let thrown = trash
        .flatten()
        .next()
        .expect("one")
        .path()
        .join("changes/sidegrid/classic.json");
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(thrown).expect("kept")).expect("JSON")["format"],
        1
    );
}

/// What the next `files` event says.
fn next(page: &mut Page) -> Vec<Value> {
    page.until("event: files").expect("an event");
    let data = page.until("data: ").expect("its data");
    let data: Value = serde_json::from_str(data.trim_start_matches("data: ")).expect("JSON");
    let _: types::WireLiveFiles = serde_json::from_value(data.clone()).expect("as the schema");
    data["files"].as_array().expect("a list").clone()
}

#[test]
fn every_change_is_told_once_whoever_made_it_and_never_to_a_display() {
    let server = Server::start("changes");
    let desk = |title: &str| {
        let mut desk = screen(&json!([]));
        desk["title"] = title.into();
        serde_json::to_string_pretty(&desk).expect("JSON")
    };
    let put = |title: &str, headers: &[(&str, &str)]| {
        let done = server.as_app(
            "PUT",
            "/api/files/screens/desk",
            headers,
            desk(title).as_bytes(),
        );
        assert!(done.status < 300);
        done.header("etag").expect("a version").to_string()
    };
    let mut tag = put("One", &NEW);
    let key = format!("Bearer {}", server.pair("displays"));
    let mut display = Page::with(&server, &key, "names=");
    assert!(display.until("event: page").is_some());
    let mut page = Page::with(&server, &server.token, "names=");
    page.until("event: open").expect("open");
    let one = |version: &str| {
        vec![json!({ "kind": "screens", "id": "desk", "version": version.trim_matches('"') })]
    };

    // Another window. The version is the one that was answered, so whoever saved it knows its own.
    for title in ["Two", "Three"] {
        tag = put(title, &[("If-Match", &tag)]);
        assert_eq!(next(&mut page), one(&tag));
    }
    // By hand: written in two steps, and then in a new file that takes its place, as many editors do. After each, a save by a window
    // is the very next that is told, so nothing was told twice.
    let file = server.root.join("mine/screens/desk/screen.json");
    let now = || {
        let reply = server.as_app("GET", "/api/files/screens/desk", &[], b"");
        reply.header("etag").expect("a version").to_string()
    };
    let by_hand: [&dyn Fn(&str); 2] = [
        &|text| {
            fs::write(&file, b"").expect("emptied");
            fs::write(&file, text).expect("written");
        },
        &|text| {
            let new = file.with_extension("tmp");
            fs::write(&new, text).expect("written");
            fs::remove_file(&file).expect("away");
            fs::rename(&new, &file).expect("there");
        },
    ];
    for (i, write) in by_hand.iter().enumerate() {
        write(&desk(&format!("Hand {i}")));
        assert_eq!(next(&mut page), one(&now()), "{i}");
        // Two more looks, in which it could be told again.
        std::thread::sleep(Duration::from_millis(1200));
        tag = put(&format!("Window {i}"), &[("If-Match", &now())]);
        assert_eq!(next(&mut page), one(&tag), "{i}");
    }
    // A picture beside it, all of a copy in one, and an install.
    fs::create_dir_all(file.with_file_name("files")).expect("made");
    fs::write(file.with_file_name("files").join("a.png"), b"a").expect("written");
    let told_of = next(&mut page);
    assert_eq!(
        (told_of.len(), &told_of[0]["file"]),
        (1, &json!("files/a.png"))
    );
    copy(&server, "screens", "two", &json!({ "from": "mine/desk" }));
    assert_eq!(next(&mut page).len(), 2);
    let setup = Setup::new(Helper::new("", "", [""; 0])).answers(false);
    let made = std::env::temp_dir().join(format!("sidegrid-made-changes-{}", std::process::id()));
    fs::create_dir_all(&made).expect("made");
    let bytes = packed(
        &create(Kind::Widget, "acme.dial", &made).expect("made"),
        &setup,
    );
    let _ = fs::remove_dir_all(&made);
    let offer = told(&server.as_app("POST", "/api/packages", &[], &bytes.expect("packed")));
    let path = format!(
        "/api/package-offers/{}",
        offer["offer"].as_str().expect("an offer")
    );
    assert_eq!(
        server.as_app("POST", &path, &[], br#"{"yes":true}"#).status,
        204
    );
    let told_of = next(&mut page);
    assert_eq!(
        (told_of.len(), &told_of[0]["kind"], &told_of[0]["id"]),
        (1, &json!("packages"), &json!("acme.dial"))
    );
    // Gone with all that lay beside it.
    let two = server.as_app("GET", "/api/files/screens/two", &[], b"");
    let two = two.header("etag").expect("a version").to_string();
    server.as_app(
        "DELETE",
        "/api/files/screens/two",
        &[("If-Match", &two)],
        b"",
    );
    let told_of = next(&mut page);
    assert!(
        told_of.len() == 2 && told_of.iter().all(|f| f.get("version").is_none()),
        "{told_of:?}"
    );

    // All that the display ever heard, to its end.
    server.as_app("DELETE", "/api/displays/desk/key", &[], b"");
    let mut heard = String::new();
    while let Some(line) = display.until("event: ") {
        heard.push_str(&line);
    }
    assert!(
        heard.contains("event: pair") && !heard.contains("event: files"),
        "{heard}"
    );
}

#[test]
fn the_alerts_of_a_screen_come_when_they_are_asked_for_and_each_page_has_its_own_connection() {
    let server = Server::start("alerts-come");
    install(&server, "f3nn3x.everything", |folder| {
        for widget in ["all", "drawn"] {
            fs::remove_dir_all(folder.join("widgets").join(widget)).expect("away");
        }
        let file = folder.join("screens/all/screen.json");
        let mut doc: Value = serde_json::from_slice(&fs::read(&file).expect("read")).expect("JSON");
        let shows = json!({ "value": "pkg.f3nn3x.everything.*.cpu" });
        for page in 0..2 {
            doc["pages"][page]["cards"] = json!([{
                "id": format!("card-{page}"), "widget": "sidegrid/value", "at": [0, 0, 6, 6], "settings": shows
            }]);
        }
        // It lights a card of the second page, and another one says nothing of where it is.
        let of_box = |id: &str, more: &str| {
            let when = json!({ "value": "pkg.f3nn3x.everything.*.cpu", "above": 90 });
            json!({ "id": id, "title": id, "severity": "info", "when": when, "highlight": [more] })
        };
        let alerts = doc["alerts"].as_array_mut().expect("a list");
        alerts.push(of_box("lights", "card-1"));
        let mut unsure = of_box("unsure", "");
        unsure.as_object_mut().map(|own| own.remove("highlight"));
        alerts.push(unsure);
        fs::write(file, doc.to_string()).expect("written");
        let file = folder.join("sidegrid.json");
        let mut doc: Value = serde_json::from_slice(&fs::read(&file).expect("read")).expect("JSON");
        doc["needs"] = json!({ "sidegrid": "2.0.0" });
        fs::write(file, doc.to_string()).expect("written");
    });
    let state = |file: &str, doc: Value| {
        fs::write(server.root.join("state").join(file), doc.to_string()).expect("written");
    };
    let of = "f3nn3x.everything/box";
    let boxed =
        |id: &str| json!({ "id": id, "title": id, "for": of, "address": "https://box.local:8006" });
    state(
        "connections.json",
        json!({ "format": 1, "connections": [boxed("one"), boxed("two")] }),
    );
    let mine =
        json!({ "id": "alert-1", "title": "Mine", "severity": "info", "when": "game.running" });
    state("alerts.json", json!({ "format": 1, "alerts": [mine] }));
    let asked = json!({
        "from": "f3nn3x.everything/all", "connections": { of: "one" }, "pages": { "extra": { of: "two" } }, "alerts": true
    });
    // What the user lets their own alerts read says nothing of one that comes along.
    let allowed = json!({ "format": 1, "notices": { "apps": ["Mail"], "every": true } });
    state("settings.json", allowed.clone());
    let said = copy(&server, "screens", "rack", &asked);
    let rack = read(&server, "mine/screens/rack/screen.json");
    let shown = [0, 1].map(|page| rack["pages"][page]["cards"][0]["settings"]["value"].clone());
    assert_eq!(
        shown,
        ["one", "two"].map(|id| format!("pkg.f3nn3x.everything.{id}.cpu"))
    );
    let alerts = read(&server, "state/alerts.json")["alerts"].clone();
    assert_eq!(alerts[0], mine);
    let busy = &alerts[1];
    // It goes to the second page.
    assert_eq!(busy["when"]["value"], "pkg.f3nn3x.everything.two.cpu");
    assert_eq!(
        (&busy["screens"][0], &busy["go"]["screen"]),
        (&json!("mine/rack"), &json!("mine/rack"))
    );
    // It shows notifications, there is no OBS, and nobody can tell which box the last one is about.
    let off = [1, 2, 3, 4, 5].map(|at| alerts[at]["off"] == true);
    assert_eq!(off, [false, true, true, false, true], "{alerts}");
    assert_eq!(alerts[4]["when"]["value"], "pkg.f3nn3x.everything.two.cpu");
    let say = said["say"].as_str().expect("it is said");
    assert!(
        say.contains("“A message”") && say.ends_with("about: “unsure”."),
        "{say}"
    );
    // Nothing that comes along allows anything.
    let now = read(&server, "state/settings.json");
    assert_eq!(now["notices"], allowed["notices"]);
}
