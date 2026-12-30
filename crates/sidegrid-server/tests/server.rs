//! The server as the app starts it: its own process, on a folder of its own and a port that is free.
use crate::support;

use serde_json::Value;
use sidegrid_server::client::Reply;
use sidegrid_server::http::table::{Who, table};
use sidegrid_server::run_file;
use std::path::PathBuf;
use std::time::Duration;
use support::{PATIENCE, Page, Server, code, command};

/// Every answer has them, whatever it says.
fn has_headers(reply: &Reply) {
    let policy = reply.header("content-security-policy").expect("a policy");
    for part in [
        "default-src 'none'",
        "base-uri 'none'",
        "form-action 'none'",
    ] {
        assert!(policy.contains(part), "{policy}");
    }
    assert_eq!(reply.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(reply.header("referrer-policy"), Some("no-referrer"));
    let resources = reply.header("cross-origin-resource-policy");
    assert_eq!(resources, Some("same-origin"));
    assert_eq!(reply.header("access-control-allow-origin"), None);
}

/// What anyone can call. A new one is written down here too, or this fails.
const ANYONE: [(&str, &str); 10] = [
    ("GET", "/"),
    ("GET", "/{*path}"),
    ("GET", "/api/status"),
    ("GET", "/api/secure/hello"),
    ("GET", "/certificate.crt"),
    ("POST", "/api/pair"),
    ("GET", "/api/pair"),
    ("GET", "/sign-in/back"),
    ("GET", "/sign-in/done"),
    ("GET", "/api/stream/{ticket}"),
];

#[test]
fn anyone_can_call_these_and_no_others() {
    let server = Server::start("anyone");
    let all = table();
    let anyone = all.iter().filter(|r| r.who == Who::Anyone);
    let anyone: Vec<_> = anyone.map(|r| (r.method.as_str(), r.path)).collect();
    assert_eq!(anyone, ANYONE);
    for (method, path) in ANYONE {
        let path = path
            .replace("{*path}", "screen/")
            .replace("{ticket}", &"0".repeat(64));
        let reply = server.ask(method, &path, &[], b"");
        has_headers(&reply);
        let expected: &[u16] = match (method, path.as_str()) {
            ("POST", _) => &[201],
            // Nobody waits with nothing.
            (_, "/api/pair") => &[404],
            // They are there only while https is on, and hello only over that.
            (_, "/api/secure/hello" | "/certificate.crt") => &[404],
            // It opens nothing without a ticket that was given.
            (_, path) if path.starts_with("/api/stream/") => &[404],
            // Nobody signs in to anything, which the next page says.
            (_, "/sign-in/back") => &[303],
            (_, "/sign-in/done") => &[400],
            // The pages may not be built here.
            _ => &[200, 503],
        };
        assert!(expected.contains(&reply.status), "{method} {path}");
        if method == "GET" {
            let head = server.ask("HEAD", &path, &[], b"");
            has_headers(&head);
            assert_eq!((head.status, head.body.len()), (reply.status, 0), "{path}");
        }
        assert_eq!(server.ask(method, &path, &[], b"x").status, 413, "{path}");
    }
    // The studio has a place of its own, and a display's page is not in it.
    let refused = server.ask("GET", "/studio/", &[], b"");
    assert_eq!((refused.status, code(&refused).as_str()), (403, "studio"));
    let studio = [("Host", "studio.localhost")];
    let studio = server.ask("GET", "/studio/", &studio, b"");
    has_headers(&studio);
    assert!([200, 503].contains(&studio.status));

    let refused = server.ask("HEAD", "/api/files/settings", &[], b"");
    has_headers(&refused);
    assert_eq!((refused.status, refused.body.len()), (401, 0));

    let told = |reply: Reply| serde_json::from_slice::<Value>(&reply.body).expect("JSON");
    let status = told(server.ask("GET", "/api/status", &[], b""));
    let names: Vec<_> = status.as_object().expect("an object").keys().collect();
    assert_eq!(names, ["version"]);
    let status = told(server.as_app("GET", "/api/status", &[], b""));
    assert_eq!(status["data"]["state"], "ok");
}

#[test]
fn every_route_refuses_who_it_should() {
    let server = Server::start("routes");
    let display = format!("Bearer {}", server.pair("displays"));
    let remote = format!("Bearer {}", server.pair("remotes"));
    let routes = table();
    assert!(routes.len() > 10);
    // All that a remote can do. Another one here is another thing that whoever has its key can do.
    let of_remotes = routes.iter().filter(|route| route.who == Who::Control);
    let of_remotes: Vec<_> = of_remotes
        .map(|route| (route.method.as_str(), route.path))
        .collect();
    let all = [
        ("GET", "/api/control"),
        ("GET", "/api/control/live"),
        ("POST", "/api/control"),
        ("GET", "/api/control/values"),
        ("GET", "/api/control/values/now"),
        ("POST", "/api/control/live/{connection}/values"),
    ];
    assert_eq!(of_remotes, all);
    for route in &routes {
        let path = route
            .path
            .replace("{kind}", "screens")
            .replace("{id}", "desk")
            .replace("{name}", "none")
            .replace("{connection}", "none")
            .replace("{version}", "none")
            .replace("{package}", "mine")
            .replace("{theme}", "none")
            .replace("{*file}", "none.svg")
            .replace("{*path}", "screen/desk");
        let method = route.method.as_str();
        let what = format!("{method} {path}");
        let refused = |headers: &[(&str, &str)], status: u16, why: &str| {
            let reply = server.ask(method, &path, headers, b"");
            assert_eq!(
                (reply.status, code(&reply).as_str()),
                (status, why),
                "{what}"
            );
            has_headers(&reply);
        };
        let token = ("Authorization", server.token.as_str());
        refused(&[token, ("Host", "evil.example")], 421, "host");
        refused(&[token, ("Origin", "http://evil.example")], 403, "origin");
        if method != "GET" {
            refused(&[token, ("Sec-Fetch-Site", "cross-site")], 403, "origin");
        }
        let (display, remote) = (
            ("Authorization", display.as_str()),
            ("Authorization", remote.as_str()),
        );
        match route.who {
            Who::Anyone => {}
            Who::ThisPc => {
                refused(&[], 401, "token");
                refused(&[("Authorization", "Bearer 0")], 401, "token");
                refused(&[display], 401, "token");
                refused(&[remote], 401, "token");
            }
            Who::Display => {
                refused(&[], 401, "paired");
                refused(&[remote], 403, "not-yours");
            }
            Who::Control => {
                refused(&[], 401, "paired");
                refused(&[("Authorization", "Bearer 0")], 401, "paired");
                if path.contains("/values") {
                    // Nobody has let it read them.
                    refused(&[remote], 403, "values");
                } else if method == "POST" {
                    refused(&[remote], 400, "request");
                }
                refused(&[display], 403, "not-yours");
            }
            Who::Hook => {
                for who in [token, display, remote, ("x-sidegrid-hook", "0.0.0")] {
                    refused(&[who], 401, "hook");
                }
            }
        }
    }

    let unknown = server.as_app("GET", "/api/nothing", &[], b"");
    assert_eq!((unknown.status, code(&unknown).as_str()), (404, "missing"));
    let method = server.as_app("DELETE", "/api/status", &[], b"");
    assert_eq!((method.status, code(&method).as_str()), (405, "method"));
    let large = vec![b' '; 2 * 1024 * 1024 + 1];
    let large = server.as_app("PUT", "/api/files/settings", &[], &large);
    assert_eq!((large.status, code(&large).as_str()), (413, "large"));
}

#[test]
fn a_document_goes_there_and_back() {
    let server = Server::start("documents");
    let path = "/api/files/settings";
    let first = server.as_app("GET", path, &[], b"");
    assert_eq!((first.status, first.header("etag")), (200, None));

    let new = [("If-None-Match", "*")];
    let made = server.as_app("PUT", path, &new, br#"{"format":1,"debug":true}"#);
    assert_eq!(made.status, 201);
    let tag = made.header("etag").expect("a version").to_string();
    let read = server.as_app("GET", path, &[], b"");
    assert_eq!(read.header("etag"), Some(tag.as_str()));

    let from = [("If-Match", tag.as_str())];
    let next = server.as_app("PUT", path, &from, br#"{"format":1}"#);
    assert_eq!(next.status, 200);
    let late = server.as_app("PUT", path, &from, br#"{"format":1}"#);
    assert_eq!((late.status, code(&late).as_str()), (409, "stale"));
    let from = [("If-Match", next.header("etag").expect("a version"))];
    let wrong = server.as_app("PUT", path, &from, br#"{"format":1,"debug":"yes"}"#);
    assert_eq!((wrong.status, code(&wrong).as_str()), (422, "wrong"));
    let none = server.as_app("PUT", path, &[], br#"{"format":1}"#);
    assert_eq!((none.status, code(&none).as_str()), (428, "version"));

    // An id of two parts is one name in an address.
    let path = "/api/files/changes/sidegrid%2Fclassic";
    let changes = br#"{"format":1,"theme":"sidegrid/classic"}"#;
    assert_eq!(server.as_app("PUT", path, &new, changes).status, 201);
    assert_eq!(server.as_app("GET", path, &[], b"").status, 200);
}

#[test]
fn one_server_has_the_folder_and_it_stops_when_asked() {
    let mut server = Server::start("second");
    let second = command(&server.root).output().expect("ran");
    assert_eq!(second.status.code(), Some(3));
    assert!(second.stdout.is_empty());

    assert_eq!(server.as_app("POST", "/api/stop", &[], b"").status, 202);
    assert_eq!(server.child.wait().expect("ended").code(), Some(0));
    assert!(run_file::read(&server.root).is_none());
}

#[test]
fn a_debug_build_never_takes_the_real_folder() {
    let done = command(&PathBuf::new()).output().expect("ran");
    assert_eq!(done.status.code(), Some(2));
}

/// Connections of this PC without the token: some say nothing, and some ask and never read what comes.
#[test]
fn whoever_never_reads_keeps_nobody_out() {
    use std::io::Write;
    let server = Server::start("crowd");
    let ask = b"GET /api/status HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n".repeat(2000);
    let mut crowd = Vec::new();
    for n in 0..300 {
        let Ok(mut stream) = std::net::TcpStream::connect(("127.0.0.1", server.port)) else {
            continue;
        };
        if n % 4 > 0 {
            stream.set_nonblocking(true).expect("set");
            let _ = stream.write(&ask);
        }
        crowd.push(stream);
    }
    std::thread::sleep(Duration::from_secs(1));
    for _ in 0..40 {
        let status = server.as_app("GET", "/api/status", &[], b"");
        assert_eq!(status.status, 200);
    }
}

#[test]
fn a_refusal_is_heard_by_who_is_still_sending() {
    use std::io::{Read, Write};
    let server = Server::start("sending");
    let body = vec![b' '; 8 * 1024 * 1024];
    let host = format!("127.0.0.1:{}", server.port);
    for (path, token, status) in [
        ("/api/files/settings", "none", 401),
        ("/api/files/settings", server.token.as_str(), 413),
        ("/api/nothing", server.token.as_str(), 405),
    ] {
        let mut stream = std::net::TcpStream::connect(&host).expect("connected");
        let head = format!(
            "PUT {path} HTTP/1.1\r\nHost: {host}\r\nAuthorization: {token}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all(head.as_bytes()).expect("sent");
        stream.write_all(&body).expect("it can be sent");
        let mut answer = String::new();
        stream
            .read_to_string(&mut answer)
            .expect("the whole answer");
        assert!(
            answer.starts_with(&format!("HTTP/1.1 {status} ")),
            "{answer}"
        );
    }
}

#[test]
fn a_page_hears_what_is_new_and_every_page_ends_with_the_server() {
    let mut server = Server::start("live");
    let mut page = Page::open(&server, "clock.*");
    assert!(page.until("HTTP/1.1 200").is_some());
    let open = page.until("\"connection\":").expect("who it is");
    let open: Value = serde_json::from_str(open.trim_start_matches("data: ")).expect("JSON");
    let names = format!(
        "/api/live/{}/names",
        open["connection"].as_str().expect("an id")
    );
    assert!(page.until("clock.day").is_some());
    let ask = |body: &[u8]| server.as_app("POST", &names, &[], body);
    assert_eq!(ask(br#"{"seq":2,"names":["now"]}"#).status, 204);
    assert!(page.until("\"now\":").is_some());
    let late = ask(br#"{"seq":2,"names":["now"]}"#);
    assert_eq!(
        (late.status, late.body.as_slice()),
        (409, br#"{"seq":2}"#.as_slice())
    );
    let wrong = ask(br#"{"seq":3,"names":["not a name"]}"#);
    assert_eq!((wrong.status, code(&wrong).as_str()), (422, "names"));

    // As many as there can be, most of which never read. One more has no room, and the app still gets everything.
    let mut others: Vec<_> = (1..64).map(|_| Page::open(&server, "*")).collect();
    for other in &mut others {
        assert!(other.until("HTTP/1.1 200").is_some());
    }
    assert!(Page::open(&server, "*").until("HTTP/1.1 503").is_some());
    for _ in 0..40 {
        assert_eq!(server.as_app("GET", "/api/values", &[], b"").status, 200);
    }
    drop(others.pop());
    let began = std::time::Instant::now();
    while Page::open(&server, "*")
        .until("HTTP/1.1 ")
        .is_none_or(|l| !l.contains("200"))
    {
        assert!(began.elapsed() < PATIENCE, "a page that left makes room");
    }

    let began = std::time::Instant::now();
    assert_eq!(server.as_app("POST", "/api/stop", &[], b"").status, 202);
    assert!(page.until("nothing says this").is_none(), "it ended");
    assert_eq!(server.child.wait().expect("ended").code(), Some(0));
    assert!(
        began.elapsed() < Duration::from_secs(2),
        "{:?}",
        began.elapsed()
    );
}

#[test]
fn the_values_and_their_history_can_be_asked_for() {
    let server = Server::start("values");
    let told = |path: &str| {
        let reply = server.as_app("GET", path, &[], b"");
        assert_eq!(reply.status, 200, "{path}");
        serde_json::from_slice::<Value>(&reply.body).expect("JSON")
    };
    assert!(
        told("/api/values")["values"]
            .as_array()
            .is_some_and(|v| v.len() > 100)
    );
    let now = told("/api/values/now?names=clock.day,services.ok");
    assert!(
        now["set"]
            .as_object()
            .is_some_and(|set| set.len() <= 2 && set.contains_key("services.ok"))
    );
    let nothing = told("/api/history?name=cpu.load&span=15");
    assert_eq!(
        (nothing["points"].as_array().map(Vec::len), &nothing["max"]),
        (Some(0), &Value::Null)
    );
    for (path, status, why) in [
        ("/api/history?name=cpu.name&span=15", 404, "no-history"),
        ("/api/history?name=cpu.load&span=0", 400, "span"),
        ("/api/history?name=cpu.load&span=NaN", 400, "span"),
        ("/api/live?display=No%20Name", 400, "display"),
        ("/api/picture/none", 404, "missing"),
        ("/api/live?names=sensors*", 422, "names"),
    ] {
        let reply = server.as_app("GET", path, &[], b"");
        assert_eq!(
            (reply.status, code(&reply).as_str()),
            (status, why),
            "{path}"
        );
    }
    assert_eq!(
        server.as_app("DELETE", "/api/history", &[], b"").status,
        204
    );
    // A backup has the user's files, and not this.
    assert_eq!(server.as_app("POST", "/api/backups", &[], b"").status, 201);
    assert!(server.root.join("state/history.db").exists());
}

/// A browser asks `[::1]` first for a name like `studio.localhost`: whoever listens there would be given the token.
#[test]
fn the_port_is_its_own_over_ipv6_too() {
    use std::io::{Read, Write};
    let there = |port: u16| std::net::TcpListener::bind((std::net::Ipv6Addr::LOCALHOST, port));
    let theirs = there(0).expect("a port");
    let port = theirs.local_addr().expect("its address").port();
    let root = std::env::temp_dir().join(format!("sidegrid-six-{}", std::process::id()));
    let mut refused = command(&root);
    refused.env("SIDEGRID_PORT", port.to_string());
    let refused = refused.stderr(std::process::Stdio::piped()).output();
    let refused = refused.expect("it ended");
    assert_eq!(refused.status.code(), Some(4));
    let said = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(
        said.contains(&format!("port {port} is in use by")),
        "{said}"
    );
    let _ = std::fs::remove_dir_all(&root);
    drop(theirs);

    let server = Server::start("six-too");
    assert!(there(server.port).is_err(), "it is the server's");
    let mut stream = std::net::TcpStream::connect((std::net::Ipv6Addr::LOCALHOST, server.port))
        .expect("it listens");
    let mut asked = |host: &str| {
        let request = format!("GET /api/status HTTP/1.1\r\nHost: {host}\r\n\r\n");
        stream.write_all(request.as_bytes()).expect("asked");
        let mut answer = [0; 12];
        stream.read_exact(&mut answer).expect("an answer");
        // The rest of it, before the next.
        let mut rest = [0; 65_536];
        let _ = stream.read(&mut rest).expect("the rest");
        String::from_utf8_lossy(&answer).into_owned()
    };
    let port = server.port;
    assert_eq!(asked(&format!("studio.localhost:{port}")), "HTTP/1.1 200");
    assert_eq!(asked("evil.example"), "HTTP/1.1 421", "the same guard");
}
