//! How the monitors are arranged and go back, as the app and a display ask for it. The monitors are in a file: none of this PC is touched.
mod support;
use serde_json::{Value, json};
use sidegrid_server::client;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use support::{Server, code, command, told};

const PATIENCE: Duration = Duration::from_secs(30);

fn monitor(path: &str, x: i32) -> Value {
    json!({ "path": path, "title": format!("Example {path}"), "x": x, "width": 1920, "height": 1080, "rotation": 1, "refresh": [60, 1] })
}

struct Desk {
    server: Server,
    made: PathBuf,
}

impl Desk {
    /// Two monitors beside each other.
    fn open(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("sidegrid-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("made");
        let made = root.with_extension("monitors.json");
        let both = json!([monitor("a", 0), monitor("b", 1920)]);
        let room = json!({ "on": both, "saved": both, "there": ["a", "b"] });
        std::fs::write(&made, room.to_string()).expect("written");
        let server = Self::start(root, &made);
        Self { server, made }
    }

    fn start(root: PathBuf, made: &PathBuf) -> Server {
        let mut command = command(&root);
        command.env("SIDEGRID_MADE_MONITORS", made);
        Server::by(root, command)
    }

    /// Where each that is on begins.
    fn on(&self) -> Vec<(String, i64)> {
        // Another process can be just writing it.
        let began = Instant::now();
        let room: Value = loop {
            let read = std::fs::read(&self.made).ok();
            if let Some(room) = read.and_then(|text| serde_json::from_slice(&text).ok()) {
                break room;
            }
            assert!(began.elapsed() < PATIENCE, "it can be read");
        };
        let one = |one: &Value| {
            let path = one["path"].as_str().unwrap_or_default().to_string();
            (path, one["x"].as_i64().unwrap_or_default())
        };
        let all = room["on"].as_array().expect("a list");
        all.iter().map(one).collect()
    }

    fn until(&self, on: &[(&str, i64)]) {
        let began = Instant::now();
        while self.on() != all(on) {
            assert!(began.elapsed() < PATIENCE, "{:?}", self.on());
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Somebody arranges them in Windows' settings.
    fn arrange(&self, on: &Value) {
        let text = std::fs::read(&self.made).expect("a file");
        let mut room: Value = serde_json::from_slice(&text).expect("JSON");
        (room["on"], room["saved"]) = (on.clone(), on.clone());
        std::fs::write(&self.made, room.to_string()).expect("written");
    }

    /// The app, which has the next question on the monitors, and answers it so.
    fn app(&self, answer: Option<bool>) -> std::thread::JoinHandle<()> {
        let (port, token) = (self.server.port, self.server.token.clone());
        std::thread::spawn(move || {
            let ask = |method: &str, body: Value| {
                let headers = [("Authorization", token.as_str())];
                let path = "/api/monitors/question";
                client::ask(
                    port,
                    method,
                    path,
                    &headers,
                    body.to_string().as_bytes(),
                    PATIENCE,
                )
            };
            let began = Instant::now();
            loop {
                assert!(began.elapsed() < 2 * PATIENCE, "there is a question");
                let said = ask("GET", json!({})).expect("an answer");
                let said: Value = serde_json::from_slice(&said.body).expect("JSON");
                let Some(id) = said["question"]["id"].as_u64() else {
                    continue;
                };
                ask("PUT", json!({ "id": id })).expect("an answer");
                if let Some(keep) = answer {
                    ask("PUT", json!({ "id": id, "keep": keep })).expect("an answer");
                }
                return;
            }
        })
    }

    fn put(&self, path: &str, doc: &Value) {
        let headers = [("If-None-Match", "*")];
        let done = self
            .server
            .as_app("PUT", path, &headers, doc.to_string().as_bytes());
        assert!(done.status < 300, "{}", String::from_utf8_lossy(&done.body));
    }

    fn as_app(&self, method: &str, path: &str, body: &Value) -> (u16, Value) {
        let done = self
            .server
            .as_app(method, path, &[], body.to_string().as_bytes());
        (
            done.status,
            serde_json::from_slice(&done.body).unwrap_or_default(),
        )
    }
}

fn all(on: &[(&str, i64)]) -> Vec<(String, i64)> {
    on.iter()
        .map(|(path, x)| ((*path).to_string(), *x))
        .collect()
}

const BOTH: [(&str, i64); 2] = [("a", 0), ("b", 1920)];

#[test]
fn a_scene_puts_the_monitors_back_as_they_were_remembered() {
    let desk = Desk::open("arrange-scene");
    let (status, kept) = desk.as_app("POST", "/api/monitors/kept", &json!({ "title": "Work" }));
    assert_eq!(status, 201, "{kept}");
    let id = kept["id"].as_str().expect("an id").to_string();
    let again = desk.as_app("POST", "/api/monitors/kept", &json!({ "title": "work" }));
    assert_eq!(again.0, 409, "the name is taken");
    desk.arrange(&json!([monitor("b", 0)]));
    let (_, now) = desk.as_app("GET", "/api/monitors/kept", &json!({}));
    assert_eq!(
        (&now["kept"][0]["now"], &now["kept"][0]["missing"]),
        (&json!(false), &json!([]))
    );

    let step = json!({ "do": "monitors.arrange", "with": { "arrangement": id } });
    let scenes = json!({ "format": 1, "scenes": [{ "id": "work", "title": "Work", "steps": [{ "do": step }] }] });
    desk.put("/api/files/scenes", &scenes);
    let scene = |command: &str| {
        let body = json!({ "do": format!("scenes.{command}"), "with": { "scene": "work" } });
        let done = desk
            .server
            .as_app("POST", "/api/do", &[], body.to_string().as_bytes());
        let said = String::from_utf8_lossy(&done.body).to_string();
        (done.status, said)
    };
    let place = format!("/api/monitors/kept/{id}");
    // It is off, for a scene and in Studio, and nothing does it by itself.
    let (status, said) = scene("run");
    assert!(
        status == 502 && said.contains("Settings › Safety"),
        "{said}"
    );
    assert_eq!(desk.as_app("POST", &place, &json!({})).0, 403);
    let alone = desk
        .server
        .as_app("POST", "/api/do", &[], step.to_string().as_bytes());
    assert_eq!(code(&alone), "not-on-it");
    let settings = json!({ "format": 1, "safety": { "desktop": true } });
    desk.put("/api/files/settings", &settings);

    let app = desk.app(Some(false));
    let (status, said) = scene("run");
    assert!(status == 502 && said.contains("as they were"), "{said}");
    assert_eq!(desk.on(), all(&[("b", 0)]));
    app.join().expect("it answered");

    let app = desk.app(Some(true));
    assert_eq!(scene("run").0, 202);
    assert_eq!(desk.on(), all(&BOTH));
    app.join().expect("it answered");
    // Going back is a change too, and somebody has to see that it is right.
    let app = desk.app(Some(true));
    assert_eq!(scene("back").0, 202);
    assert_eq!(desk.on(), all(&[("b", 0)]));
    app.join().expect("it answered");

    let app = desk.app(Some(true));
    assert_eq!(desk.as_app("POST", &place, &json!({})).0, 204);
    assert_eq!(desk.on(), all(&BOTH));
    app.join().expect("it answered");
    assert_eq!(desk.as_app("DELETE", &place, &json!({})).0, 204);
    assert_eq!(desk.as_app("DELETE", &place, &json!({})).0, 404);
    assert!(scene("run").1.contains("was deleted"));
    let _ = std::fs::remove_file(&desk.made);
}

#[test]
fn they_go_back_when_the_server_is_ended_while_it_asks() {
    let mut desk = Desk::open("arrange-crash");
    let (_, kept) = desk.as_app("POST", "/api/monitors/kept", &json!({ "title": "Work" }));
    let settings = json!({ "format": 1, "safety": { "desktop": true } });
    desk.put("/api/files/settings", &settings);
    desk.arrange(&json!([monitor("b", 0)]));
    let app = desk.app(None);
    let (port, token) = (desk.server.port, desk.server.token.clone());
    let place = format!("/api/monitors/kept/{}", kept["id"].as_str().expect("an id"));
    let asks = std::thread::spawn(move || {
        let headers = [("Authorization", token.as_str())];
        client::ask(port, "POST", &place, &headers, b"{}", PATIENCE)
    });
    // Nobody answers, and the server is gone without a word.
    app.join().expect("it has the question");
    assert_eq!(desk.on(), all(&BOTH));
    // The session is locked just then, so the first tries come to nothing.
    let stuck = desk.made.with_extension("stuck");
    std::fs::write(&stuck, b"").expect("written");
    desk.server.child.kill().expect("it ends");
    let began = Instant::now();
    // One time are four tries at most: so many are more than one time.
    while std::fs::metadata(&stuck).expect("there").len() < 6 {
        assert!(began.elapsed() < PATIENCE, "it is tried again");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(desk.on(), all(&BOTH));
    std::fs::remove_file(&stuck).expect("removed");
    desk.until(&[("b", 0)]);
    let _ = asks.join();
    let mark = desk.server.root.join("state/monitors-before.json");
    let began = Instant::now();
    while mark.exists() {
        assert!(began.elapsed() < PATIENCE, "nothing is left to do");
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = std::fs::remove_file(&desk.made);
}

#[test]
fn a_copy_to_try_out_leaves_windows_alone() {
    let server = Server::start("arrange-try");
    let kept = told(&server.as_app("GET", "/api/monitors/kept", &[], b""));
    assert_eq!(kept["kept"], json!([]));
    assert!(
        kept["say"]
            .as_str()
            .is_some_and(|say| say.contains("trying out"))
    );
}
