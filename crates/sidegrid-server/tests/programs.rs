//! A program from a key: only one that is on the list on this PC, as the list has it, and only while that is switched on.
use crate::support;

use serde_json::{Value, json};
use sidegrid_formats::types;
use std::path::{Path, PathBuf};
use std::time::Instant;
use support::{PATIENCE, Server, code, told};

/// What is hard to give a program without a shell in between, or to one with it.
const HARD: [&str; 8] = [
    "with spaces ",
    "a&b|c>d",
    "%PATH%",
    "say \"hi\"",
    "ends in \\",
    "\\\" and \\\\\"",
    "",
    "^é'`;$(x)",
];

/// The small program of these tests, which is built with them.
fn program() -> String {
    let server = Path::new(env!("CARGO_BIN_EXE_sidegrid-server"));
    let file = server.with_file_name("examples").join("started.exe");
    assert!(
        file.is_file(),
        "build it first: cargo build -p sidegrid-build --example started"
    );
    file.to_str().expect("a path").to_string()
}

fn settings(server: &Server, safety: &Value) {
    let doc = json!({ "format": 1, "safety": safety });
    let read = server.as_app("GET", "/api/files/settings", &[], b"");
    let version = read.header("etag").map(str::to_string);
    let from = match &version {
        Some(version) => ("If-Match", version.as_str()),
        None => ("If-None-Match", "*"),
    };
    let done = server.as_app(
        "PUT",
        "/api/files/settings",
        &[from],
        doc.to_string().as_bytes(),
    );
    assert!(done.status < 300, "{}", String::from_utf8_lossy(&done.body));
}

fn key(id: &str, at: i32, program: &str) -> Value {
    let tap = json!({ "do": "programs.start", "with": { "program": program } });
    json!({ "id": id, "widget": "sidegrid/value", "at": [at, 0, 1, 1], "settings": { "value": "clock.day" }, "tap": tap })
}

