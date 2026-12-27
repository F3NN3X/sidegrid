//! `sidegrid preview` listens on this PC only, answers nobody else's page, and gives nothing that isn't in the package's folder. What it draws
//! is tried in a browser: tests/e2e/preview-command.spec.mjs.
use serde_json::Value;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

const SECRET: &str = "nobody-may-see-this-4471";

struct Preview {
    child: Child,
    at: SocketAddr,
    folder: PathBuf,
}

impl Drop for Preview {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn write(folder: &Path, name: &str, text: &str) {
    let file = folder.join(name);
    fs::create_dir_all(file.parent().expect("a folder")).expect("made");
    fs::write(file, text).expect("written");
}

fn widget(text: &str) -> String {
    format!(
        r#"{{ "format": 1, "title": "One", "about": "For a test.", "icon": "cpu", "view": {{ "col": [{text}] }} }}"#
    )
}

fn start() -> Preview {
    let folder = std::env::temp_dir().join(format!("sidegrid-preview-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    write(&folder, "outside/secret.txt", SECRET);
    let root = folder.join("acme.demo");
    let about = r#"{ "format": 1, "title": "Demo", "about": "For a test.", "version": "0.1.0", "author": "acme", "license": "MIT" }"#;
    write(&root, "sidegrid.json", about);
    write(
        &root,
        "widgets/one/widget.json",
        &widget(r#"{ "text": "Hello" }"#),
    );
    let mut child = Command::new(env!("CARGO_BIN_EXE_sidegrid-cli"))
        .arg("preview")
        .arg(&root)
        .stdout(Stdio::piped())
        .spawn()
        .expect("started");
    let mut lines = BufReader::new(child.stdout.take().expect("its words")).lines();
    let first = lines.next().expect("a line").expect("read");
    // Nobody may hold it up.
    std::thread::spawn(move || lines.map_while(Result::ok).count());
    let at = first
        .split("http://")
        .nth(1)
        .and_then(|rest| rest.split('/').next());
    let at = at.expect("an address").parse().expect("an address");
    Preview { child, at, folder }
}

impl Preview {
    fn raw(&self, head: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(self.at).expect("there");
        stream
            .set_read_timeout(Some(Duration::from_secs(60)))
            .expect("set");
        write!(stream, "{head}\r\n\r\n").expect("asked");
        let mut said = String::new();
        stream.read_to_string(&mut said).expect("answered");
        let status = said.split(' ').nth(1).and_then(|n| n.parse().ok());
        let body = said.split_once("\r\n\r\n").map_or("", |(_, body)| body);
        (status.expect("a status"), body.to_string())
    }

    fn get(&self, path: &str) -> (u16, String) {
        self.raw(&format!("GET {path} HTTP/1.1\r\nHost: {}", self.at))
    }

    /// What it says once this is so.
    fn until(&self, is: impl Fn(&Value) -> bool) -> Value {
        let mut seen = 0;
        for _ in 0..20 {
            let (_, body) = self.get(&format!("/now?after={seen}"));
            let now: Value = serde_json::from_str(&body).expect("JSON");
            if is(&now) {
                return now;
            }
            seen = now["seen"].as_u64().expect("a number");
        }
        panic!("it never came");
    }
}

#[test]
fn only_this_pc_is_answered_and_only_with_what_is_in_the_folder() {
    let preview = start();
    assert!(preview.at.ip().is_loopback());
    // The address this PC has in its own network. Nothing is sent for this.
    let own = UdpSocket::bind("0.0.0.0:0").and_then(|socket| {
        socket.connect("192.0.2.1:9")?;
        socket.local_addr()
    });
    if let Ok(own) = own {
        let other = SocketAddr::new(own.ip(), preview.at.port());
        assert!(TcpStream::connect_timeout(&other, Duration::from_secs(2)).is_err());
    }

    let clean = |now: &Value| now["name"] == "acme.demo" && now["findings"] == Value::Array(vec![]);
    preview.until(clean);
    assert_eq!(preview.get("/").0, 200);
    for path in [
        "/../outside/secret.txt",
        "/..%2foutside%2fsecret.txt",
        "/draw/../../outside/secret.txt",
        "/draw/1/99",
        "/sidegrid.json",
        "/now",
    ] {
        assert_eq!(preview.get(path), (404, String::new()), "{path}");
    }
    // A page of somebody else that gave its name this address, and one that sends something here.
    let port = preview.at.port();
    let named = format!("GET / HTTP/1.1\r\nHost: elsewhere.example:{port}");
    assert_eq!(preview.raw(&named).0, 403);
    let sent = format!(
        "POST /told/1/0 HTTP/1.1\r\nHost: {}\r\nOrigin: http://elsewhere.example",
        preview.at
    );
    assert_eq!(preview.raw(&sent).0, 403);

    // A mistake is said in words, as soon as the file is saved.
    let root = preview.folder.join("acme.demo");
    write(
        &root,
        "widgets/one/widget.json",
        &widget(r#"{ "txet": "Hello" }"#),
    );
    preview.until(|now| now["findings"][0]["level"] == "error");
    write(
        &root,
        "widgets/one/widget.json",
        &widget(r#"{ "text": "Hello" }"#),
    );
    preview.until(clean);

    // A link out of the folder is a mistake, and nothing behind it is drawn.
    let link = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(root.join(r"widgets\one\files"))
        .arg(preview.folder.join("outside"))
        .output();
    assert!(link.expect("made").status.success());
    let now = preview.until(|now| now["findings"][0]["level"] == "error");
    assert!(!now.to_string().contains(SECRET));
    // The newest drawing there is, once nothing more is read. Where the page of the pictures isn't built there is none.
    let now: Value = serde_json::from_str(&preview.get("/now?after=0").1).expect("JSON");
    let (status, page) = preview.get(&format!("/draw/{}/0", now["drawn"]));
    assert_eq!(status, if now["drawn"] == 0 { 404 } else { 200 });
    assert!(!page.contains(SECRET));
}
