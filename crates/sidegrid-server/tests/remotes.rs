//! What a remote can do and what it is told, as it asks over the network, and that it costs the displays nothing.
use crate::support;

use serde_json::{Value, json};
use sidegrid_formats::types;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};
use support::{Page, Server, code, told};

const LIVE: &str = "/api/control/live";
/// What nobody but the displays and the studio may read.
const PRIVATE: [&str; 4] = [
    "Call the doctor",
    "example.com",
    "media.cover",
    "calendar.next",
];

fn put(server: &Server, path: &str, doc: &Value) {
    let new = [("If-None-Match", "*")];
    let done = server.as_app("PUT", path, &new, doc.to_string().as_bytes());
    assert_eq!(done.status, 201, "{}", String::from_utf8_lossy(&done.body));
}

fn screen() -> Value {
    let card = json!({ "id": "a", "widget": "sidegrid/value", "at": [0, 0, 1, 1], "settings": { "value": "calendar.next" } });
    json!({
        "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic", "island": { "rules": [] },
        "pages": [
            { "id": "one", "title": "One", "icon": "home", "cards": [card] },
            { "id": "two", "title": "Two", "icon": { "letters": "2" }, "cards": [], "island": false },
            { "id": "three", "title": "Three", "icon": "https://example.com/icon.png", "cards": [] },
            { "id": "four", "title": "Four", "icon": "{media.cover}", "cards": [] }
        ]
    })
}

/// Lets a remote in by this name, and gives what it shows as its key.
fn let_in(server: &Server, title: &str) -> String {
    let (typed, secret) = server.wait();
    let done = server.let_in("remotes", &typed, &json!({ "title": title }));
    assert_eq!(done.status, 201);
    let key = told(&server.fetch(&secret))["key"].clone();
    format!("Bearer {}", key.as_str().expect("a key"))
}

fn change(server: &Server, key: &str, body: &Value) -> (u16, String) {
    let headers = [("Authorization", key)];
    let done = server.ask(
        "POST",
        "/api/control",
        &headers,
        body.to_string().as_bytes(),
    );
    let why = if done.status < 400 {
        String::new()
    } else {
        code(&done)
    };
    (done.status, why)
}

/// A live connection of a remote.
struct Remote(BufReader<TcpStream>);

impl Remote {
    fn open(server: &Server, key: &str) -> Self {
        let host = format!("127.0.0.1:{}", server.port);
        let mut stream = TcpStream::connect(&host).expect("connected");
        let patience = Some(support::PATIENCE);
        stream.set_read_timeout(patience).expect("set");
        let ask = format!("GET {LIVE} HTTP/1.1\r\nHost: {host}\r\nAuthorization: {key}\r\n\r\n");
        stream.write_all(ask.as_bytes()).expect("asked");
        Self(BufReader::new(stream))
    }

    /// The next line that begins like this. None when it ended before.
    fn line(&mut self, front: &str) -> Option<String> {
        loop {
            let mut line = String::new();
            // The last piece of an answer is one without anything in it. The connection itself is there for another request.
            if self.0.read_line(&mut line).ok()? == 0 || line == "0\r\n" {
                return None;
            }
            if line.starts_with(front) {
                return Some(line);
            }
        }
    }

    /// What it is told next that is like this.
    fn until(&mut self, is_it: impl Fn(&Value) -> bool) -> Value {
        loop {
            self.line("event: state").expect("it is told");
            let line = self.line("data: ").expect("it is told");
            for private in PRIVATE {
                assert!(!line.contains(private), "{private} in {line}");
            }
            let state = line.trim_start_matches("data: ");
            let _: types::WireControlState = serde_json::from_str(state).expect("as the schema");
            let state = serde_json::from_str(state).expect("JSON");
            if is_it(&state) {
                return state;
            }
        }
    }
}

