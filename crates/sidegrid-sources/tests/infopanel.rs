//! InfoPanel 2 against a stand-in that says what the examples of its spec say (`spec/examples/api`, MIT: see
//! `fixtures/infopanel-2.LICENSE`), and a made-up PC beside them.
use serde_json::{Value, json};
use sidegrid_sources::{Connection, Recorder, SensorApi, State, infopanel, start};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

/// Good for everything, until the program ends.
const SESSION: &str = "session-4412";
/// The one of the example.
const KEY: &str = "ipi_q7R2mK9xT4vB8nL1cW6zY3pF5hJ0sD2gA7eU4iO9kXw";
const CREATED: &str = r#"{"id": "4f1c2a9be07d43a58c6e1d2f3a4b5c6d", "name": "Sidegrid", "kind": "integration", "scopes": ["read"], "created": "2026-10-27T09:30:00Z", "token": "ipi_q7R2mK9xT4vB8nL1cW6zY3pF5hJ0sD2gA7eU4iO9kXw"}"#;
const DENIED: &str = r#"{"key": "infopanel:/macos/power/package", "source": "infopanel.macos", "group": "Power", "name": "Package power", "unit": "W", "status": "denied", "type": "number"}"#;
const IMAGE: &str = r#"{"key": "infopanel:/now-playing/art", "source": "infopanel.now-playing", "group": "Now Playing", "name": "Cover Art", "unit": "", "status": "live", "type": "image", "provider": "now-playing"}"#;
const IMAGE_NOW: &str = r#"{"key": "infopanel:/now-playing/art", "now": 0, "min": 0, "max": 0, "avg": 0, "unit": "", "text": "3fa9c1d2e4b5a6f7", "status": "live"}"#;
const TEXT: &str = r#"{"key": "infopanel:/mock/system/now-playing", "source": "infopanel.mock", "group": "System", "name": "Now Playing", "unit": "", "status": "live", "type": "text"}"#;
const TEXT_OLD: &str = r#"{"key": "infopanel:/mock/system/now-playing", "now": 0, "min": 0, "max": 0, "avg": 0, "unit": "", "text": "Artist - Title", "status": "stale"}"#;
const NO_DRIVER: &str = r#"{"id": "libre", "state": "limited", "reason": {"code": "noDriver", "message": "The PawnIO driver isn't installed, so the CPU's temperatures, clocks and power and the board's fans and voltages aren't read"}, "sensors": 179, "driver": {"state": "missing", "version": null, "installer": "2.2.0", "lastInstall": null}}"#;

/// What the stand-in says now, and what it was asked.
#[derive(Default)]
struct Program {
    list: Vec<Value>,
    values: Vec<Value>,
    refuses: bool,
    asked: Vec<String>,
}

type Shared = Arc<Mutex<Program>>;

fn add(program: &mut Program, key: &str, name: [&str; 3], kind: &str, now: &Value) {
    let [group, name, unit] = name;
    program.list.push(json!({ "key": key, "source": "libre", "group": group, "name": name, "unit": unit, "status": "live", "type": kind }));
    program.values.push(json!({ "key": key, "now": now, "min": 0, "max": 0, "avg": 0, "unit": unit, "status": "live" }));
}

/// A PC as InfoPanel 2 tells it, with the examples.
fn pc() -> Shared {
    let mut pc = Program::default();
    let cpu = "Acme Core 8";
    let card = "Acme Graphics X1";
    for (key, name, now) in [
        ("libre:/amdcpu/0/load/0", [cpu, "CPU Total", "%"], 37.0),
        (
            "libre:/amdcpu/0/temperature/2",
            [cpu, "Core (Tctl/Tdie)", "°C"],
            61.5,
        ),
        ("libre:/amdcpu/0/power/0", [cpu, "Package", "W"], 88.0),
        (
            "libre:/gpu-nvidia/0/temperature/0",
            [card, "GPU Core", "°C"],
            55.0,
        ),
        ("libre:/gpu-nvidia/0/load/0", [card, "GPU Core", "%"], 0.0),
        (
            "libre:/gpu-nvidia/0/smalldata/2",
            [card, "GPU Memory Total", "MB"],
            8192.0,
        ),
        (
            "libre:/nic/a/throughput/8",
            ["Ethernet", "Download Speed", "B/s"],
            125000.0,
        ),
        (
            "hwinfo:-1:9:0:1",
            ["Network", "Current DL rate", "KB/s"],
            2.0,
        ),
        ("hwinfo:-1:9:0:2", ["Memory", "Used", " MB"], 1.0),
    ] {
        // A kind that isn't known is a number.
        let kind = if key.contains("power") {
            "gauge"
        } else {
            "number"
        };
        add(&mut pc, key, name, kind, &json!(now));
    }
    let example = |text: &str| serde_json::from_str::<Value>(text).expect("an example");
    pc.list.extend([DENIED, IMAGE, TEXT].map(example));
    pc.values.extend([IMAGE_NOW, TEXT_OLD].map(example));
    Arc::new(Mutex::new(pc))
}

