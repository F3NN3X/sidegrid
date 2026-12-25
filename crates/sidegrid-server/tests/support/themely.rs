//! The made-up Themely of `tools/themely`, and somebody between it and the server who can spoil what it says. All of it is on this PC.
#![allow(dead_code)]
use super::plugin_stand_ins::{Reply, StandIn, no};
use super::support::PATIENCE;
use serde_json::Value;
use sidegrid_server::client::{self, ask};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

/// In the environment of the server: the root key it believes.
pub const ROOT: &str = "SIDEGRID_TEST_ROOT";

/// What is done to an answer: its path as it was asked for, and what Themely said. None: nobody answers.
type Spoils = Arc<dyn Fn(&str, &Themely, client::Reply) -> Reply + Send + Sync>;

pub struct Themely {
    child: Mutex<Child>,
    port: u16,
    pub root: String,
    spoils: Mutex<Option<Spoils>>,
}

impl Drop for Themely {
    fn drop(&mut self) {
        let child = self.child.get_mut().expect("kept");
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// An answer as it goes on, with the headers that count.
pub fn whole(said: &client::Reply) -> Reply {
    let mut head = said.status.to_string() + " So";
    for (name, value) in &said.headers {
        if !matches!(name.as_str(), "content-length" | "connection") {
            head += &format!("\r\n{name}: {value}");
        }
    }
    Some((head, said.body.clone()))
}

impl Themely {
    /// With these packages. What the server asks goes by the stand-in.
    pub fn start(folders: &[PathBuf]) -> (Arc<Self>, Arc<StandIn>) {
        let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        // Cargo builds the examples of the workspace somewhere above its tests. When it didn't, the made-up one builds what it needs.
        let own = std::env::current_exe().expect("this program");
        let mut all = own
            .ancestors()
            .map(|folder| folder.join("examples/looked_at.exe"));
        let program = all.find(|path| path.is_file());
        let mut command = Command::new("node");
        command.arg("tools/themely/themely.mjs").args(folders);
        if let Some(program) = program {
            command.arg("--program").arg(program);
        }
        let mut child = command
            .current_dir(top)
            .stdout(Stdio::piped())
            .spawn()
            .expect("node");
        let mut line = String::new();
        let out = child.stdout.take().expect("its output");
        BufReader::new(out).read_line(&mut line).expect("a line");
        let ready: Value = serde_json::from_str(&line).expect("it is ready");
        let themely = Arc::new(Self {
            child: Mutex::new(child),
            port: ready["port"].as_u64().expect("a port") as u16,
            root: ready["root"].as_str().expect("a key").into(),
            spoils: Mutex::default(),
        });
        // Not one of its own: it goes with the test, and the listener stays.
        let own = Arc::downgrade(&themely);
        let between = StandIn::start(move |asked| {
            let own = own.upgrade()?;
            let along = ["if-none-match", "authorization", "content-type"];
            let along = along.map(|name| Some((name, asked.header(name)?)));
            let along: Vec<_> = along.into_iter().flatten().collect();
            let (_, sent) = asked.all.split_once("\r\n\r\n").unwrap_or_default();
            let (method, path) = (&asked.method, &asked.path);
            let said = ask(own.port, method, path, &along, sent.as_bytes(), PATIENCE);
            // It is away.
            let Ok(said) = said else {
                return no("500 Nobody");
            };
            // Not under its lock: one answer that is held back holds up no other.
            let spoils = own.spoils.lock().expect("kept").clone();
            match spoils {
                Some(spoils) => spoils(&asked.path, &own, said),
                None => whole(&said),
            }
        });
        (themely, between)
    }

    pub fn get(&self, path: &str) -> client::Reply {
        ask(self.port, "GET", path, &[], b"", PATIENCE).expect("it is there")
    }

    pub fn press(&self, button: &str, id: &str) {
        let path = format!("/made-up/{button}?of={id}");
        let said = ask(self.port, "POST", &path, &[], b"", PATIENCE).expect("its buttons work");
        assert_eq!(said.status, 200, "{button}");
    }

    /// From here on each answer goes through this.
    pub fn spoil(
        &self,
        spoils: impl Fn(&str, &Self, client::Reply) -> Reply + Send + Sync + 'static,
    ) {
        *self.spoils.lock().expect("kept") = Some(Arc::new(spoils));
    }

    pub fn is_right_again(&self) {
        *self.spoils.lock().expect("kept") = None;
    }
}
