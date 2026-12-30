//! https and http at one port. The server listens on this PC alone and takes that for its network at home: see `is_tried_here`.
use crate::support;

use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use serde_json::Value;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::{Duration, Instant};
use support::{PATIENCE, Server, command, told};

/// Comes by https as a browser does that trusts this certificate.
fn connect(server: &Server, root: &[u8]) -> Option<StreamOwned<ClientConnection, TcpStream>> {
    let mut roots = RootCertStore::empty();
    roots.add(CertificateDer::from(root.to_vec())).ok()?;
    // Deprecated for having no post-quantum key exchange, and what the server uses too.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .ok()?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from("127.0.0.1").ok()?;
    let tls = ClientConnection::new(Arc::new(config), name).ok()?;
    let stream = TcpStream::connect(("127.0.0.1", server.port)).ok()?;
    stream.set_read_timeout(Some(PATIENCE)).ok()?;
    Some(StreamOwned::new(tls, stream))
}

/// Asks that way, and gives the head and the body.
fn ask(server: &Server, root: &[u8], method: &str, path: &str, more: &str) -> Option<String> {
    let mut stream = connect(server, root)?;
    let port = server.port;
    let asked = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n{more}\r\n"
    );
    stream.write_all(asked.as_bytes()).ok()?;
    let mut said = Vec::new();
    // It says goodbye or just ends.
    let _ = stream.read_to_end(&mut said);
    Some(String::from_utf8_lossy(&said).to_ascii_lowercase())
}

fn put(server: &Server, on: bool) -> Value {
    let body = format!("{{\"on\":{on}}}");
    let done = server.as_app("PUT", "/api/secure", &[], body.as_bytes());
    assert_eq!(done.status, 200);
    told(&done)
}

#[test]
fn https_and_http_are_answered_at_one_port() {
    let root = std::env::temp_dir().join(format!("sidegrid-secure-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut command = command(&root);
    command.env("SIDEGRID_HTTPS_HERE", "1");
    let server = Server::by(root, command);
    let certificate = || server.ask("GET", "/certificate.crt", &[], b"");

    // Nobody but this PC changes it, and there is nothing before that.
    assert_eq!(server.ask("GET", "/api/secure", &[], b"").status, 401);
    assert_eq!(
        server
            .ask("PUT", "/api/secure", &[], b"{\"on\":true}")
            .status,
        401
    );
    assert_eq!(certificate().status, 404);
    let state = put(&server, true);
    assert_eq!(state["works"], true, "{state}");
    let root = certificate().body;
    let get = |path: &str, more: &str| ask(&server, &root, "GET", path, more);
    let is = |said: Option<String>, status: &str| {
        let said = said.expect("an answer");
        assert!(said.starts_with(&format!("http/1.1 {status}")), "{said}");
        said
    };

    // The question of our own page at http, and of nobody else's.
    let asks = |page: &str| get("/api/secure/hello", &format!("Origin: http://{page}\r\n"));
    let own = format!("127.0.0.1:{}", server.port);
    let hello = is(asks(&own), "204");
    let may = format!("access-control-allow-origin: http://{own}\r\n");
    assert!(hello.contains(&may), "{hello}");
    let hello = is(asks("evil.example"), "403");
    assert!(!hello.contains("access-control"), "{hello}");
    assert_eq!(server.ask("GET", "/api/secure/hello", &[], b"").status, 404);

    // A page that came over http may be anybody's.
    let from = |how: &str| {
        let origin = format!(
            "Origin: {how}://127.0.0.1:{}\r\nContent-Length: 0\r\n",
            server.port
        );
        ask(&server, &root, "POST", "/api/pair", &origin)
    };
    is(from("http"), "403");
    is(from("https"), "20");

    // Those who say nothing, or stop in the middle of a greeting, are in nobody's way, and are let go in the end.
    let greetings: [&[u8]; 3] = [b"", &[22, 3, 1, 2, 0, 1], &[22, 255, 255, 255, 255, 0]];
    let quiet = greetings.map(|greeting| {
        let mut stream = TcpStream::connect(("127.0.0.1", server.port)).expect("connected");
        stream.write_all(greeting).expect("said");
        stream
    });
    let began = Instant::now();
    is(get("/api/secure/hello", ""), "204");
    assert_eq!(certificate().status, 200);
    assert!(began.elapsed() < Duration::from_secs(8));
    for mut stream in quiet {
        stream.set_read_timeout(Some(PATIENCE)).expect("set");
        let mut rest = Vec::new();
        let end = stream.read_to_end(&mut rest);
        let is_let_go = end.map_err(|e| e.kind());
        let late = [std::io::ErrorKind::WouldBlock, std::io::ErrorKind::TimedOut];
        assert!(!is_let_go.is_err_and(|kind| late.contains(&kind)));
    }

    // Off is off, also for whoever is there, and on again it is the same certificate: the devices have it.
    let mut open = connect(&server, &root).expect("connected");
    let host = format!("127.0.0.1:{}", server.port);
    let head = format!("GET /api/status HTTP/1.1\r\nHost: {host}\r\n\r\n");
    open.write_all(head.as_bytes()).expect("asked");
    open.read_exact(&mut [0; 12]).expect("answered");
    let began = Instant::now();
    put(&server, false);
    let _ = open.read_to_end(&mut Vec::new());
    assert!(began.elapsed() < Duration::from_secs(5), "it stayed open");
    assert!(get("/api/secure/hello", "").is_none_or(|said| !said.contains("204")));
    assert_eq!(certificate().status, 404);
    put(&server, true);
    assert_eq!(certificate().body, root);
    let gone = server.as_app("DELETE", "/api/secure", &[], b"");
    assert_eq!(told(&gone)["on"], false);
    assert!(!server.root.join("state/https.json").exists());
}