fn wait_for(file: &PathBuf) -> String {
    let began = Instant::now();
    loop {
        if let Ok(text) = std::fs::read_to_string(file) {
            return text;
        }
        assert!(began.elapsed() < PATIENCE, "it was started");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[test]
fn a_key_starts_what_the_list_has_and_nothing_else() {
    let server = Server::start("programs");
    let out = server.root.join("what it was given.txt");
    let entry = |id: &str, run: &str, file: &Path| {
        let mut with = vec![json!(file)];
        with.extend(HARD.map(Value::from));
        json!({ "id": id, "title": "Mine", "run": run, "with": with })
    };
    let run = program();
    let script = server.root.join("a script.cmd");
    std::fs::write(&script, "echo").expect("written");
    let list = json!([
        entry("good", &run, &out),
        entry("other", &run, &server.root.join("other.txt")),
        entry("script", script.to_str().expect("a path"), &out),
        entry("bare", "started.exe", &out),
    ]);
    let mut from_value = key("e", 3, "{clock.day}");
    from_value["at"] = json!([0, 1, 1, 1]);
    let screen = json!({
        "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic",
        "pages": [{ "id": "one", "title": "One", "cards": [
            key("a", 0, "good"), key("b", 1, "script"), key("c", 2, "bare"), key("d", 3, "stranger"), from_value
        ] }]
    });
    let new = [("If-None-Match", "*")];
    let done = server.as_app(
        "PUT",
        "/api/files/screens/desk",
        &new,
        screen.to_string().as_bytes(),
    );
    assert_eq!(done.status, 201, "{}", String::from_utf8_lossy(&done.body));
    let (typed, secret) = server.wait();
    let more = json!({ "title": "Desk", "screen": "mine/desk" });
    assert_eq!(server.let_in("displays", &typed, &more).status, 201);
    let paired = told(&server.fetch(&secret));
    let display = format!("Bearer {}", paired["key"].as_str().expect("a key"));
    let send = |body: &Value| {
        let headers = [("Authorization", display.as_str())];
        let done = server.ask("POST", "/api/do", &headers, body.to_string().as_bytes());
        let why = if done.status < 400 {
            String::new()
        } else {
            code(&done)
        };
        (done.status, why)
    };
    let press = |id: &str| send(&json!({ "do": "programs.start", "with": { "program": id } }));
    let failed = (502, "failed".to_string());

    // A full log: one start, the oldest, and refusals since.
    let old = |at: usize| json!({ "at": 1000 - at, "program": "old", "came": if at == 199 { "started" } else { "off" } });
    let log = Value::from((0..200).map(old).collect::<Vec<_>>());
    std::fs::write(
        server.root.join("state/program-starts.json"),
        log.to_string(),
    )
    .expect("written");

    // Off until somebody switches it on, also with a list.
    settings(&server, &json!({ "approved": list }));
    assert_eq!(press("good"), failed);
    settings(
        &server,
        &json!({ "approved": list, "commands": true, "try": true }),
    );
    assert_eq!(press("good"), failed, "only written down");
    settings(&server, &json!({ "approved": list, "commands": true }));
    for id in ["stranger", "script", "bare", "stranger"] {
        assert_eq!(press(id), failed, "{id}");
    }
    // One that is on the list, but not on this screen, also not through the key that takes it from a value.
    assert_eq!(press("other"), (403, "not-on-it".into()));
    let with = |more: Value| {
        let mut with = json!({ "program": "good" });
        with.as_object_mut()
            .expect("an object")
            .extend(more.as_object().cloned().expect("an object"));
        send(&json!({ "do": "programs.start", "with": with }))
    };
    for more in [json!({ "run": run }), json!({ "with": "/c exit" })] {
        assert_eq!(with(more), (403, "not-on-it".into()));
    }
    let body = json!({ "do": "programs.start", "with": { "program": "good" }, "run": run });
    assert_eq!(send(&body), (400, "request".into()));
    assert!(!out.exists(), "nothing was started");

    let pressed: Vec<_> = (0..10).map(|_| press("good").0).collect();
    assert_eq!(pressed, [202; 10]);
    assert_eq!(wait_for(&out), HARD.join("\n"));

    let all = told(&server.as_app("GET", "/api/starts", &[], b""));
    let _: types::WireStarts = serde_json::from_value(all.clone()).expect("as the schema has it");
    let came: Vec<_> = all["starts"].as_array().expect("a list").iter().collect();
    assert_eq!(
        (&came[0]["came"], &came[0]["display"]),
        (&json!("started"), &json!("Desk"))
    );
    assert_eq!((came.len(), &came[199]["came"]), (200, &json!("started")));
    let came: Vec<_> = came[..6]
        .iter()
        .rev()
        .map(|one| one["came"].as_str().expect("a word"))
        .collect();
    assert_eq!(
        came,
        ["off", "tried", "unknown", "failed", "failed", "started"]
    );
}

#[test]
fn only_the_app_on_this_pc_allows_a_program() {
    let server = Server::start("program-list");
    let display = format!("Bearer {}", server.pair("displays"));
    let doc = json!({ "format": 1, "safety": { "commands": true } });
    let body = doc.to_string();
    let put = |headers: &[(&str, &str)]| {
        let mut all = vec![("If-None-Match", "*")];
        all.extend(headers);
        server
            .ask("PUT", "/api/files/settings", &all, body.as_bytes())
            .status
    };
    assert_eq!(put(&[("Authorization", &display)]), 401);
    assert_eq!(put(&[]), 401);
    let elsewhere = [
        ("Authorization", server.token.as_str()),
        ("Origin", "http://pages.example"),
    ];
    assert_eq!(put(&elsewhere), 403);
    for path in ["/api/starts", "/api/programs"] {
        let told = server.ask("GET", path, &[("Authorization", &display)], b"");
        assert_eq!(told.status, 401, "{path}");
    }
}

#[test]
fn a_scene_starts_nothing_more_once_the_server_is_to_stop() {
    let mut server = Server::start("programs-stop");
    let out = server.root.join("started.txt");
    let list = json!([{ "id": "good", "title": "Mine", "run": program(), "with": [out] }]);
    settings(&server, &json!({ "approved": list, "commands": true }));
    let start = json!({ "do": "programs.start", "with": { "program": "good" } });
    let scenes = json!({ "format": 1, "scenes": [
        { "id": "late", "title": "Late", "steps": [{ "do": start, "wait": 1 }] }
    ] });
    let scenes = scenes.to_string();
    let new = [("If-None-Match", "*")];
    let done = server.as_app("PUT", "/api/files/scenes", &new, scenes.as_bytes());
    assert_eq!(done.status, 201);
    std::thread::scope(|scope| {
        // Whoever waits for how it went has the server wait a little too.
        scope.spawn(|| {
            let run = json!({ "do": "scenes.run", "with": { "scene": "late" } }).to_string();
            server.as_app("POST", "/api/do", &[], run.as_bytes())
        });
        let began = Instant::now();
        loop {
            let now = server.as_app("GET", "/api/values/now?names=scenes.list", &[], b"");
            if told(&now)["set"]["scenes.list"][0]["state"] == "running" {
                break;
            }
            assert!(began.elapsed() < PATIENCE, "it runs");
        }
        assert_eq!(server.as_app("POST", "/api/stop", &[], b"").status, 202);
    });
    server.child.wait().expect("it ended");
    assert!(!out.exists(), "nothing was started");
}
