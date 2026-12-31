//! The studio, for a test: a server that asks a stand-in, and all that it ever answered.
#![allow(dead_code)]
use super::support::{PATIENCE, Server, own_folder, told};
use serde_json::Value;
use sidegrid_formats::types::{WireConnections, WireTried};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const STAND_IN: &str = "SIDEGRID_TEST_STAND_IN";

/// The program that runs the plugins' scripts. It is built with everything else, somewhere above this program.
fn helper() -> PathBuf {
    let own = std::env::current_exe().expect("this program");
    let name = format!("sidegrid-script-helper{}", std::env::consts::EXE_SUFFIX);
    let mut all = own.ancestors().map(|folder| folder.join(&name));
    let found = all.find(|path| path.is_file());
    found.expect("the helper, which `cargo build --workspace` builds")
}

/// The studio, with all it was ever told.
pub struct Studio {
    pub server: Server,
    pub heard: Mutex<Vec<u8>>,
}

impl Studio {
    /// The test program itself is the server then: see `the_server_with_a_stand_in` in all.rs.
    pub fn start(name: &str, stand_in: SocketAddr, sources: &str) -> Self {
        Self::with(name, stand_in, sources, &[])
    }

    /// The same, with more in its environment.
    pub fn with(name: &str, stand_in: SocketAddr, sources: &str, more: &[(&str, &str)]) -> Self {
        let root = own_folder(name);
        let _ = std::fs::remove_dir_all(&root);
        let command = Self::command(&root, stand_in, sources, more);
        Self {
            server: Server::by(root, command),
            heard: Mutex::default(),
        }
    }

    /// Starts the server again on the same folder.
    pub fn restart(&mut self, stand_in: SocketAddr, sources: &str, more: &[(&str, &str)]) {
        self.stops();
        self.starts(stand_in, sources, more);
    }

    /// Starts it once it has ended.
    pub fn starts(&mut self, stand_in: SocketAddr, sources: &str, more: &[(&str, &str)]) {
        let _ = self.server.child.wait();
        let root = self.server.root.clone();
        let command = Self::command(&root, stand_in, sources, more);
        // Its folder goes with the new one.
        std::mem::forget(std::mem::replace(
            &mut self.server,
            Server::by(root, command),
        ));
    }

    fn command(root: &Path, stand_in: SocketAddr, sources: &str, more: &[(&str, &str)]) -> Command {
        let mut command = Command::new(std::env::current_exe().expect("this program"));
        command
            .args(["--exact", "the_server_with_a_stand_in", "--nocapture"])
            .env(STAND_IN, stand_in.to_string())
            .env("SIDEGRID_DATA_DIR", root)
            .env("SIDEGRID_PORT", "0")
            .env("SIDEGRID_SOURCES", sources)
            .env_remove("SIDEGRID_TOUCH")
            .env_remove("SIDEGRID_RUST_PANEL_FILE")
            .env("SIDEGRID_SCRIPT_HELPER", helper())
            .envs(more.iter().copied())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        command
    }

    pub fn ask(&self, method: &str, path: &str, body: &Value) -> (u16, Value) {
        let body = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        let reply = self.server.as_app(method, path, &[], body.as_bytes());
        self.heard.lock().expect("kept").extend(&reply.body);
        let said = if reply.body.is_empty() {
            Value::Null
        } else {
            told(&reply)
        };
        (reply.status, said)
    }

    pub fn get(&self, path: &str) -> Value {
        let (status, said) = self.ask("GET", path, &Value::Null);
        assert_eq!(status, 200, "{path}: {said}");
        said
    }

    pub fn add(&self, connection: &Value) -> String {
        let (status, said) = self.ask("POST", "/api/connections", connection);
        assert_eq!(status, 201, "{said}");
        said["id"].as_str().expect("an id").to_string()
    }

    pub fn attempt(&self, connection: &Value) -> (bool, String) {
        let (status, said) = self.ask("POST", "/api/connection-try", connection);
        assert_eq!(status, 200, "{said}");
        let WireTried { ok, say, .. } = serde_json::from_value(said).expect("as the schema has it");
        (ok, say)
    }

    /// Asks until the connection is doing this, and gives what it says.
    pub fn until(&self, id: &str, state: &str) -> String {
        self.wait(&format!("{id} is {state}"), || {
            let all = self.get("/api/connections");
            let _: WireConnections = serde_json::from_value(all.clone()).expect("as the schema");
            let mut all = all["connections"].as_array().expect("a list").iter();
            let own = all.find(|c| c["id"] == id)?;
            (own["state"] == state).then(|| own["say"].as_str().unwrap_or_default().to_string())
        })
    }

    pub fn value(&self, name: &str, is: &dyn Fn(&Value) -> bool) {
        self.wait(name, || {
            let now = self.get(&format!("/api/values/now?names={name}"));
            is(&now["set"][name]).then_some(())
        });
    }

    /// Ends the server as the app does, so its helpers leave nothing here. How long that took.
    pub fn stops(&self) -> Duration {
        let began = Instant::now();
        assert_eq!(self.ask("POST", "/api/stop", &Value::Null).0, 202);
        self.wait("it ends", || {
            let run = self.server.root.join("state/run.json");
            (!run.exists()).then_some(())
        });
        began.elapsed()
    }

    /// How often the server's logs have this.
    pub fn log(&self, part: &str) -> usize {
        let logs = std::fs::read_dir(self.server.root.join("logs")).expect("logs");
        let all = logs.map(|l| std::fs::read_to_string(l.expect("one").path()).unwrap_or_default());
        all.collect::<String>().matches(part).count()
    }

    pub fn wait<T>(&self, what: &str, look: impl Fn() -> Option<T>) -> T {
        let began = Instant::now();
        loop {
            if let Some(found) = look() {
                return found;
            }
            if began.elapsed() >= PATIENCE {
                let logs = std::fs::read_dir(self.server.root.join("logs"));
                let logs = logs.into_iter().flatten().flatten();
                let logs = logs.filter_map(|log| std::fs::read_to_string(log.path()).ok());
                panic!("{what}\n{}", logs.collect::<String>());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// Every file below a folder that has one of these in it.
pub fn with(folder: &Path, keys: &[&str], found: &mut Vec<String>) -> usize {
    let mut looked = 0;
    for entry in std::fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            looked += with(&path, keys, found);
            continue;
        }
        // SQLite holds its files, and lets them be read. One that went in between has nothing in it.
        let bytes = std::fs::read(&path).unwrap_or_default();
        looked += 1;
        let name = path.display();
        found.extend(which(&bytes, keys).map(|key| format!("{key} is in {name}")));
    }
    looked
}

pub fn which<'a>(bytes: &[u8], keys: &'a [&str]) -> impl Iterator<Item = &'a str> {
    let is_in = |key: &&&str| bytes.windows(key.len()).any(|part| part == key.as_bytes());
    let found: Vec<_> = keys.iter().filter(is_in).copied().collect();
    found.into_iter()
}
