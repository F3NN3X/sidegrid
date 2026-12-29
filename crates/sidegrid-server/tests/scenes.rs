//! Scenes: all steps of one are done by the server, in their order, and each is held to what it is held to without a scene.
mod support;

use serde_json::{Value, json};
use std::time::{Duration, Instant};
use support::{PATIENCE, Server, code, told};

fn put(server: &Server, path: &str, doc: &Value) {
    let read = server.as_app("GET", path, &[], b"");
    let version = read.header("etag").map(str::to_string);
    let from = match (&version, read.status) {
        (Some(version), 200) => ("If-Match", version.as_str()),
        _ => ("If-None-Match", "*"),
    };
    let done = server.as_app("PUT", path, &[from], doc.to_string().as_bytes());
    assert!(done.status < 300, "{}", String::from_utf8_lossy(&done.body));
}

/// A screen with a key for each of these, and a card with all of them.
fn screen(title: &str, scenes: &[&str]) -> Value {
    let key = |(at, id): (usize, &&str)| {
        json!({
            "id": format!("k{at}"), "widget": "sidegrid/value", "at": [at, 0, 1, 1], "settings": { "value": "clock.day" },
            "tap": { "do": "scenes.run", "with": { "scene": id } }
        })
    };
    let cards: Vec<Value> = scenes.iter().enumerate().map(key).collect();
    json!({
        "format": 1, "title": title, "size": { "width": 800, "height": 480 }, "grid": { "columns": 8, "rows": 2 },
        "theme": "sidegrid/classic",
        "pages": [{ "id": "one", "title": "One", "cards": cards }, { "id": "two", "title": "Two", "cards": [] }]
    })
}

/// A display that shows `mine/desk`: what it is answered on a command.
fn desk(server: &Server) -> impl Fn(&Value) -> (u16, String) + '_ {
    let (typed, secret) = server.wait();
    let more = json!({ "title": "Desk", "screen": "mine/desk" });
    assert_eq!(server.let_in("displays", &typed, &more).status, 201);
    let paired = told(&server.fetch(&secret));
    let key = format!("Bearer {}", paired["key"].as_str().expect("a key"));
    move |body| {
        let headers = [("Authorization", key.as_str())];
        let done = server.ask("POST", "/api/do", &headers, body.to_string().as_bytes());
        let why = if done.status < 400 {
            String::new()
        } else {
            code(&done)
        };
        (done.status, why)
    }
}

/// How each scene stands: its state and what is said of it.
fn stands(server: &Server, id: &str) -> (String, String) {
    let now = told(&server.as_app("GET", "/api/values/now?names=scenes.list", &[], b""));
    let rows = now["set"]["scenes.list"].as_array().expect("a list");
    let own = rows.iter().find(|row| row["id"] == id).expect("the scene");
    let text = |key: &str| own[key].as_str().unwrap_or_default().to_string();
    (text("state"), text("text"))
}

fn shown(server: &Server) -> (Value, Value) {
    let all = told(&server.as_app("GET", "/api/displays", &[], b""));
    let own = &all["displays"][0];
    (own["screen"].clone(), own["page"].clone())
}

fn run(scene: &str) -> Value {
    json!({ "do": "scenes.run", "with": { "scene": scene } })
}

/// As the page sends it, with the card of it.
fn from(card: usize, scene: &str) -> Value {
    let mut sent = run(scene);
    sent["card"] = format!("k{card}").into();
    sent
}