#[test]
fn a_remote_hears_what_changes_and_nothing_private() {
    let server = Server::start("remote-live");
    put(&server, "/api/files/screens/desk", &screen());
    let alert = json!({ "id": "late", "title": "It is late", "text": PRIVATE[0], "severity": "danger",
        "when": { "value": "clock.day", "above": -1 }, "look": { "style": "card", "seconds": 0 } });
    let alerts = json!({ "format": 1, "alerts": [alert] });
    put(&server, "/api/files/alerts", &alerts);
    let display = format!("Bearer {}", server.pair("displays"));
    let key = let_in(&server, "Phone");
    let mut remote = Remote::open(&server, &key);
    assert!(remote.line("event: open").is_some());
    let off = remote.until(|state| state["alerts"] == 1);
    assert_eq!(off["displays"][0]["connected"], false);
    assert_eq!(
        off["tests"],
        json!([{ "id": "late", "title": "It is late" }])
    );
    let screens = off["screens"].as_array().expect("a list");
    let desk = json!({ "name": "mine/desk", "title": "Desk" });
    let starter = json!({ "name": "sidegrid/starter", "title": "Starter" });
    assert!(screens.contains(&desk) && screens.contains(&starter));
    let mut page = Page::with(&server, &display, "names=");
    let on = remote.until(|state| state["displays"][0]["connected"] == true);
    let pages = json!([
        { "id": "one", "title": "One", "icon": "home" },
        { "id": "two", "title": "Two", "icon": { "letters": "2" } },
        { "id": "three", "title": "Three" },
        { "id": "four", "title": "Four" }
    ]);
    assert_eq!(on["displays"][0]["pages"], pages);

    // What a finger does on the display is here within half a second.
    let touch = |to: &str| {
        let body = json!({ "page": to }).to_string();
        let headers = [("Authorization", display.as_str())];
        server.ask("POST", "/api/touch", &headers, body.as_bytes())
    };
    let shows = |to: &'static str| move |state: &Value| state["displays"][0]["page"] == to;
    std::thread::sleep(Duration::from_millis(300));
    let began = Instant::now();
    assert_eq!(touch("three").status, 204);
    remote.until(shows("three"));
    assert!(began.elapsed() < Duration::from_millis(500));

    let does = |body: Value| change(&server, &key, &body);
    let done = (204, String::new());
    assert_eq!(does(json!({ "display": "desk", "turn": "next" })), done);
    remote.until(shows("four"));
    assert_eq!(does(json!({ "turn": "next", "lock": true })), done);
    let locked = remote.until(shows("one"));
    assert_eq!(locked["displays"][0]["locked"], true);
    assert_eq!(does(json!({ "lock": true })), done, "it stays locked");
    assert_eq!(does(json!({ "turn": "back" })), (409, "locked".into()));
    assert_eq!(does(json!({ "lock": false })), done);
    let open = remote.until(|state| state["displays"][0]["locked"] == false);
    assert_eq!(open["alerts"], 1);
    assert_eq!(does(json!({ "display": "desk", "seen": true })), done);
    remote.until(|state| state["alerts"] == 0);
    assert_eq!(does(json!({ "seen": true })), done, "there can be none");

    // All of it or nothing: also when the last of it can't be.
    let wrong = json!({ "page": "two", "test": "none" });
    assert_eq!(does(wrong), (404, "missing".into()));
    assert_eq!(does(json!({ "test": "late", "brightness": 40 })), done);
    let tried = remote.until(|state| state["alerts"] == 1);
    assert_eq!(tried["displays"][0]["page"], "one");
    assert_eq!(does(json!({ "seen": true, "mute": 5 })), done);
    remote.until(|state| state["alerts"] == 0 && state["muted"].is_number());
    // That it is over is told then, and not when something else happens.
    let began = Instant::now();
    assert_eq!(does(json!({ "mute": 0.01 })), done);
    remote.until(|state| state["muted"].is_null());
    assert!(began.elapsed() < Duration::from_secs(5));

    // The island, on a page that has one and on one that has none.
    assert_eq!(does(json!({ "island": false })), done);
    remote.until(|state| state["displays"][0]["island"] == false);
    assert_eq!(does(json!({ "island": true })), done);
    remote.until(|state| state["displays"][0]["island"] == true);
    let none = json!({ "page": "two", "island": true });
    assert_eq!(does(none), (409, "island".into()));
    assert_eq!(does(json!({ "page": "two" })), done);
    remote.until(|state| state["displays"][0]["island"] == false);
    assert_eq!(does(json!({ "island": true })), (409, "island".into()));
    assert_eq!(does(json!({ "turn": "next", "island": true })), done);

    let nobody = json!({ "display": "none", "reload": true });
    assert_eq!(does(nobody), (404, "missing".into()));
    assert_eq!(does(json!({ "reload": true })), done);
    assert!(page.until("event: reload").is_some());
    // Its name is asked for on this PC, and changes nothing.
    let name = |body: &Value| {
        let body = body.to_string();
        let answer = server.as_app("POST", "/api/displays/name", &[], body.as_bytes());
        answer.status
    };
    let before = server.ask("GET", "/api/control", &[("Authorization", &key)], b"");
    assert_eq!(name(&json!({ "display": "desk" })), 204);
    assert!(page.until("event: name").is_some());
    let said = page.until("data: ").expect("its name");
    assert!(said.contains("\"title\""), "{said}");
    assert_eq!(name(&json!({})), 204);
    assert!(page.until("event: name").is_some());
    assert_eq!(name(&json!({ "display": "none" })), 404);
    let now = server.ask("GET", "/api/control", &[("Authorization", &key)], b"");
    assert_eq!(told(&now)["displays"], told(&before)["displays"]);
    let mut later = Page::with(&server, &display, "names=");
    let said = later.heard("event: values").expect("what is now");
    assert!(!said.contains("reload"), "one that opens later is new");
    let headers = [("Authorization", key.as_str())];
    let now = server.ask("GET", "/api/control", &headers, b"");
    let _: types::WireControlState = serde_json::from_slice(&now.body).expect("as the schema");
}

