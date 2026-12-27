//! Rust Panel on another PC, against a stand-in for its gate: what gets its key, and what doesn't.
use serde_json::json;
use sidegrid_sources::rust_panel::key_of;
use sidegrid_sources::{Connection, Recorder, Secret, SensorApi, State, start};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const KEY: &str = "rpk_made-up-7731";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n and more";

#[derive(Default)]
struct Program {
    /// It says who is near or far by the peer. All is on one PC here, so this says it.
    is_far: bool,
    /// It took the key back.
    refuses: bool,
    /// It leads elsewhere.
    leads_to: Option<String>,
    /// Each request, whole.
    asked: Vec<String>,
}

type Shared = Arc<Mutex<Program>>;

fn answer(program: &Shared, at: &str, asked: String) -> (String, Vec<u8>) {
    let mut program = program.lock().expect("held");
    let path = asked.split(' ').nth(1).unwrap_or_default().to_string();
    let has_key = asked.contains(&format!("Bearer {KEY}\r\n"));
    program.asked.push(asked);
    if let Some(to) = &program.leads_to {
        return (format!("302 X\r\nLocation: {to}{path}"), Vec::new());
    }
    if program.is_far && (program.refuses || !has_key) {
        let refused = json!({ "error": "pair", "pairing": 1 });
        return ("401 X".into(), refused.to_string().into());
    }
    if path.starts_with("/api/images/acme/cover") {
        return ("200 X".into(), PNG.into());
    }
    // As a path from far, and as an address on that PC from near.
    let base = if program.is_far { "" } else { at };
    let mut sensors = json!({
        "libre.acme_core_8_cpu_total": { "name": "Acme Core 8 CPU Total", "value": 37, "unit": "%" },
        "plugins.cover": { "name": "Cover", "text": format!("{base}/api/images/acme/cover"), "unit": "" },
    });
    // More than are fetched at once.
    for n in 0..24 {
        let text = format!("{base}/api/images/acme/cover{n}");
        sensors[format!("plugins.cover{n}")] = json!({ "name": "Cover", "text": text, "unit": "" });
    }
    (
        "200 X".into(),
        json!({ "sensors": sensors }).to_string().into(),
    )
}

async fn serve(is_far: bool) -> (String, Shared) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let at = format!("http://{}", listener.local_addr().expect("an address"));
    let program = Arc::new(Mutex::new(Program {
        is_far,
        ..Program::default()
    }));
    let (own, base) = (program.clone(), at.clone());
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut part = [0u8; 4096];
            let n = socket.read(&mut part).await.unwrap_or(0);
            let asked = String::from_utf8_lossy(&part[..n]).into_owned();
            let (head, body) = answer(&own, &base, asked);
            let length = body.len();
            let head =
                format!("HTTP/1.1 {head}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n");
            let _ = socket.write_all(&[head.as_bytes(), &body].concat()).await;
        }
    });
    (at, program)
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
async fn a_code_that_was_not_used_is_no_success() {
    for answer in ["502 X\r\nContent-Length: 0", "200 X\r\nContent-Length: 6"] {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let at = format!("http://{}", listener.local_addr().expect("an address"));
        let page = if answer.starts_with("200") {
            "<html>"
        } else {
            ""
        };
        let whole = format!("HTTP/1.1 {answer}\r\nConnection: close\r\n\r\n{page}");
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let _ = socket.read(&mut [0u8; 4096]).await;
                let _ = socket.write_all(whole.as_bytes()).await;
            }
        });
        let code = Secret::new("ABCXYZ");
        assert!(key_of(&at, Some(&code), None).await.is_err(), "{answer}");
        // Without one the address is saved, also of a PC that is off.
        assert!(matches!(key_of(&at, None, None).await, Ok(None)));
    }
}

#[tokio::test]
async fn the_key_goes_only_where_it_came_from() {
    let (far, program) = serve(true).await;
    let (near, other) = serve(false).await;
    let host = Arc::new(Recorder::new().with_setting("network.data.address", json!(far)));
    let mut panel = Connection::new("rp", "Rust Panel").with_secret("key", KEY);
    panel.address = Some(Secret::new(&far));
    host.set_connections("rust-panel", vec![panel]);
    let running = start(
        Arc::new(SensorApi::every(Duration::from_millis(40))),
        host.clone(),
    );
    let last = || host.states().last().map(|(_, state)| state.clone());
    let is_ok = || matches!(last(), Some(State::Ok { .. }));
    let is_pair = || matches!(last(), Some(State::Stopped { code, .. }) if code == "pair");
    let cover = || host.values().get("sensors.plugins.cover").cloned();
    let has_cover = || cover().is_some_and(|cover| cover.is_string());

    // The picture came with the key, and what is published leads to it here and not there.
    until("ok", is_ok).await;
    until("a picture", has_cover).await;
    until("all of them", || {
        let values = host.values();
        (0..24).all(|n| values[&format!("sensors.plugins.cover{n}")].is_string())
    })
    .await;
    assert_eq!(host.values()["cpu.load"], 37);
    let (_, bytes) = host
        .picture_of("sensors.plugins.cover")
        .expect("handed over");
    assert_eq!(bytes, PNG);
    assert!(!cover().expect("there").to_string().contains("/api/images"));

    // Where it leads is asked for nothing.
    program.lock().expect("held").leads_to = Some(near.clone());
    until("a stop", || matches!(last(), Some(State::Stopped { .. }))).await;
    assert_eq!(other.lock().expect("held").asked, Vec::<String>::new());
    program.lock().expect("held").leads_to = None;
    until("ok again", is_ok).await;

    // The key is taken back there.
    program.lock().expect("held").refuses = true;
    until("refused", is_pair).await;
    let say = match last() {
        Some(State::Stopped { say, .. }) => say,
        _ => String::new(),
    };
    assert_eq!(
        say,
        "Rust Panel doesn't let this PC in any more. Get a new code there."
    );

    // Another address gets no key, and an address on this PC works as it always did, with its picture.
    host.set_setting("network.data.address", json!(near));
    until("ok elsewhere", is_ok).await;
    until("its picture", || {
        let asked = &other.lock().expect("held").asked;
        asked
            .iter()
            .any(|asked| asked.starts_with("GET /api/images/"))
    })
    .await;
    let asked = other.lock().expect("held").asked.concat().to_lowercase();
    assert!(!asked.contains("authorization"), "{asked}");
    running.stop().await;
    let all = format!("{:?} {:?} {:?}", host.log(), host.states(), host.values());
    assert!(!all.contains(KEY) && !all.contains(&far), "{all}");
}
