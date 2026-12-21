//! The server as the app starts it: its own process, on a folder of its own and a port that is free.
use serde_json::Value;
use sidegrid_server::client::{Reply, ask};
use sidegrid_server::http::table::{Who, table};
use sidegrid_server::run_file;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(20);

fn command(root: &PathBuf) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sidegrid-server"));
    command
        .env("SIDEGRID_DATA_DIR", root)
        .env("SIDEGRID_PORT", "0")
        // Not what plays on the PC that runs this.
        .env("SIDEGRID_SOURCES", "clock")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    command
}

struct Server {
    root: PathBuf,
    child: Child,
    port: u16,
    token: String,
}

impl Server {
    fn start(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("sidegrid-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut child = command(&root).spawn().expect("started");
        let mut line = String::new();
        BufReader::new(child.stdout.take().expect("its output"))
            .read_line(&mut line)
            .expect("a line");
        let ready: Value = serde_json::from_str(&line).expect("JSON");
        assert_eq!(ready["pid"], child.id());
        let run = run_file::read(&root).expect("run.json");
        assert_eq!(ready["port"], run.port);
        Self {
            root,
            child,
            port: run.port,
            token: format!("Bearer {}", run.token),
        }
    }

    fn ask(&self, method: &str, path: &str, headers: &[(&str, &str)], body: &[u8]) -> Reply {
        ask(self.port, method, path, headers, body, PATIENCE).expect("an answer")
    }

    /// The same, as the app asks.
    fn as_app(&self, method: &str, path: &str, headers: &[(&str, &str)], body: &[u8]) -> Reply {
        let mut all = vec![("Authorization", self.token.as_str())];
        all.extend(headers);
        self.ask(method, path, &all, body)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn code(reply: &Reply) -> String {
    let body: Value = serde_json::from_slice(&reply.body).expect("JSON");
    let said = body["error"]["say"].as_str().expect("a sentence");
    assert!(!said.is_empty());
    body["error"]["code"].as_str().expect("a code").to_string()
}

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
const ANYONE: [(&str, &str); 3] = [("GET", "/"), ("GET", "/{*path}"), ("GET", "/api/status")];

#[test]
fn anyone_can_call_these_and_no_others() {
    let server = Server::start("anyone");
    let all = table();
    let anyone = all.iter().filter(|r| r.who == Who::Anyone);
    let anyone: Vec<_> = anyone.map(|r| (r.method.as_str(), r.path)).collect();
    assert_eq!(anyone, ANYONE);
    for (method, path) in ANYONE {
        let path = path.replace("{*path}", "studio/");
        let reply = server.ask(method, &path, &[], b"");
        has_headers(&reply);
        // The pages may not be built here.
        assert!([200, 503].contains(&reply.status), "{path}");
        let head = server.ask("HEAD", &path, &[], b"");
        has_headers(&head);
        assert_eq!((head.status, head.body.len()), (reply.status, 0), "{path}");
        assert_eq!(server.ask(method, &path, &[], b"x").status, 413, "{path}");
    }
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
    let routes = table();
    assert!(routes.len() > 10);
    for route in &routes {
        let path = route
            .path
            .replace("{kind}", "screens")
            .replace("{id}", "desk")
            .replace("{name}", "none")
            .replace("{connection}", "none")
            .replace("{version}", "none")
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
        match route.who {
            Who::Anyone => {}
            Who::ThisPc => {
                refused(&[], 401, "token");
                refused(&[("Authorization", "Bearer 0")], 401, "token");
            }
            Who::Display | Who::Control => refused(&[token], 403, "paired"),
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

/// A live connection as a page has it: what it says is read until it has said this.
struct Page(BufReader<std::net::TcpStream>);

impl Page {
    fn open(server: &Server, names: &str) -> Self {
        use std::io::Write;
        let host = format!("127.0.0.1:{}", server.port);
        let mut stream = std::net::TcpStream::connect(&host).expect("connected");
        stream.set_read_timeout(Some(PATIENCE)).expect("set");
        let token = &server.token;
        let ask = format!(
            "GET /api/live?display=desk&names={names} HTTP/1.1\r\nHost: {host}\r\nAuthorization: {token}\r\n\r\n"
        );
        stream.write_all(ask.as_bytes()).expect("asked");
        Self(BufReader::new(stream))
    }

    /// The line that has this. None when it ended before.
    fn until(&mut self, text: &str) -> Option<String> {
        loop {
            let mut line = String::new();
            if self.0.read_line(&mut line).ok()? == 0 {
                return None;
            }
            if line.contains(text) {
                return Some(line);
            }
        }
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
