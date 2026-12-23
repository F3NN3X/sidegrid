//! Who hears the fingers on a touchscreen that is read over USB. A recording stands in its place: this never looks for a real one,
//! and isn't there in a release build, which knows no others.
#![cfg(debug_assertions)]
mod support;

use serde_json::{Value, json};
use sidegrid_formats::types;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::PathBuf;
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
            display["panel"] = panel.clone();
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
    first.state("missing");
    set(&server, &json!({ "port": PORT, "turn": 90 }));
    first.state("connected");
    let away = server.as_app("DELETE", "/api/displays/desk/key", &[], b"");
    assert_eq!(away.status, 204);
    while first.until(|_| true).is_some() {}
    assert_eq!(refused(&key).0, 401);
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
