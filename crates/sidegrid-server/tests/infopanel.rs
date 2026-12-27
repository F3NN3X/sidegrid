//! InfoPanel 2 from the link that is pasted to its readings on a page: that link can do everything there, and is nowhere afterwards.
#[path = "support/studio.rs"]
mod studio;
mod support;

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use studio::{STAND_IN, Studio, which, with};

const SESSION: &str = "infopanel-session-6620";
const KEY: &str = "ipi_infopanel-key-9917";

/// Not a test: the server itself, in a process of its own. The test starts it.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    let _ = sidegrid_server::serve::run(None);
}

/// What a stand-in was asked, and what it does.
#[derive(Default)]
struct Program {
    /// The first line of each request.
    asked: Vec<String>,
    /// The ids of the tokens that were made and not taken back.
    tokens: Vec<String>,
    /// The answer to the next token that is made gets lost.
    loses: bool,
    /// The next token that is made waits for this.
    waits: Option<Receiver<()>>,
    has_seen_a_key: bool,
    has_readings: bool,
}

type Shared = Arc<Mutex<Program>>;

fn held(program: &Shared) -> MutexGuard<'_, Program> {
    program.lock().expect("held")
}

fn count(program: &Shared, what: &str) -> usize {
    let is_it = |line: &&String| line.starts_with(what);
    held(program).asked.iter().filter(is_it).count()
}

/// Answers each request, one after the other, with what this says. None: with nothing.
fn serve(
    answer: impl Fn(&Shared, &str) -> Option<(u16, String)> + Send + 'static,
) -> (SocketAddr, Shared) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = listener.local_addr().expect("its address");
    let program = Shared::default();
    let own = Arc::clone(&program);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.expect("a connection");
            let mut asked = String::new();
            while !(asked.contains("\r\n\r\n")
                && (!asked.starts_with("POST") || asked.ends_with('}')))
            {
                let mut part = [0u8; 4096];
                match stream.read(&mut part) {
                    Ok(n) if n > 0 => asked.push_str(&String::from_utf8_lossy(&part[..n])),
                    _ => break,
                }
            }
            let line = asked.lines().next().unwrap_or_default().to_string();
            held(&own).asked.push(line);
            let Some((status, body)) = answer(&own, &asked) else {
                continue;
            };
            let length = body.len();
            let answer = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            );
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    (at, program)
}

/// In the place of InfoPanel 2: one sensor, for who has the key.
fn infopanel(program: &Shared, asked: &str) -> Option<(u16, String)> {
    let key = "libre:/amdcpu/0/load/0";
    let is_session = asked.contains(&format!("Bearer {SESSION}\r\n"));
    let is_in = is_session || asked.contains(&format!("Bearer {KEY}"));
    let mut words = asked.split(' ');
    let (method, path) = (words.next()?, words.next()?);
    Some(match (method, path) {
        (_, "/healthz") => (200, "ok".to_string()),
        _ if !is_in => (401, String::new()),
        ("POST", "/api/tokens") if is_session => {
            let waits = held(program).waits.take();
            if let Some(waits) = waits {
                waits.recv().expect("a word to go on");
            }
            let mut program = held(program);
            let id = format!("a{}", program.asked.len());
            program.tokens.push(id.clone());
            if std::mem::take(&mut program.loses) {
                return None;
            }
            (201, json!({ "id": id, "token": format!("{KEY}{id}") }).to_string())
        }
        ("GET", "/api/tokens") if is_session => {
            let one = |id: &String| json!({ "id": id, "name": "Sidegrid" });
            let all: Vec<_> = held(program).tokens.iter().map(one).collect();
            (200, json!(all).to_string())
        }
        ("DELETE", _) if is_session => {
            let id = path.trim_start_matches("/api/tokens/");
            held(program).tokens.retain(|own| own != id);
            (204, String::new())
        }
        (_, "/api/session") => (200, json!({ "engineVersion": "2.0.0-beta.2", "protocol": 2 }).to_string()),
        (_, "/api/sensors") => (200, json!([{ "key": key, "source": "libre", "group": "Acme Core 8", "name": "CPU Total", "unit": "%", "status": "live", "type": "number" }]).to_string()),
        (_, "/api/sensors/values") => (200, json!([{ "key": key, "now": 37, "unit": "%", "status": "live" }]).to_string()),
        _ => (404, String::new()),
    })
}

