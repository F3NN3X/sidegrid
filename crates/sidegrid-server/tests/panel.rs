//! Who hears the fingers on a touchscreen that is read over USB. A recording stands in its place: this never looks for a real one,
//! and isn't there in a release build, which knows no others.
#![cfg(debug_assertions)]
use crate::support;

use serde_json::{Value, json};
use sidegrid_formats::types;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;
use support::{Server, code, command, told};

const PORT: &str = "PCIROOT(0)-4.2";

/// What a page hears of the fingers.
struct Glass(BufReader<TcpStream>);

impl Glass {
    fn open(server: &Server, key: &str) -> Self {
        let host = format!("127.0.0.1:{}", server.port);
        let mut stream = TcpStream::connect(&host).expect("connected");
        let patience = Some(support::PATIENCE);
        stream.set_read_timeout(patience).expect("set");
        let ask =
            format!("GET /api/panel HTTP/1.1\r\nHost: {host}\r\nAuthorization: {key}\r\n\r\n");
        stream.write_all(ask.as_bytes()).expect("asked");
        Self(BufReader::new(stream))
    }

    /// The next that is like this. None when it ended before.
    fn until(&mut self, is_it: impl Fn(&Value) -> bool) -> Option<Value> {
        loop {
            let mut line = String::new();
            if self.0.read_line(&mut line).ok()? == 0 || line == "0\r\n" {
                return None;
            }
            let Some(said) = line.strip_prefix("data: ") else {
                continue;
            };
            let _: types::WirePanel = serde_json::from_str(said).expect("as the schema");
            let said = serde_json::from_str(said).expect("JSON");
            if is_it(&said) {
                return Some(said);
            }
        }
    }

    fn state(&mut self, state: &str) -> Value {
        self.until(|said| said["state"] == state)
            .expect("it says so")
    }
}