#[test]
fn a_remote_that_is_sent_away_hears_nothing_more() {
    let server = Server::start("remote-away");
    let first = let_in(&server, "Phone");
    let mut open = Remote::open(&server, &first);
    open.until(|_| true);
    let remotes = || told(&server.as_app("GET", "/api/remotes", &[], b""));
    let _: types::WireRemotes = serde_json::from_value(remotes()).expect("as the schema");
    assert_eq!(remotes()["remotes"][0]["connected"], true);
    // Its file can't be written: it ends all the same.
    let file = server.root.join("state/remotes.json");
    let before = std::fs::read(&file).expect("read");
    std::fs::remove_file(&file).expect("removed");
    std::fs::create_dir(&file).expect("in the way");
    std::thread::scope(|scope| {
        let began = Instant::now();
        let away = scope.spawn(|| server.as_app("DELETE", "/api/remotes/phone", &[], b""));
        assert!(open.line("event: pair").is_some());
        assert!(open.line("event: ").is_none(), "it ended");
        // Nobody waits for the disk with that.
        assert!(began.elapsed() < Duration::from_secs(1));
        assert_eq!(away.join().expect("an answer").status, 500);
    });
    assert_eq!(change(&server, &first, &json!({ "dim": 1 })).0, 401);
    // The file is there again with its key, and that is taken out without anybody asking for it.
    std::fs::remove_dir(&file).expect("out of the way");
    std::fs::write(&file, before).expect("written");
    let since = Instant::now();
    while std::fs::read_to_string(&file).map_or(true, |all| all.contains("Phone")) {
        assert!(since.elapsed() < support::PATIENCE, "it is still in it");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(change(&server, &first, &json!({ "dim": 1 })).0, 401);
    // Another one by its name is another one.
    let second = let_in(&server, "Phone");
    assert_eq!(remotes()["remotes"][0]["connected"], false);
    let status = |key: &str| Remote::open(&server, key).line("HTTP/1.1 ").expect("said");
    assert!(status(&first).contains("401") && status(&second).contains("200"));
}

/// Many remotes with many connections, none of which reads what comes.
#[test]
fn remotes_take_no_place_of_a_display() {
    let server = Server::start("remote-crowd");
    put(&server, "/api/files/screens/desk", &screen());
    let display = format!("Bearer {}", server.pair("displays"));
    let keys: Vec<_> = (0..12)
        .map(|n| let_in(&server, &format!("R {n}")))
        .collect();
    let mut crowd = Vec::new();
    let mut refused = 0;
    for key in &keys {
        for _ in 0..3 {
            let mut one = Remote::open(&server, key);
            let status = one.line("HTTP/1.1 ").expect("said");
            refused += usize::from(status.contains("503"));
            crowd.push(one);
        }
    }
    assert_eq!(refused, 4, "32 of 36 have a place");
    // One more of the first, and its oldest has to go.
    let _more = Remote::open(&server, &keys[0]);
    let mut oldest = crowd.remove(0);
    while oldest.line("event: ").is_some() {}
    let mut page = Page::with(&server, &display, "names=");
    for n in 0..40 {
        let to = if n % 2 == 0 { "two" } else { "one" };
        assert_eq!(change(&server, &keys[1], &json!({ "page": to })).0, 204);
        assert!(page.until(&format!("\"page\":\"{to}\"")).is_some());
    }
}