/// In the place of Rust Panel, which has nothing to say until it has readings.
fn rust_panel(program: &Shared, asked: &str) -> Option<(u16, String)> {
    let mut program = held(program);
    program.has_seen_a_key |= asked.to_lowercase().contains("authorization");
    let sensors = match program.has_readings {
        true => {
            json!({ "libre.acme_core_8_cpu_total": { "name": "Acme Core 8 CPU Total", "value": 12, "unit": "%" } })
        }
        false => json!({}),
    };
    Some((
        200,
        json!({ "app": "rust-panel", "sensors": sensors }).to_string(),
    ))
}

#[test]
fn a_link_brings_the_sensors_and_neither_it_nor_the_key_is_seen_again() {
    let (at, infopanel) = serve(infopanel);
    let (rust_panel_at, rust_panel) = serve(rust_panel);
    let (port, usual) = (at.port().to_string(), rust_panel_at.port().to_string());
    let more = [
        ("SIDEGRID_INFOPANEL_PORTS", port.as_str()),
        ("SIDEGRID_SENSOR_PORTS", usual.as_str()),
    ];
    let studio = Studio::with("infopanel", at, "sensor-api", &more);
    let link = |engine: &str, token: &str| {
        let link = format!("https://editor.example/#engine={engine}&token={token}");
        json!({ "for": "infopanel", "secrets": { "key": link } })
    };
    let here = format!("http://127.0.0.1:{port}");
    let add = |connection: &Value| studio.ask("POST", "/api/connections", connection);
    let code = |said: &Value| {
        said["error"]["code"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };

    // Trying makes no key, and neither does what can't be saved. The link goes to no other program on this PC.
    assert_eq!(
        studio.attempt(&link(&here, SESSION)),
        (true, "It works.".into())
    );
    let mut long = link(&here, SESSION);
    long["title"] = "A".repeat(61).into();
    let other = link(&format!("http://127.0.0.1:{usual}"), SESSION);
    let elsewhere = link("http://pc.example:7628", SESSION);
    for wrong in [&long, &other, &elsewhere, &link(&here, "old-session-7")] {
        let (status, said) = add(wrong);
        assert_eq!((status, code(&said).as_str()), (422, "typed"), "{said}");
        assert!(!said.to_string().contains("old-session"), "{said}");
    }
    assert!(!held(&rust_panel).has_seen_a_key);
    assert_eq!(count(&infopanel, "POST"), 0);

    // The answer with the key is lost.
    held(&infopanel).loses = true;
    assert_eq!(add(&link(&here, SESSION)).0, 422);
    assert_eq!(
        (count(&infopanel, "POST"), count(&infopanel, "DELETE")),
        (1, 1)
    );
    assert_eq!(held(&infopanel).tokens, [""; 0]);
    // Somebody else saves one while the key is made.
    let (go_on, waits) = channel();
    held(&infopanel).waits = Some(waits);
    std::thread::scope(|scope| {
        let first = scope.spawn(|| add(&link(&here, SESSION)));
        studio.wait("the key is made", || {
            (count(&infopanel, "POST") == 2).then_some(())
        });
        let id = studio.add(&json!({ "for": "infopanel", "secrets": { "key": KEY } }));
        go_on.send(()).expect("it waits");
        let (status, said) = first.join().expect("an answer");
        assert_eq!((status, code(&said).as_str()), (409, "one"));
        assert_eq!(held(&infopanel).tokens, [""; 0]);
        let path = format!("/api/connections/{id}");
        assert_eq!(studio.ask("DELETE", &path, &Value::Null).0, 200);
    });

    // Rust Panel answers all the time, and has no readings.
    let id = studio.add(&link(&here, SESSION));
    assert_eq!(held(&infopanel).tokens.len(), 1);
    studio.until(&id, "ok");
    studio.value("cpu.load", &|v| *v == 37);
    let programs = studio.get("/api/sensor-programs");
    let own = &programs["programs"][0];
    assert_eq!(
        (&own["title"], &own["main"]),
        (&json!("InfoPanel 2.0.0-beta.2"), &json!(true))
    );
    assert_eq!(add(&link(&here, SESSION)).0, 409);
    assert_eq!(held(&infopanel).tokens.len(), 1);
    let place = json!({ "address": "http://infopanel-2.localhost" });
    let (_, said) = studio.ask("POST", "/api/sensor-try", &place);
    assert_eq!(
        said["say"],
        "InfoPanel 2.0.0-beta.2 answers, with 1 reading."
    );

    // The whole folder, the log and a backup in it, and all that was ever answered.
    assert_eq!(studio.ask("POST", "/api/backups", &Value::Null).0, 201);
    studio.get("/api/files/connections");
    let keys = [SESSION, KEY];
    let mut found = Vec::new();
    let looked = with(&studio.server.root, &keys, &mut found);
    assert!(looked > 3 && found.is_empty(), "{looked}: {found:?}");
    let heard = studio.heard.lock().expect("kept").clone();
    assert_eq!(which(&heard, &keys).collect::<Vec<_>>(), [""; 0]);

    // It is looked for, and leaves the place to InfoPanel 2 until it has readings. Then it comes first.
    let looks = || count(&rust_panel, "GET /api/sensors ");
    let reads = || count(&infopanel, "GET /api/sensors/values ");
    let before = looks();
    studio.wait("a look", || (looks() > before).then_some(()));
    let before = reads();
    studio.wait("three more", || (reads() > before + 2).then_some(()));
    studio.value("cpu.load", &|v| *v == 37);
    held(&rust_panel).has_readings = true;
    studio.value("cpu.load", &|v| *v == 12);
    let settings = json!({ "format": 1, "network": { "data": { "address": "http://infopanel-2.localhost" } } });
    let new = [("If-None-Match", "*")];
    let body = settings.to_string();
    let saved = studio
        .server
        .as_app("PUT", "/api/files/settings", &new, body.as_bytes());
    assert!(saved.status < 300, "{}", saved.status);
    studio.value("cpu.load", &|v| *v == 37);

    // Rust Panel on this PC is chosen, and then has nothing to say: InfoPanel 2 answers, and isn't read in its place.
    let now = studio.server.as_app("GET", "/api/files/settings", &[], b"");
    let mark = now.header("etag").expect("a version").to_string();
    let own = json!({ "address": "http://127.0.0.1:39210" });
    let settings = json!({ "format": 1, "network": { "data": own } }).to_string();
    let chosen = studio.server.as_app(
        "PUT",
        "/api/files/settings",
        &[("If-Match", &mark)],
        settings.as_bytes(),
    );
    assert!(chosen.status < 300, "{}", chosen.status);
    studio.value("cpu.load", &|v| *v == 12);
    held(&rust_panel).has_readings = false;
    studio.value("cpu.load", &Value::is_null);
    let (looked, read) = (looks(), reads());
    studio.wait("more looks", || (looks() > looked + 12).then_some(()));
    assert_eq!(reads(), read);
    studio.value("cpu.load", &Value::is_null);

    // The key can't revoke itself, and that is said, also when another one comes in its place.
    let path = format!("/api/connections/{id}");
    let same = json!({ "for": "infopanel", "secrets": { "key": KEY } });
    assert_eq!(studio.ask("PUT", &path, &same).0, 200);
    assert_eq!(studio.ask("PUT", &path, &same).0, 204);
    let (status, said) = studio.ask("PUT", &path, &link(&here, SESSION));
    assert!(status == 200 && said.to_string().contains("stays in InfoPanel"));
    let (status, said) = studio.ask("DELETE", &path, &Value::Null);
    assert!(
        status == 200
            && said["say"]
                .as_str()
                .is_some_and(|say| say.contains("InfoPanel"))
    );
    studio.value("cpu.load", &Value::is_null);
}