fn answer(program: &Shared, request: &str) -> (u16, String) {
    let mut program = program.lock().expect("held");
    let line = request.lines().next().unwrap_or_default().to_string();
    let head = |name: &str| {
        let mut lines = request.lines().filter_map(|line| line.split_once(": "));
        lines.find_map(|(key, value)| key.eq_ignore_ascii_case(name).then(|| value.to_string()))
    };
    let key = head("authorization").unwrap_or_default();
    program.asked.push(line.clone());
    // Only an address of this PC is ever asked for.
    if !head("host").is_some_and(|host| host.starts_with("127.0.0.1:")) {
        return (400, String::new());
    }
    if line.starts_with("GET /healthz ") {
        assert_eq!(key, "", "who isn't known yet gets no key");
        return (200, "ok".into());
    }
    let is_session = key == format!("Bearer {SESSION}");
    if program.refuses || !(is_session || key == format!("Bearer {KEY}")) {
        return (401, r#"{"title":"Unauthorized","status":401}"#.into());
    }
    let path = line.split(' ').nth(1).unwrap_or_default();
    match path {
        "/api/tokens" if is_session && request.contains(r#""scopes":["read"]"#) => {
            (201, CREATED.into())
        }
        "/api/session" => (
            200,
            json!({ "engineVersion": "2.0.0-beta.2", "protocol": 2, "mock": false }).to_string(),
        ),
        "/api/sensors" => (200, json!(program.list).to_string()),
        "/api/sensors/values" => (200, json!(program.values).to_string()),
        "/api/sensors/sources" => (200, format!("[{NO_DRIVER}]")),
        _ => (404, String::new()),
    }
}

async fn serve(program: Shared) -> (u16, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let port = listener.local_addr().expect("an address").port();
    let task = tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut asked = Vec::new();
            let mut part = [0u8; 4096];
            // The body comes with the head or right behind it.
            loop {
                let n = socket.read(&mut part).await.unwrap_or(0);
                asked.extend_from_slice(&part[..n]);
                let text = String::from_utf8_lossy(&asked);
                let whole =
                    text.contains("\r\n\r\n") && (!text.starts_with("POST") || text.ends_with('}'));
                if n == 0 || whole {
                    break;
                }
            }
            let (status, body) = answer(&program, &String::from_utf8_lossy(&asked));
            let said = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = socket.write_all(said.as_bytes()).await;
        }
    });
    (port, task)
}

async fn until(what: &str, done: impl Fn() -> bool) {
    for _ in 0..500 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("{what} did not happen in ten seconds");
}

