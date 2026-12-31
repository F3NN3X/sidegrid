//! A server of its own for one test, and a page that listens to it.
#![allow(dead_code)]
use serde_json::Value;
use sidegrid_server::client::{Reply, ask};
use sidegrid_server::run_file;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

pub const PATIENCE: Duration = Duration::from_secs(20);

/// A page hears a sign of life all the time, so waiting for words that never come has no end by itself.
fn in_time(began: Instant, text: &str) {
    assert!(began.elapsed() < 6 * PATIENCE, "a page never heard: {text}");
}

pub fn command(root: &PathBuf) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sidegrid-server"));
    command
        .env("SIDEGRID_DATA_DIR", root)
        .env("SIDEGRID_PORT", "0")
        // Not what plays on the PC that runs this.
        .env("SIDEGRID_SOURCES", "clock")
        .env_remove("SIDEGRID_TOUCH")
        .env_remove("SIDEGRID_RUST_PANEL_FILE")
        .env_remove("SIDEGRID_SHOWN_PIPES")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    command
}

/// Runs this test in a program of its own, and says whether that was done: for one that has the whole program ask a stand-in, which goes once.
pub fn ran_alone(test: &str) -> bool {
    const ALONE: &str = "SIDEGRID_TEST_ALONE";
    if std::env::var_os(ALONE).is_some() {
        return false;
    }
    let done = Command::new(std::env::current_exe().expect("this program"))
        .args(["--exact", test, "--nocapture"])
        .env(ALONE, "1")
        .output()
        .expect("started");
    let said = String::from_utf8_lossy(&done.stdout);
    let why = String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success(), "{said}{why}");
    assert!(
        said.contains("1 passed"),
        "no test is called {test}: {said}"
    );
    true
}

/// A folder that no other test has, whatever it calls its own: they all run in one program.
pub fn own_folder(name: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let next = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("sidegrid-{name}-{}-{next}", std::process::id()))
}

pub struct Server {
    pub root: PathBuf,
    pub child: Child,
    pub port: u16,
    pub token: String,
}

impl Server {
    pub fn start(name: &str) -> Self {
        let root = own_folder(name);
        let _ = std::fs::remove_dir_all(&root);
        Self::on(root)
    }

    /// On a folder that has something in it already.
    pub fn on(root: PathBuf) -> Self {
        let command = command(&root);
        Self::by(root, command)
    }

    /// On such a folder, at this port.
    pub fn at(root: PathBuf, port: u16) -> Self {
        let mut command = command(&root);
        command.env("SIDEGRID_PORT", port.to_string());
        Self::by(root, command)
    }

    /// Started this way. What comes before the line that says it is ready is another program's.
    pub fn by(root: PathBuf, mut command: Command) -> Self {
        let temp = temp(&root);
        std::fs::create_dir_all(&temp).expect("made");
        command.env("TEMP", &temp).env("TMP", &temp);
        let mut child = command.spawn().expect("started");
        let mut out = BufReader::new(child.stdout.take().expect("its output"));
        let mut line = String::new();
        while !line.contains('{') {
            line.clear();
            assert_ne!(out.read_line(&mut line).expect("a line"), 0, "it is ready");
        }
        let ready = &line[line.find('{').expect("found")..];
        let ready: Value = serde_json::from_str(ready).expect("JSON");
        assert_eq!(ready["pid"], child.id());
        // It stays open: a test program that is the server says something after a minute, and ends when it can't.
        child.stdout = Some(out.into_inner());
        let run = run_file::read(&root).expect("run.json");
        assert_eq!(ready["port"], run.port);
        Self {
            root,
            child,
            port: run.port,
            token: format!("Bearer {}", run.token),
        }
    }

    pub fn ask(&self, method: &str, path: &str, headers: &[(&str, &str)], body: &[u8]) -> Reply {
        ask(self.port, method, path, headers, body, PATIENCE).expect("an answer")
    }

    /// The same, as the app asks.
    pub fn as_app(&self, method: &str, path: &str, headers: &[(&str, &str)], body: &[u8]) -> Reply {
        let mut all = vec![("Authorization", self.token.as_str())];
        all.extend(headers);
        self.ask(method, path, &all, body)
    }

    /// Has something wait, and gives the code it shows and what it waits with.
    pub fn wait(&self) -> (String, String) {
        let pair = told(&self.ask("POST", "/api/pair", &[], b""));
        let text = |key: &str| pair[key].as_str().expect("a text").to_string();
        (text("code"), format!("Bearer {}", text("secret")))
    }

    /// Lets in what shows this code. `more` goes with it.
    pub fn let_in(&self, kind: &str, code: &str, more: &Value) -> Reply {
        let mut body = more.clone();
        body["code"] = code.into();
        let path = format!("/api/{kind}/pair");
        self.as_app("POST", &path, &[], body.to_string().as_bytes())
    }