#[test]
fn a_scene_does_its_steps_in_order_and_stops_or_goes_on_where_one_fails() {
    let server = Server::start("scenes");
    // One that isn't on the list of programs, so it fails.
    let fails = json!({ "do": "programs.start", "with": { "program": "stranger" } });
    let scenes = json!({ "format": 1, "scenes": [
        // The page is one of the other screen, and the command comes after it.
        { "id": "evening", "title": "Evening", "steps": [
            { "do": { "screen": "mine/other" } }, { "do": { "page": "two" }, "wait": 0.1 },
            { "do": { "do": "screen.brightness", "with": { "value": 40 } } }
        ] },
        { "id": "stops", "title": "Stops", "steps": [{ "do": fails }, { "do": { "page": "two" } }] },
        { "id": "goes-on", "title": "Goes on", "steps": [{ "do": fails, "else": "go-on" }, { "do": { "page": "two" } }] },
        { "id": "live", "title": "Live", "steps": [{ "do": { "page": "two" } }, { "do": { "do": "obs.stream", "with": { "on": true } } }] },
        { "id": "hidden", "title": "On no screen", "steps": [{ "do": { "page": "two" } }] }
    ] });
    put(&server, "/api/files/scenes", &scenes);
    let on_it = ["evening", "stops", "goes-on", "live", "gone"];
    put(&server, "/api/files/screens/other", &screen("Other", &[]));
    let mut own = screen("Desk", &on_it);
    let dim = json!({ "do": "screen.brightness", "with": { "value": 41 } });
    own["pages"][0]["cards"][0]["tap"] = json!([run("evening"), dim]);
    put(&server, "/api/files/screens/desk", &own);
    let press = desk(&server);

    let failed = (502, "failed".to_string());
    let not_on_it = (403, "not-on-it".to_string());
    assert_eq!(
        press(&from(0, "hidden")),
        not_on_it,
        "its screen doesn't name it"
    );
    assert_eq!(press(&from(1, "evening")), not_on_it, "of another card");
    assert_eq!(press(&from(4, "gone")), (404, "missing".into()));
    assert_eq!(
        press(&fails),
        not_on_it,
        "a scene is no way to what is in it"
    );
    let live = (428, "hold".to_string());
    assert_eq!(
        press(&from(3, "live")),
        live,
        "all of it, before the first step"
    );
    assert_eq!(shown(&server).1, "one");

    assert_eq!(press(&from(1, "stops")), failed);
    assert_eq!(
        shown(&server).1,
        "one",
        "nothing after the step that failed"
    );
    let (state, text) = stands(&server, "stops");
    assert_eq!(state, "failed");
    assert!(text.starts_with("Step 1 of 2: "), "{text}");

    assert_eq!(press(&from(2, "goes-on")).0, 202);
    assert_eq!(shown(&server).1, "two");
    let (state, text) = stands(&server, "goes-on");
    assert_eq!(state, "done");
    assert!(
        text.contains("Step 1 of 2: "),
        "it says what failed: {text}"
    );

    assert_eq!(press(&from(0, "evening")).0, 202);
    assert_eq!(shown(&server), ("mine/other".into(), "two".into()));
    // What follows the scene on that key, though another screen is there.
    assert_eq!(press(&dim).0, 202);
    assert_eq!(press(&dim), not_on_it);
}

#[test]
fn a_scene_that_runs_is_not_run_twice_at_once() {
    let server = Server::start("scenes-twice");
    let turn = json!({ "do": { "do": "screen.next" }, "wait": 1 });
    let scenes =
        json!({ "format": 1, "scenes": [{ "id": "slow", "title": "Slow", "steps": [turn] }] });
    put(&server, "/api/files/scenes", &scenes);
    put(
        &server,
        "/api/files/screens/desk",
        &screen("Desk", &["slow"]),
    );
    let press = desk(&server);
    let began = Instant::now();
    std::thread::scope(|scope| {
        let first = scope.spawn(|| server_press(&server));
        while stands(&server, "slow").0 != "running" {
            assert!(began.elapsed() < PATIENCE, "it runs");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(press(&from(0, "slow")).0, 202, "the same press");
        assert_eq!(first.join().expect("pressed"), 202);
    });
    // Twice would be the first page again.
    assert_eq!(shown(&server).1, "two");
}

/// The studio tries it on the display.
fn server_press(server: &Server) -> u16 {
    let body = run("slow").to_string();
    server
        .as_app("POST", "/api/do?display=desk", &[], body.as_bytes())
        .status
}
