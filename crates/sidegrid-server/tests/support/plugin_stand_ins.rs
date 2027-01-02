//! In the place of the servers a plugin asks, on this PC, and the packages to ask them with.
#![allow(dead_code)]
use super::studio::Studio;
use serde_json::{Value, json};
use sidegrid_formats::{Helper, Kind, Setup, create, packed, unpack_in};
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// What a stand-in was asked.
#[derive(Clone, Debug)]
pub struct Asked {
    pub method: String,
    pub path: String,
    /// Everything that came, as text.
    pub all: String,
    /// The same behind the headers, as it came.
    pub body: Vec<u8>,
}

impl Asked {
    /// A header by its name in small letters.
    pub fn header(&self, name: &str) -> Option<&str> {
        let mut lines = self.all.lines().filter_map(|line| line.split_once(": "));
        lines
            .find(|(own, _)| own.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
    }
}

/// What it says: a status with more headers, and what is in it. None: it never says anything.
pub type Reply = Option<(String, Vec<u8>)>;

pub fn yes(body: &Value) -> Reply {
    Some(("200 OK".into(), body.to_string().into_bytes()))
}

pub fn no(status: &str) -> Reply {
    Some((status.into(), Vec::new()))
}

pub struct StandIn {
    pub at: SocketAddr,
    asked: Mutex<Vec<Asked>>,
}

impl StandIn {
    pub fn start(answer: impl Fn(&Asked) -> Reply + Send + Sync + 'static) -> Arc<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let own = Arc::new(Self {
            at: listener.local_addr().expect("its address"),
            asked: Mutex::default(),
        });
        let (kept, answer) = (Arc::clone(&own), Arc::new(answer));
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (own, answer) = (Arc::clone(&kept), Arc::clone(&answer));
                std::thread::spawn(move || own.answer(stream, &*answer));
            }
        });
        own
    }

    pub fn url(&self) -> String {
        format!("http://{}", self.at)
    }

    pub fn asked(&self) -> Vec<Asked> {
        self.asked.lock().expect("kept").clone()
    }

    pub fn count(&self, part: &str) -> usize {
        let asked = self.asked();
        asked.iter().filter(|a| a.path.contains(part)).count()
    }

    fn answer(&self, mut stream: TcpStream, answer: &dyn Fn(&Asked) -> Reply) {
        let (all, body) = whole(&mut stream);
        let mut words = all.split(' ').map(str::to_string);
        let asked = Asked {
            method: words.next().unwrap_or_default(),
            path: words.next().unwrap_or_default(),
            all,
            body,
        };
        self.asked.lock().expect("kept").push(asked.clone());
        let Some((status, body)) = answer(&asked) else {
            // Until whoever asked has had enough.
            let _ = stream.read(&mut [0]);
            return;
        };
        // One that says a length of its own can break off.
        let length = match status.contains("Content-Length") {
            true => String::new(),
            false => format!("\r\nContent-Length: {}", body.len()),
        };
        let head = format!("HTTP/1.1 {status}{length}\r\nConnection: close");
        let _ = stream.write_all(format!("{head}\r\n\r\n").as_bytes());
        let _ = stream.write_all(&body);
    }
}

/// All of what was asked, with what came along.
pub(crate) fn whole(stream: &mut TcpStream) -> (String, Vec<u8>) {
    let (mut all, mut buffer) = (Vec::new(), [0u8; 4096]);
    loop {
        let read = stream.read(&mut buffer).unwrap_or(0);
        all.extend_from_slice(&buffer[..read]);
        let head = all.windows(4).position(|part| part == b"\r\n\r\n");
        let body = head.map(|at| &all[at + 4..]);
        let length = |head: &str| {
            let head = head.to_ascii_lowercase();
            let (_, after) = head.split_once("content-length: ")?;
            after.lines().next()?.parse::<usize>().ok()
        };
        let is_whole = body.is_some_and(|body| {
            let head = String::from_utf8_lossy(&all[..all.len() - body.len()]);
            body.len() >= length(&head).unwrap_or(0)
        });
        if read == 0 || is_whole {
            let text = String::from_utf8_lossy(&all).to_string();
            return (text, body.unwrap_or_default().to_vec());
        }
    }
}

/// A folder beside the server's, where packages are made. It goes with the test, and so do the containers of the packages.
pub struct Made {
    pub folder: PathBuf,
    containers: Mutex<Vec<String>>,
}

