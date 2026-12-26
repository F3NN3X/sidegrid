//! InfoPanel 2 from the link that is pasted to its readings on a page: that link can do everything there, and is nowhere afterwards.
#[path = "support/studio.rs"]
mod studio;
mod support;

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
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

/// In the place of InfoPanel 2: one sensor, for who has the key.
fn infopanel() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = listener.local_addr().expect("its address");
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
            let key = "libre:/amdcpu/0/load/0";
            let is_session = asked.contains(&format!("Bearer {SESSION}\r\n"));
            let is_in = is_session || asked.contains(&format!("Bearer {KEY}\r\n"));
            let path = asked.split(' ').nth(1).unwrap_or_default();
            let (status, body) = match path {
                "/healthz" => (200, "ok".to_string()),
                _ if !is_in => (401, String::new()),
                "/api/tokens" if is_session => (201, json!({ "id": "1", "token": KEY }).to_string()),
                "/api/session" => (200, json!({ "engineVersion": "2.0.0-beta.2", "protocol": 2 }).to_string()),
                "/api/sensors" => (200, json!([{ "key": key, "source": "libre", "group": "Acme Core 8", "name": "CPU Total", "unit": "%", "status": "live", "type": "number" }]).to_string()),
                "/api/sensors/values" => (200, json!([{ "key": key, "now": 37, "unit": "%", "status": "live" }]).to_string()),
                _ => (404, String::new()),
            };
            let length = body.len();
            let answer = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            );
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    at
}

#[test]
fn a_link_brings_the_sensors_and_neither_it_nor_the_key_is_seen_again() {
    let at = infopanel();
    let port = at.port().to_string();
    // Rust Panel isn't started yet.
    let rust_panel = TcpListener::bind("127.0.0.1:0").expect("a port");
    let rust_panel_at = rust_panel.local_addr().expect("its address");
    drop(rust_panel);
    let usual = rust_panel_at.port().to_string();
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
    let elsewhere = link("http://pc.example:7628", SESSION);
    let (status, said) = studio.ask("POST", "/api/connections", &elsewhere);
    assert_eq!((status, &said["error"]["code"]), (422, &json!("typed")));
    assert_eq!(
        studio.attempt(&link(&here, SESSION)),
        (true, "It works.".into())
    );

    let id = studio.add(&link(&here, SESSION));
    studio.until(&id, "ok");
    studio.value("cpu.load", &|v| *v == 37);
    let programs = studio.get("/api/sensor-programs");
    let own = &programs["programs"][0];
    assert_eq!(
        (&own["title"], &own["main"]),
        (&json!("InfoPanel 2.0.0-beta.2"), &json!(true))
    );
    assert_eq!(
        studio
            .ask("POST", "/api/connections", &link(&here, SESSION))
            .0,
        409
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

    // Rust Panel comes first as soon as it is there, and InfoPanel 2 when it is chosen.
    let rust_panel = TcpListener::bind(rust_panel_at).expect("the port again");
    std::thread::spawn(move || {
        for stream in rust_panel.incoming() {
            let mut stream = stream.expect("a connection");
            let _ = stream.read(&mut [0u8; 4096]);
            let body = json!({ "app": "rust-panel", "sensors": { "libre.acme_core_8_cpu_total": { "name": "Acme Core 8 CPU Total", "value": 12, "unit": "%" } } }).to_string();
            let length = body.len();
            let answer = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            );
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    studio.value("cpu.load", &|v| *v == 12);
    let settings = json!({ "format": 1, "network": { "data": { "address": "http://infopanel-2.localhost" } } });
    let new = [("If-None-Match", "*")];
    let body = settings.to_string();
    let saved = studio
        .server
        .as_app("PUT", "/api/files/settings", &new, body.as_bytes());
    assert!(saved.status < 300, "{}", saved.status);
    studio.value("cpu.load", &|v| *v == 37);

    // The key can't revoke itself, and that is said.
    let (status, said) = studio.ask("DELETE", &format!("/api/connections/{id}"), &Value::Null);
    assert!(
        status == 200
            && said["say"]
                .as_str()
                .is_some_and(|say| say.contains("InfoPanel"))
    );
    studio.value("cpu.load", &Value::is_null);
}