#[tokio::test]
async fn infopanel_2_fills_what_rust_panel_does_and_is_found_again_at_another_port() {
    let program = pc();
    let (port, server) = serve(program.clone()).await;
    let ports = Arc::new(Mutex::new(vec![port]));
    let host = Arc::new(Recorder::new());
    host.set_connections(
        "infopanel",
        vec![Connection::new("ip", "InfoPanel 2").with_secret("key", KEY)],
    );
    let api = SensorApi::every(Duration::from_millis(40)).with_infopanel(ports.clone());
    let running = start(Arc::new(api), host.clone());
    let last = || host.states().last().map(|(_, s)| s.clone());
    let is_ok = || matches!(last(), Some(State::Ok { .. }));
    let is_stopped =
        |code: &str| matches!(last(), Some(State::Stopped { code: is, .. }) if is == code);
    until("ok", is_ok).await;

    let v = host.values();
    assert_eq!(v["cpu.name"], json!("Acme Core 8"));
    assert_eq!(
        (&v["cpu.load"], &v["cpu.temp"], &v["cpu.power"]),
        (&json!(37), &json!(61.5), &json!(88))
    );
    // 0 is a reading, and this program says bytes a second as they are and thousands as what they are.
    assert_eq!(
        (&v["gpu.name"], &v["gpu.load"]),
        (&json!("Acme Graphics X1"), &json!(0))
    );
    assert_eq!(v["gpu.vram.total"], json!(8192_u64 * 1024 * 1024));
    assert_eq!(v["net.down"], json!(125000));
    assert_eq!(v["sensors.hwinfo.current-dl-rate"], json!(2048));
    assert_eq!(v["sensors.hwinfo.used"], json!(1024 * 1024));
    // A name that a screen made with Rust Panel has.
    assert_eq!(v["sensors.libre.acme-graphics-x1-gpu-core"], json!(55));
    // Denied: it is there and empty. A picture's reference isn't for anybody, and a text that was old at once isn't shown.
    let named = |part: &str| {
        host.described()
            .into_keys()
            .filter(|name| name.contains(part))
            .collect::<Vec<_>>()
    };
    assert_eq!(v[&named("power-package")[0]], Value::Null);
    assert!(named("art").is_empty() && named("now-playing").is_empty());
    let note = match last() {
        Some(State::Ok { note }) => note.unwrap_or_default(),
        _ => String::new(),
    };
    assert!(
        note.contains("PawnIO") && note.contains("left out"),
        "{note}"
    );

    // The list was asked for once, whatever number of answers came. A new sensor has it asked for again.
    let lists = || {
        let program = program.lock().expect("held");
        let of = |path: &str| {
            program
                .asked
                .iter()
                .filter(|line| line.contains(path))
                .count()
        };
        (of("/api/sensors "), of("/api/sensors/values "))
    };
    until("five answers", || lists().1 >= 5).await;
    assert_eq!(lists().0, 1);
    add(
        &mut program.lock().expect("held"),
        "hwinfo:-1:9:0:3",
        ["Fans", "Pump", "RPM"],
        "number",
        &json!(900),
    );
    until("the new one", || {
        host.values().contains_key("sensors.hwinfo.pump")
    })
    .await;
    assert_eq!(lists().0, 2);

    // Another start, another port.
    server.abort();
    ports.lock().expect("held").clear();
    until("a stop", || is_stopped("not-running")).await;
    let (other, server) = serve(program.clone()).await;
    *ports.lock().expect("held") = vec![other];
    until("ok again", is_ok).await;
    program.lock().expect("held").refuses = true;
    until("refused", || is_stopped("refused")).await;

    // Taken off: it isn't asked any more.
    host.set_connections("infopanel", Vec::new());
    until("nothing", || is_stopped("not-found")).await;
    let before = program.lock().expect("held").asked.len();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(program.lock().expect("held").asked.len(), before);
    running.stop().await;
    server.abort();
    // The key is in nothing that was said.
    let all = format!(
        "{:?} {:?} {:?} {:?}",
        host.log(),
        host.states(),
        host.values(),
        host.described()
    );
    assert!(!all.contains(KEY) && !all.contains(&port.to_string()));
}

#[tokio::test]
async fn a_link_becomes_a_key_that_only_reads() {
    let program = pc();
    let (port, server) = serve(program.clone()).await;
    let link = |token: &str| {
        let link = format!("https://editor.example/#engine=http://127.0.0.1:{port}&token={token}");
        Connection::new("try", "InfoPanel 2").with_secret("key", &link)
    };
    // Trying makes none.
    assert_eq!(
        sidegrid_sources::attempt("infopanel", &link(SESSION)).await,
        Ok(())
    );
    let made = || {
        program
            .lock()
            .expect("held")
            .asked
            .iter()
            .any(|line| line.starts_with("POST"))
    };
    assert!(!made());
    let key = infopanel::key_of(&link(SESSION).secrets["key"])
        .await
        .expect("a key");
    assert_eq!(key.expose(), KEY);
    assert!(made());
    let why = infopanel::key_of(&link("old-session-7").secrets["key"])
        .await
        .expect_err("an old one");
    assert!(
        why.contains("any more") && !why.contains("old-session"),
        "{why}"
    );
    server.abort();
}