impl Made {
    pub fn new(name: &str) -> Self {
        let folder = format!("sidegrid-plugins-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("made");
        Self {
            folder,
            containers: Mutex::default(),
        }
    }

    /// A package with this plugin and nothing else, as its file. `author`: who it says made it.
    pub fn package(
        &self,
        id: &str,
        author: &str,
        version: &str,
        brings: (&Value, &str),
    ) -> Vec<u8> {
        let folder = self.folder.join(id);
        let _ = fs::remove_dir_all(&folder);
        create(Kind::Plugin, id, &self.folder).expect("a package");
        for own in ["widgets", "screens", "dev"] {
            let _ = fs::remove_dir_all(folder.join(own));
        }
        let manifest = folder.join("sidegrid.json");
        let text = fs::read(&manifest).expect("read");
        let mut doc: Value = serde_json::from_slice(&text).expect("JSON");
        doc["author"] = author.into();
        doc["version"] = version.into();
        let is_new = |one: &Value| {
            one.get("speaks").is_some() || one["auth"]["session"]["cookie"].is_array()
        };
        let connections = brings.0["connections"].as_array();
        let speaks = connections.is_some_and(|all| all.iter().any(is_new));
        let asks = brings.0["asks"].as_object();
        let is_earlier = asks.is_some_and(|all| all.values().any(|a| a.get("earlier").is_some()));
        if speaks || is_earlier || brings.0.get("live").is_some() {
            let least = sidegrid_formats::VERSION.split('-').next();
            doc["needs"] = json!({ "sidegrid": least });
        }
        fs::write(manifest, doc.to_string()).expect("written");
        fs::write(folder.join("plugin/plugin.json"), brings.0.to_string()).expect("written");
        fs::write(folder.join("plugin/plugin.js"), brings.1).expect("written");
        file_of(&folder)
    }

    /// Has the container of a package on this server's folder go with the test.
    pub fn clears(&self, root: &Path, id: &str) {
        let name = sidegrid_server::plugins::container(root, id);
        self.containers.lock().expect("kept").push(name);
    }
}

impl Drop for Made {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
        for name in self.containers.lock().expect("kept").iter() {
            // The server ended a moment ago, and its helpers with it.
            for _ in 0..50 {
                if sidegrid_scripts::remove_container(name).is_ok() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
    }
}

/// Writes a change into a JSON file.
pub fn change(file: &Path, change: impl FnOnce(&mut Value)) {
    let mut doc = serde_json::from_slice(&fs::read(file).expect("read")).expect("JSON");
    change(&mut doc);
    fs::write(file, doc.to_string()).expect("written");
}

/// A folder as the file of its package.
pub fn file_of(folder: &Path) -> Vec<u8> {
    let setup = Setup::new(Helper::new("", "", [""; 0])).answers(false);
    match packed(folder, &setup) {
        Ok(file) => file,
        Err(sidegrid_formats::Refused::Cannot(why)) => panic!("{why}"),
        Err(sidegrid_formats::Refused::Mistakes(report)) => {
            let all = report
                .findings
                .iter()
                .map(|f| format!("{}: {}", f.at, f.problem));
            panic!("{}", all.collect::<Vec<_>>().join("\n"))
        }
    }
}

/// Installs it from its folder, since nobody signed it, as somebody who says yes to all of it. Gives what was asked.
pub fn install(studio: &Studio, made: &Made, file: &[u8]) -> Value {
    let package = unpack_in(file, &made.folder).expect("a package");
    let folder = json!({ "folder": package.path() });
    let (status, offer) = studio.ask("POST", "/api/package-folder", &folder);
    assert_eq!(status, 201, "{offer}");
    made.clears(&studio.server.root, offer["id"].as_str().expect("an id"));
    let path = format!(
        "/api/package-offers/{}",
        offer["offer"].as_str().expect("a name")
    );
    let (status, said) = studio.ask("POST", &path, &json!({ "yes": true }));
    assert_eq!(status, 204, "{said}");
    offer
}

/// A plugin with one kind of connection at the user's own address, signed in to with a key.
pub fn plugin(asks: Value, mut values: Value) -> Value {
    for (name, value) in values.as_object_mut().expect("values") {
        value["label"] = name.as_str().into();
    }
    json!({
        "format": 1,
        "connections": [{ "id": "box", "title": "Box", "address": "yours", "example": "http://192.168.1.2:80", "auth": { "headers": { "X-Key": "{key}" } },
            "fields": [{ "type": "secret", "id": "key", "title": "Key", "required": true },
                { "type": "text", "id": "folder", "title": "Folder", "default": "main" }] }],
        "asks": asks, "values": values
    })
}