    /// Fetches the key of what was let in.
    pub fn fetch(&self, secret: &str) -> Reply {
        self.ask("GET", "/api/pair", &[("Authorization", secret)], b"")
    }

    /// Pairs one with `more`, and gives its key.
    pub fn pair_with(&self, kind: &str, more: &Value) -> String {
        let (code, secret) = self.wait();
        assert_eq!(self.let_in(kind, &code, more).status, 201);
        let paired = told(&self.fetch(&secret));
        paired["key"].as_str().expect("a key").to_string()
    }

    /// Pairs a new one of `displays` or `remotes`, and gives its key.
    pub fn pair(&self, kind: &str) -> String {
        let (code, secret) = self.wait();
        let done = self.let_in(kind, &code, &serde_json::json!({ "title": "Desk" }));
        assert_eq!(done.status, 201);
        let paired = told(&self.fetch(&secret));
        assert_eq!(paired["id"], "desk");
        paired["key"].as_str().expect("a key").to_string()
    }
}

pub fn told(reply: &Reply) -> Value {
    serde_json::from_slice(&reply.body).expect("JSON")
}

/// Has the app save this document, over what is there.
pub fn put(server: &Server, path: &str, doc: &Value) -> Reply {
    let now = server.as_app("GET", path, &[], b"");
    let from = now.header("etag").filter(|_| now.status == 200);
    let from = from.map_or(("If-None-Match", "*"), |version| ("If-Match", version));
    let done = server.as_app("PUT", path, &[from], doc.to_string().as_bytes());
    let said = String::from_utf8_lossy(&done.body);
    assert!(done.status < 300, "{path}: {said}");
    done
}

/// Looks until it is there.
pub fn until<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let began = Instant::now();
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(began.elapsed() < PATIENCE, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A server's own folder for what only lasts a moment, beside its data: one that is ended at once doesn't tidy up.
fn temp(root: &Path) -> PathBuf {
    let mut temp = root.as_os_str().to_owned();
    temp.push("-temp");
    temp.into()
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        // What Windows keeps for the scripts of its packages, and of no others: another check may run beside this one.
        let packages = sidegrid_formats::installed::all(&self.root).unwrap_or_default();
        let names = packages.keys();
        let mut names: Vec<_> = names
            .map(|id| sidegrid_server::plugins::container(&self.root, id))
            .collect();
        let _ = std::fs::remove_dir_all(&self.root);
        // The helpers end a moment after the server, and stand in this until then.
        let temp = temp(&self.root);
        for _ in 0..50 {
            names.retain(|name| sidegrid_scripts::remove_container(name).is_err());
            let _ = std::fs::remove_dir_all(&temp);
            if names.is_empty() && !temp.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

pub fn code(reply: &Reply) -> String {
    let body: Value = serde_json::from_slice(&reply.body).expect("JSON");
    let said = body["error"]["say"].as_str().expect("a sentence");
    assert!(!said.is_empty());
    body["error"]["code"].as_str().expect("a code").to_string()
}

/// The status, and the code when it is a refusal.
pub fn answered(reply: &Reply) -> (u16, String) {
    let why = if reply.status < 400 {
        String::new()
    } else {
        code(reply)
    };
    (reply.status, why)
}

/// A live connection as a page has it: what it says is read until it has said this.
pub struct Page(BufReader<std::net::TcpStream>);

impl Page {
    pub fn open(server: &Server, names: &str) -> Self {
        Self::with(
            server,
            &server.token,
            &format!("display=desk&names={names}"),
        )
    }

    /// With this as its key, and this after the question mark.
    pub fn with(server: &Server, token: &str, query: &str) -> Self {
        Self::at(server.port, token, query)
    }

    /// At a port where the server is, or was.
    pub fn at(port: u16, token: &str, query: &str) -> Self {
        Self::on(port, token, &format!("/api/live?{query}"))
    }

    /// Any live connection, by its address.
    pub fn on(port: u16, token: &str, path: &str) -> Self {
        use std::io::Write;
        let host = format!("127.0.0.1:{port}");
        let mut stream = std::net::TcpStream::connect(&host).expect("connected");
        stream.set_read_timeout(Some(PATIENCE)).expect("set");
        let ask = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nAuthorization: {token}\r\n\r\n");
        stream.write_all(ask.as_bytes()).expect("asked");
        Self(BufReader::new(stream))
    }

    /// All it says up to the line that has this. None when it ended before.
    pub fn heard(&mut self, text: &str) -> Option<String> {
        let mut heard = String::new();
        let began = Instant::now();
        loop {
            in_time(began, text);
            let from = heard.len();
            if self.0.read_line(&mut heard).ok()? == 0 {
                return None;
            }
            if heard[from..].contains(text) {
                return Some(heard);
            }
        }
    }

    /// The line that has this. None when it ended before.
    pub fn until(&mut self, text: &str) -> Option<String> {
        let began = Instant::now();
        loop {
            in_time(began, text);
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