/// A folder that goes with the test, after the server in it.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A server with a recording plugged in. It is dropped before its folder.
fn with_one(name: &str) -> (Folder, Server) {
    let root = std::env::temp_dir().join(format!("sidegrid-panel-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let screens = root.join("touchscreens");
    std::fs::create_dir_all(&screens).expect("made");
    let recording = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sidegrid-touch/recordings/two-finger.jsonl"
    );
    let own = screens.join(format!("{PORT}.jsonl"));
    std::fs::copy(recording, own).expect("copied");
    let folder = Folder(root.clone());
    let root = root.join("data");
    let mut command = command(&root);
    command.env("SIDEGRID_TOUCH", &screens);
    (folder, Server::by(root, command))
}

fn set(server: &Server, panel: &Value) {
    let path = "/api/files/displays";
    let now = server.as_app("GET", path, &[], b"");
    let version = now.header("etag").expect("a version").to_string();
    let mut doc = told(&now);
    for display in doc["displays"].as_array_mut().expect("displays") {
        if display["id"] == "desk" {
            let display = display.as_object_mut().expect("a display");
            display.remove("panel");
            if !panel.is_null() {
                display.insert("panel".into(), panel.clone());
            }
        }
    }
    let done = server.as_app(
        "PUT",
        path,
        &[("If-Match", &version)],
        doc.to_string().as_bytes(),
    );
    assert_eq!(done.status, 200, "{}", String::from_utf8_lossy(&done.body));
}

#[test]
fn only_the_page_that_a_display_has_open_hears_its_fingers() {
    let (_folder, server) = with_one("fingers");
    let key = format!("Bearer {}", server.pair("displays"));
    let get = |path: &str, key: &str| server.ask("GET", path, &[("Authorization", key)], b"");
    let refused = |key: &str| {
        let answer = get("/api/panel", key);
        (answer.status, code(&answer))
    };
    // Off until it has a panel, and never for the app.
    assert_eq!(refused(&key), (404, "no-panel".into()));
    assert_eq!(refused(&server.token), (403, "not-yours".into()));
    let list = || {
        let answer = server.as_app("GET", "/api/touchscreens", &[], b"");
        let _: types::WireTouchscreens =
            serde_json::from_slice(&answer.body).expect("as the schema");
        told(&answer)
    };
    assert_eq!(list()["touchscreens"][0]["port"], PORT);
    assert_eq!(list()["displays"], json!([]));

    set(
        &server,
        &json!({ "port": PORT, "width": 1920, "height": 550 }),
    );
    let mut first = Glass::open(&server, &key);
    let state = first.state("connected");
    assert_eq!(
        (&state["width"], &state["height"]),
        (&json!(1920.0), &json!(550.0))
    );
    first
        .until(|said| said["fingers"][0]["is"] == "down")
        .expect("a finger");
    assert_eq!(
        list()["displays"],
        json!([{ "id": "desk", "state": "connected" }])
    );
    // Of the panel the page knows that there is one, and not which.
    assert_eq!(told(&get("/api/screen", &key))["display"]["panel"], true);

    // The page that came last has them, until it is gone.
    let mut second = Glass::open(&server, &key);
    second.state("connected");
    first.state("elsewhere");
    second
        .until(|said| said["fingers"].is_array())
        .expect("a finger");
    drop(second);
    let after = first.until(|_| true).expect("it goes on");
    assert_eq!(after["state"], "connected", "before any finger");

    // Another one of the PC, and then none.
    set(&server, &json!({ "port": "another" }));
    let since = first.state("missing")["since"].as_u64().expect("a time");
    let gone = json!([{ "id": "desk", "state": "missing", "since": since }]);
    assert_eq!(list()["displays"], gone);
    // It lies another way, and is still gone: nothing else is said in between.
    set(&server, &json!({ "port": "another", "turn": 90 }));
    assert_eq!(first.state("missing")["since"], since);
    assert_eq!(list()["displays"], gone);
    set(&server, &json!({ "port": PORT, "turn": 90 }));
    assert_eq!(first.state("connected")["since"], Value::Null);
    let away = server.as_app("DELETE", "/api/displays/desk/key", &[], b"");
    assert_eq!(away.status, 204);
    while first.until(|_| true).is_some() {}
    assert_eq!(refused(&key).0, 401);
}

#[test]
fn a_set_up_reads_what_no_file_names_and_only_as_long_as_the_studio_goes_on() {
    let (_folder, server) = with_one("setup");
    let key = format!("Bearer {}", server.pair("displays"));
    let path = "/api/displays/desk/setup";
    let as_display = |how: &str, path: &str, body: &Value| {
        let body = body.to_string();
        server.ask(how, path, &[("Authorization", &key)], body.as_bytes())
    };
    let put_by = |by: &str, takes: bool, step: &str, panel: Value| {
        let show = json!({ "step": step, "say": "Touch the circle", "at": [0.1, 0.2] });
        let mut asked = json!({ "show": show, "by": by, "takes": takes });
        if !panel.is_null() {
            asked["panel"] = panel;
        }
        server.as_app("PUT", path, &[], asked.to_string().as_bytes())
    };
    let put = |step: &str, panel: Value| put_by("me", false, step, panel);
    let now = |answer: &sidegrid_server::client::Reply| {
        assert_eq!(
            answer.status,
            200,
            "{}",
            String::from_utf8_lossy(&answer.body)
        );
        let _: types::WireTouchSetupNow =
            serde_json::from_slice(&answer.body).expect("as the schema");
        told(answer)
    };
    // The display's own page can't begin one, and has nothing to tell when there is none.
    let touch = json!({ "step": "one", "at": [0.5, 0.5], "fingers": 1 });
    let show =
        json!({ "show": { "step": "one", "say": "Mine" }, "by": "me", "panel": { "port": PORT } });
    assert_eq!(as_display("PUT", path, &show).status, 401);
    assert_eq!(as_display("DELETE", path, &json!({})).status, 401);
    assert_eq!(as_display("POST", "/api/setup", &touch).status, 409);
    assert_eq!(put("one", json!({ "port": PORT, "turn": 45 })).status, 422);

    assert_eq!(
        now(&put("one", json!({ "port": PORT })))["touches"],
        json!([])
    );
    let mut glass = Glass::open(&server, &key);
    glass.state("connected");
    assert_eq!(as_display("POST", "/api/setup", &touch).status, 204);
    let late = json!({ "step": "before", "at": [0.5, 0.5], "fingers": 1 });
    assert_eq!(as_display("POST", "/api/setup", &late).status, 204);
    let said = now(&put("one", json!({ "port": PORT })));
    assert_eq!(said["touches"].as_array().expect("touches").len(), 1);
    assert_eq!(said["state"], "connected");
    // At another step nothing of the one before counts, and without a panel the touchscreen is free.
    assert_eq!(as_display("POST", "/api/setup", &touch).status, 204);
    assert_eq!(now(&put("two", Value::Null))["touches"], json!([]));
    let all = server.as_app("GET", "/api/touchscreens", &[], b"");
    assert_eq!(told(&all)["displays"], json!([]));
    while glass.until(|_| true).is_some() {}

    // Another page of the studio gets it only when it takes it, and then the first one can't even end it.
    let other = put_by("other", false, "one", Value::Null);
    assert_eq!((other.status, code(&other)), (409, "elsewhere".into()));
    now(&put_by("other", true, "one", Value::Null));
    assert_eq!(code(&put("one", Value::Null)), "elsewhere");
    let end = |by: &str| {
        server
            .as_app("DELETE", &format!("{path}?by={by}"), &[], b"")
            .status
    };
    assert_eq!(end("me"), 204);
    assert_eq!(code(&put("one", Value::Null)), "elsewhere");
    assert_eq!(end("other"), 204);

    // The studio is gone, and nothing was saved of it.
    now(&put("three", json!({ "port": PORT })));
    let mut glass = Glass::open(&server, &key);
    glass.state("connected");
    while glass.until(|_| true).is_some() {}
    let answer = as_display("GET", "/api/panel", &Value::Null);
    assert_eq!((answer.status, code(&answer)), (404, "no-panel".into()));
}

#[test]
fn the_main_switch_lets_every_touchscreen_go_and_back_on_all_goes_on() {
    let (_folder, server) = with_one("off");
    let key = format!("Bearer {}", server.pair("displays"));
    let turn = |reads: bool| {
        let path = "/api/files/settings";
        let now = server.as_app("GET", path, &[], b"");
        let version = [now
            .header("etag")
            .map_or(("If-None-Match", "*"), |own| ("If-Match", own))];
        let doc = json!({ "format": 1, "touch": { "read": reads } }).to_string();
        let done = server.as_app("PUT", path, &version, doc.as_bytes());
        assert!(matches!(done.status, 200 | 201), "{}", done.status);
    };
    let list = || told(&server.as_app("GET", "/api/touchscreens", &[], b""));
    // With WinUSB it can be anything, until a display was set up with it.
    assert_eq!(list()["touchscreens"][0]["known"], Value::Null);
    // Of one that was set up before the numbers were kept, only that it can be read says it.
    set(&server, &json!({ "port": PORT }));
    assert_eq!(list()["touchscreens"][0]["known"], Value::Null);
    let mut glass = Glass::open(&server, &key);
    glass.state("connected");
    assert_eq!(list()["touchscreens"][0]["known"], true);

    turn(false);
    // The answer to the save came once it was let go.
    let all = list();
    let off = (&all["off"], &all["displays"]);
    assert_eq!(off, (&json!(true), &json!([{ "id": "desk" }])));
    glass.state("off");
    let mut later = Glass::open(&server, &key);
    later.state("off");
    // Nor is it read for a set-up, which is told why.
    let show = json!({ "step": "one", "say": "Touch the circle" });
    let asked = json!({ "show": show, "by": "me", "panel": { "port": PORT } }).to_string();
    let put = || {
        let path = "/api/displays/desk/setup";
        told(&server.as_app("PUT", path, &[], asked.as_bytes()))
    };
    let now = put();
    assert_eq!((&now["off"], &now["state"]), (&json!(true), &Value::Null));
    assert_eq!(list()["displays"], json!([]));
    server.as_app("DELETE", "/api/displays/desk/setup?by=me", &[], b"");

    let mut waits = Glass::open(&server, &key);
    waits.state("off");
    turn(true);
    waits.state("connected");
    assert_eq!(list()["off"], Value::Null);
    assert_eq!(put()["off"], Value::Null);
    set(&server, &Value::Null);
    assert_eq!(list()["touchscreens"][0]["known"], true, "also after that");
}

#[test]
fn a_touchscreen_is_lent_to_the_display_that_is_set_up_with_it_and_comes_back() {
    let (_folder, server) = with_one("lent");
    let desk = format!("Bearer {}", server.pair("displays"));
    let path = "/api/files/displays";
    let now = server.as_app("GET", path, &[], b"");
    let mut doc = told(&now);
    doc["displays"][0]["panel"] = json!({ "port": PORT });
    let wall = json!({ "id": "wall", "title": "Wall", "kind": "page" });
    doc["displays"].as_array_mut().expect("displays").push(wall);
    let version = [("If-Match", now.header("etag").expect("a version"))];
    let done = server.as_app("PUT", path, &version, doc.to_string().as_bytes());
    assert_eq!(done.status, 200);
    let given = server.as_app("POST", "/api/displays/wall/address", &[], b"");
    let wall = format!("Bearer {}", told(&given)["key"].as_str().expect("a key"));

    let mut its = Glass::open(&server, &desk);
    its.state("connected");
    let setup = "/api/displays/wall/setup";
    let show = json!({ "step": "one", "say": "Touch the circle" });
    let asked = json!({ "show": show, "by": "me", "panel": { "port": PORT } }).to_string();
    let put = || server.as_app("PUT", setup, &[], asked.as_bytes());
    assert_eq!(put().status, 200);
    let mut other = Glass::open(&server, &wall);
    // Never "wrong": the first one has let it go before this one opens it.
    let first = other.until(|said| said["state"].is_string());
    assert_eq!(first.expect("a state")["state"], "connected");
    its.state("elsewhere");
    // Another one is set up with it too: the first keeps it, for longer than it takes to look again.
    for _ in 0..12 {
        put();
        let desk = "/api/displays/desk/setup";
        assert_eq!(
            server.as_app("PUT", desk, &[], asked.as_bytes()).status,
            200
        );
        let all = told(&server.as_app("GET", "/api/touchscreens", &[], b""));
        let mut all = all["displays"].as_array().expect("displays").clone();
        all.sort_by_key(|one| one["id"].to_string());
        assert_eq!(
            all,
            [
                json!({ "id": "desk" }),
                json!({ "id": "wall", "state": "connected" })
            ]
        );
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    server.as_app("DELETE", "/api/displays/desk/setup?by=me", &[], b"");
    let end = server.as_app("DELETE", "/api/displays/wall/setup?by=me", &[], b"");
    assert_eq!(end.status, 204);
    drop(other);
    let back = its.until(|said| said["state"].is_string());
    assert_eq!(back.expect("a state")["state"], "connected");
}

#[test]
fn another_touchscreen_at_the_same_place_is_not_read_as_the_one_that_was_set_up() {
    let (folder, server) = with_one("other");
    let key = format!("Bearer {}", server.pair("displays"));
    set(&server, &json!({ "port": PORT, "usb": "0000:0000" }));
    let mut page = Glass::open(&server, &key);
    page.state("connected");
    // It is pulled out, and one of another make comes in its place.
    let screens = folder.0.join("touchscreens");
    let own = screens.join(format!("{PORT}.jsonl"));
    let away = folder.0.join("away.jsonl");
    std::fs::rename(&own, &away).expect("pulled out");
    page.state("missing");
    std::fs::write(own.with_extension("usb"), "222A:0001").expect("written");
    std::fs::rename(&away, &own).expect("plugged in");
    let why = page.state("wrong")["why"].to_string();
    assert!(why.contains("Another touchscreen"), "{why}");
    // It is set up now. Whichever is there is read when nobody said which.
    set(&server, &json!({ "port": PORT, "usb": "222A:0001" }));
    page.state("connected");
    set(&server, &json!({ "port": PORT, "usb": "0000:0000" }));
    page.state("wrong");
    set(&server, &json!({ "port": PORT }));
    page.state("connected");
    // And from when somebody did, no other one, though this one was open already.
    set(
        &server,
        &json!({ "port": PORT, "usb": "222A:0001", "turn": 90 }),
    );
    page.state("connected");
    std::fs::rename(&own, &away).expect("pulled out");
    page.state("missing");
    std::fs::write(own.with_extension("usb"), "1234:ABCD").expect("written");
    std::fs::rename(&away, &own).expect("plugged in");
    page.state("wrong");
}

#[test]
fn a_server_of_a_test_reads_no_real_touchscreen() {
    let server = Server::start("panel-none");
    let key = format!("Bearer {}", server.pair("displays"));
    set(&server, &json!({ "port": PORT }));
    let mut page = Glass::open(&server, &key);
    let why = page.state("wrong")["why"].to_string();
    assert!(why.contains("debug build"), "{why}");
    let all = server.as_app("GET", "/api/touchscreens", &[], b"");
    assert_eq!(told(&all)["touchscreens"], json!([]));
}

#[test]
fn of_several_touchscreens_only_the_free_ones_are_read_until_one_is_touched() {
    let (folder, server) = with_one("several");
    let screens = folder.0.join("touchscreens");
    let whole = std::fs::read_to_string(screens.join(format!("{PORT}.jsonl"))).expect("read");
    let head = whole.lines().next().expect("what it is").to_string();
    // Nobody touches these until something is put beside them, and that goes when it is read.
    for port in ["a", "b", "hers"] {
        std::fs::write(screens.join(format!("{port}.jsonl")), &head).expect("written");
    }
    let next = |port: &str| screens.join(format!("{port}.next"));
    let touch = |port: &str| {
        let made = screens.join("made");
        std::fs::write(&made, &whole).expect("written");
        std::fs::rename(made, next(port)).expect("put");
    };
    let is_read = |port: &str| {
        std::thread::sleep(Duration::from_millis(1200));
        !next(port).exists()
    };
    let key = format!("Bearer {}", server.pair("displays"));
    let answer = server.as_app("GET", "/api/files/displays", &[], b"");
    let version = answer.header("etag").expect("a version").to_string();
    let mut doc = told(&answer);
    let other =
        json!({ "id": "side", "title": "Side", "kind": "page", "panel": { "port": "hers" } });
    doc["displays"]
        .as_array_mut()
        .expect("displays")
        .push(other);
    let from = [("If-Match", version.as_str())];
    let body = doc.to_string();
    let saved = server.as_app("PUT", "/api/files/displays", &from, body.as_bytes());
    assert_eq!(saved.status, 200);

    let path = "/api/displays/desk/setup";
    let put = |more: Value| {
        let show = json!({ "step": "one", "say": "Touch the circle", "at": [0.1, 0.2] });
        let mut asked = json!({ "show": show, "by": "me" });
        for (key, value) in more.as_object().into_iter().flatten() {
            asked[key] = value.clone();
        }
        let answer = server.as_app("PUT", path, &[], asked.to_string().as_bytes());
        assert_eq!(
            answer.status,
            200,
            "{}",
            String::from_utf8_lossy(&answer.body)
        );
        let _: types::WireTouchSetupNow =
            serde_json::from_slice(&answer.body).expect("as the schema");
        told(&answer)
    };
    let any = json!({ "ports": ["a", "b", "hers", "none"] });
    // Without a page of the display nobody hears a finger, so none is open.
    put(any.clone());
    touch("a");
    assert!(!is_read("a"));
    std::fs::remove_file(next("a")).expect("away");

    let mut glass = Glass::open(&server, &key);
    glass.state("connected");
    touch("hers");
    assert!(!is_read("hers"), "another display has it");
    assert_eq!(put(any.clone())["state"], "connected");
    touch("b");
    let is_down = |said: &Value| said["fingers"][0]["is"] == "down";
    glass.until(is_down).expect("a finger");
    // Whatever the page says of it.
    let said = json!({ "step": "one", "at": [0.5, 0.5], "usb": true, "port": "a" });
    let told = server.ask(
        "POST",
        "/api/setup",
        &[("Authorization", &key)],
        said.to_string().as_bytes(),
    );
    assert_eq!(told.status, 204);
    assert_eq!(put(any.clone())["touches"][0]["port"], "b");
    // From then on it is that one alone.
    put(json!({ "panel": { "port": "b" } }));
    touch("a");
    assert!(!is_read("a"), "it was let go");

    // It wasn't meant, so all of them are read again. That goes for those that are free, and as long as the set-up goes on.
    put(any.clone());
    glass.until(is_down).expect("a finger on the other one");
    assert!(is_read("a"));
    let ended = server.as_app("DELETE", &format!("{path}?by=me"), &[], b"");
    assert_eq!(ended.status, 204);
    touch("b");
    assert!(!is_read("b"), "nothing is set up");
    assert!(next("hers").exists());
}
