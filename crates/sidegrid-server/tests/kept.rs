//! What a user made is as it was when it is opened again: after a start, from a backup, and after the server was killed while it saved. With
//! `SIDEGRID_TEST_FOLDER` the folder is made there, such as on a network drive (.github/workflows/over-1x.yml).
use crate::support;
use serde_json::{Value, json};
use sidegrid_server::client;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use support::{PATIENCE, Server, told};

const FIXTURES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../sidegrid-formats/tests/fixtures"
);
const CONNECTIONS: &str = "/api/files/connections";
const SCREEN: &str = "/api/files/screens/desk";

fn folder(name: &str) -> PathBuf {
    let on = std::env::var_os("SIDEGRID_TEST_FOLDER");
    let on = on.map_or_else(std::env::temp_dir, PathBuf::from);
    let root = on.join(format!("sidegrid-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    // The picture that the screen has beside it.
    let files = root.join("mine/screens/desk/files");
    fs::create_dir_all(&files).expect("made");
    let from = "packages/f3nn3x.everything/screens/all/files/desk.webp";
    let to = files.join("desk.webp");
    fs::copy(Path::new(FIXTURES).join(from), to).expect("copied");
    root
}

fn fixture(file: &str) -> Value {
    let text = fs::read(Path::new(FIXTURES).join(file)).expect("the file");
    serde_json::from_slice(&text).expect("JSON")
}

/// Without what the server writes in it itself.
fn read(server: &Server, path: &str) -> Value {
    let reply = server.as_app("GET", path, &[], b"");
    assert_eq!(reply.status, 200, "{path}");
    let mut doc = told(&reply);
    if path == CONNECTIONS {
        // What its fields hold is told to nobody, only that there is something.
        let text = fs::read(server.root.join("state/connections.json")).expect("the file");
        doc = serde_json::from_slice(&text).expect("JSON");
    }
    doc.as_object_mut().expect("a document").remove("savedBy");
    doc
}

fn put(server: &Server, path: &str, doc: &Value) {
    let before = server.as_app("GET", path, &[], b"");
    let which = match before.header("etag") {
        Some(tag) => ("If-Match", tag),
        None => ("If-None-Match", "*"),
    };
    let done = server.as_app("PUT", path, &[which], doc.to_string().as_bytes());
    let said = String::from_utf8_lossy(&done.body);
    assert!(done.status < 300, "{path}: {said}");
}

/// A screen with every field there is, changes to a theme, the displays and the connections.
fn everything() -> [(&'static str, Value); 4] {
    let mut displays = fixture("state/displays.json");
    // Only pairing gives a key.
    let first = displays["displays"][0].as_object_mut().expect("a display");
    first.remove("key");
    // One that OBS has: a backup leaves out what nobody knows.
    let mut connections = fixture("state/connections.json");
    connections["connections"][0]["fields"] = json!({ "mic": "Mic" });
    let changes = json!({
        "format": 1, "theme": "sidegrid/classic", "version": "1.0.0",
        "colors": { "": { "accent": "#aabbcc" }, "light": { "card": "#fefefe" } },
    });
    let screen = "packages/f3nn3x.everything/screens/all/screen.json";
    [
        (SCREEN, fixture(screen)),
        ("/api/files/changes/sidegrid%2Fclassic", changes),
        ("/api/files/displays", displays),
        (CONNECTIONS, connections),
    ]
}

#[test]
fn everything_a_user_made_is_the_same_after_a_start_and_from_a_backup() {
    let root = folder("kept");
    let mut server = Server::on(root.clone());
    let all = everything();
    let is_the_same = |server: &Server, when: &str| {
        for (path, doc) in &all {
            assert_eq!(&read(server, path), doc, "{path} {when}");
        }
    };
    for (path, doc) in &all {
        put(&server, path, doc);
    }
    is_the_same(&server, "once it is saved");

    server.child.kill().expect("killed");
    server.child.wait().expect("ended");
    let server = Server::on(root);
    is_the_same(&server, "after a start");

    let backup = told(&server.as_app("POST", "/api/backups", &[], b""));
    let [(_, mut screen), ..] = everything();
    screen["title"] = "Another".into();
    screen["pages"][1]["cards"] = json!([]);
    put(&server, SCREEN, &screen);
    let mut changes = all[1].1.clone();
    changes["colors"] = json!({});
    put(&server, all[1].0, &changes);
    let none = [("displays", "displays"), ("connections", "connections")];
    for (kind, list) in none {
        let mut doc = json!({ "format": 1 });
        doc[list] = json!([]);
        put(&server, &format!("/api/files/{kind}"), &doc);
    }
    let name = backup["name"].as_str().expect("a name");
    let path = format!("/api/backups/{name}/restore");
    // Its package was never here, and it says so first.
    let accept = b"{ \"accept\": true }";
    let done = server.as_app("POST", &path, &[], accept);
    assert_eq!(done.status, 200, "{}", told(&done));
    is_the_same(&server, "from a backup");
}

/// As near to a power cut as a test comes: Windows still writes what the server gave it, but nothing of the server's own is finished.
#[test]
fn killed_while_it_saves_it_has_the_last_one_or_the_one_that_was_coming() {
    let root = folder("killed");
    let screen = |title: u64| {
        let mut screen = fixture("packages/f3nn3x.everything/screens/all/screen.json");
        screen["title"] = title.to_string().into();
        screen
    };
    let (sent, saved) = (AtomicU64::new(0), AtomicU64::new(0));
    // One that goes takes its folder with it, so all stay until the end.
    let mut all = Vec::new();
    // The last time it is only looked at.
    for round in 0..=12 {
        let mut server = Server::on(root.clone());
        if round > 0 {
            let title = read(&server, SCREEN)["title"].clone();
            let title: u64 = title.as_str().expect("a title").parse().expect("a number");
            let could = saved.load(Ordering::SeqCst)..=sent.load(Ordering::SeqCst);
            assert!(could.contains(&title), "round {round}: {title}, {could:?}");
            assert_eq!(read(&server, SCREEN), screen(title), "round {round}");
            assert!(!root.join("state/set-aside").exists(), "nothing was broken");
        }
        if round == 12 {
            return;
        }
        let (port, token) = (server.port, server.token.clone());
        let from = saved.load(Ordering::SeqCst);
        let has_saved = || saved.load(Ordering::SeqCst) > from;
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let ask = |method: &str, more: (&str, &str), body: &[u8]| {
                    let headers = [("Authorization", token.as_str()), more];
                    client::ask(port, method, SCREEN, &headers, body, PATIENCE)
                };
                let Ok(before) = ask("GET", ("Accept", "*/*"), b"") else {
                    return;
                };
                let mut tag = before.header("etag").map(str::to_string);
                loop {
                    let title = sent.fetch_add(1, Ordering::SeqCst) + 1;
                    let which = match &tag {
                        Some(tag) => ("If-Match", tag.as_str()),
                        None => ("If-None-Match", "*"),
                    };
                    let Ok(done) = ask("PUT", which, screen(title).to_string().as_bytes()) else {
                        return;
                    };
                    assert!(done.status < 300, "{}", String::from_utf8_lossy(&done.body));
                    saved.store(title, Ordering::SeqCst);
                    tag = done.header("etag").map(str::to_string);
                }
            });
            // Each time somewhere else in a save, after the first one of this round.
            let began = Instant::now();
            while !has_saved() && began.elapsed() < PATIENCE {
                std::thread::sleep(Duration::from_millis(5));
            }
            std::thread::sleep(Duration::from_millis(60 + round * 7));
            server.child.kill().expect("killed");
        });
        server.child.wait().expect("ended");
        assert!(has_saved(), "round {round}: nothing was saved");
        all.push(server);
    }
}
