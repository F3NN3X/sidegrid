//! The coding agents from the switch to an answer, with a user's folder made for the test and what an agent says made up. Nothing here
//! comes near the agents of this PC: the server gets its folder from the test, and one that gets none reads and writes nothing.
mod support;

use serde_json::{Value, json};
use sidegrid_agent::{Agent, home, wrap};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use support::{PATIENCE, Page, Server, code, command, told};

/// What is only said to an agent, and may be nowhere.
const PRIVATE: [&str; 4] = [
    "water-the-roses",
    "somebody's prompt",
    "secret-folder",
    "session-of-somebody",
];

/// As somebody has it who used 1.x, with a line of their own.
const CLAUDE: &str = r#"{
  "model": "opus",
  "hooks": {
    "Stop": [
      { "hooks": [{ "type": "command", "command": "\"C:/old/sidegrid-agent.exe\" hook claude", "timeout": 5 }] }
    ]
  },
  "statusLine": { "type": "command", "command": "echo mine" }
}
"#;

/// The program that an agent starts. It is built with everything else, somewhere above this one.
fn hook() -> PathBuf {
    let own = std::env::current_exe().expect("this program");
    let mut all = own
        .ancestors()
        .map(|folder| folder.join("sidegrid-hook.exe"));
    let found = all.find(|path| path.is_file());
    found.expect("the program, which `cargo build --workspace` builds")
}

struct Pc {
    home: PathBuf,
    server: Server,
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.home);
    }
}

impl Pc {
    /// `is_given`: the server is told of the folder. Without that it is only this user's own, as Windows says it.
    fn start(name: &str, is_given: bool) -> Self {
        let of = |what: &str| format!("sidegrid-agents-{name}-{what}-{}", std::process::id());
        let (home, root) = (
            std::env::temp_dir().join(of("home")),
            std::env::temp_dir().join(of("data")),
        );
        for folder in [&home, &root] {
            let _ = fs::remove_dir_all(folder);
        }
        fs::create_dir_all(home.join(".claude")).expect("made");
        fs::create_dir_all(home.join(".codex")).expect("made");
        fs::write(home.join(".claude/settings.json"), CLAUDE).expect("written");
        let mut command = command(&root);
        command
            .env("SIDEGRID_SOURCES", "agents")
            .env("SIDEGRID_HOOK_PROGRAM", hook())
            .env("USERPROFILE", &home)
            .env_remove(home::GIVEN);
        if is_given {
            command.env(home::GIVEN, &home);
        }
        let server = Server::by(root, command);
        Self { home, server }
    }

    fn file(&self, agent: Agent) -> PathBuf {
        match agent {
            Agent::Claude => self.home.join(".claude/settings.json"),
            Agent::Codex => self.home.join(".codex/hooks.json"),
        }
    }

    /// As somebody sees it who asks for the lines.
    fn view(&self) -> Value {
        self.look("/api/agents?lines=1")
    }

    fn look(&self, path: &str) -> Value {
        let all = self.server.as_app("GET", path, &[], b"");
        assert_eq!(all.status, 200);
        let all = told(&all);
        let as_it_is: Result<sidegrid_formats::types::WireAgents, _> =
            serde_json::from_value(all.clone());
        as_it_is.expect("as the schema has it");
        all
    }

    fn turn(&self, body: &Value) -> (u16, Value) {
        let body = body.to_string();
        let done = self
            .server
            .as_app("PUT", "/api/agents", &[], body.as_bytes());
        (done.status, told(&done))
    }

    fn switch_on(&self) -> Value {
        let seen = self.view()["seen"].clone();
        let on = self.turn(&json!({ "on": true, "seen": seen }));
        assert_eq!(on.0, 200, "{}", on.1);
        on.1
    }

    /// Starts what the settings of an agent have for an event, the way that agent does it.
    fn start_hook(&self, agent: Agent, said: &Value) -> Child {
        let settings = fs::read_to_string(self.file(agent)).expect("there");
        let settings: Value = serde_json::from_str(&settings).expect("JSON");
        let event = said["hook_event_name"].as_str().expect("a name");
        let groups = settings["hooks"][event].as_array().expect("a list");
        let hook = &groups.last().expect("one")["hooks"][0];
        let line = hook["command"].as_str().expect("a command");
        let mut command = match hook["args"].as_array() {
            Some(args) => {
                let mut command = Command::new(line);
                command.args(args.iter().filter_map(Value::as_str));
                command
            }
            None => {
                let mut command = Command::new("cmd");
                std::os::windows::process::CommandExt::raw_arg(
                    &mut command,
                    format!("/d /s /c \"{line}\""),
                );
                command
            }
        };
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("started");
        let mut stdin = child.stdin.take().expect("one");
        stdin.write_all(said.to_string().as_bytes()).expect("read");
        child
    }

    /// The same, until it ends. It never fails, and what it prints is what it says to the agent.
    fn hook(&self, agent: Agent, said: &Value) -> String {
        ended(self.start_hook(agent, said))
    }

    fn value(&self, name: &str, is: impl Fn(&Value) -> bool) -> Value {
        wait(name, || {
            let path = format!("/api/values/now?names={name}");
            let now = told(&self.server.as_app("GET", &path, &[], b""));
            let value = now["set"][name].clone();
            is(&value).then_some(value)
        })
    }

    /// Changes a document of the user as the studio does.
    fn change(&self, kind: &str, change: impl Fn(&mut Value)) {
        let path = format!("/api/files/{kind}");
        let now = self.server.as_app("GET", &path, &[], b"");
        let mut doc = told(&now);
        change(&mut doc);
        let from = match now.header("etag") {
            Some(tag) => ("If-Match", tag),
            None => ("If-None-Match", "*"),
        };
        let done = self
            .server
            .as_app("PUT", &path, &[from], doc.to_string().as_bytes());
        assert!(done.status < 300, "{}", String::from_utf8_lossy(&done.body));
    }

    fn answer(&self, key: &str, body: &Value) -> (u16, String) {
        let key = [("Authorization", key)];
        let said = self
            .server
            .ask("POST", "/api/answer", &key, body.to_string().as_bytes());
        let why = if said.status < 300 {
            String::new()
        } else {
            code(&said)
        };
        (said.status, why)
    }

    fn answers(&self) -> Vec<Value> {
        self.view()["answers"].as_array().expect("a list").clone()
    }
}

fn wait<T>(what: &str, look: impl Fn() -> Option<T>) -> T {
    let began = Instant::now();
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(began.elapsed() < PATIENCE, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn ended(child: Child) -> String {
    let out = child.wait_with_output().expect("ended");
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stderr), "");
    String::from_utf8(out.stdout).expect("text")
}

fn said(event: &str) -> Value {
    json!({
        "hook_event_name": event, "session_id": PRIVATE[3], "cwd": format!("C:/{}/garden", PRIVATE[2]),
        "prompt": PRIVATE[1], "tool_name": "Bash", "tool_input": { "command": PRIVATE[0] },
    })
}

/// Everything that is in a folder, as one text for each file.
fn all_files(folder: &Path, all: &mut Vec<(PathBuf, Vec<u8>)>) {
    for entry in fs::read_dir(folder).expect("there").flatten() {
        let path = entry.path();
        if path.is_dir() {
            all_files(&path, all);
        } else {
            let bytes = fs::read(&path).unwrap_or_default();
            all.push((path, bytes));
        }
    }
}

fn is_nowhere(folder: &Path) {
    let mut all = Vec::new();
    all_files(folder, &mut all);
    assert!(all.len() > 3);
    for (path, bytes) in all {
        for private in PRIVATE {
            let is_in = bytes
                .windows(private.len())
                .any(|w| w == private.as_bytes());
            assert!(!is_in, "{private} is in {}", path.display());
        }
    }
}

#[test]
fn without_a_folder_from_the_test_nothing_is_read_or_written() {
    let pc = Pc::start("none", false);
    let live = pc.home.join(".claude/sessions");
    fs::create_dir_all(&live).expect("made");
    let one =
        json!({ "pid": std::process::id(), "sessionId": "s", "cwd": "C:/x", "status": "busy" });
    fs::write(live.join("1.json"), one.to_string()).expect("written");
    let view = pc.view();
    for file in view["files"].as_array().expect("a list") {
        assert_eq!((&file["state"], file.get("file")), (&json!("closed"), None));
        assert_eq!(file["lines"], json!([]));
    }
    let on = pc.turn(&json!({ "on": true, "seen": view["seen"] }));
    assert_eq!(on.0, 409, "{}", on.1);
    // Also when it was written down that it is on, as after a data folder was copied.
    let root = pc.server.root.clone();
    let off = Command::new(env!("CARGO_BIN_EXE_sidegrid-server"))
        .arg("--forget-agents")
        .env("SIDEGRID_DATA_DIR", &root)
        .env("USERPROFILE", &pc.home)
        .env_remove(home::GIVEN)
        .output()
        .expect("ran");
    assert_eq!(off.status.code(), Some(2));
    let mut page = Page::with(&pc.server, &pc.server.token, "names=agents.sessions");
    page.until("\"agents\":{\"state\":\"ok\"")
        .expect("it reads");
    pc.value("agents.sessions", Value::is_null);
    assert_eq!(
        fs::read_to_string(pc.file(Agent::Claude)).expect("there"),
        CLAUDE
    );
    assert!(!pc.file(Agent::Codex).exists());
}

#[test]
fn what_is_shown_is_written_and_comes_out_again() {
    let pc = Pc::start("switch", true);
    assert_eq!(
        pc.look("/api/agents").get("files"),
        None,
        "nothing of the agents is read"
    );
    let view = pc.view();
    assert_eq!(view["on"], false);
    let states = |view: &Value| -> Vec<String> {
        let files = view["files"].as_array().expect("a list").iter();
        files
            .map(|f| f["state"].as_str().expect("a word").into())
            .collect()
    };
    assert_eq!(states(&view), ["without", "without"]);
    for seen in [Value::Null, "something else".into()] {
        let on = pc.turn(&json!({ "on": true, "seen": seen }));
        assert!(on.0 == 409 || on.0 == 400, "{}", on.1);
    }
    assert_eq!(
        fs::read_to_string(pc.file(Agent::Claude)).expect("there"),
        CLAUDE
    );
    // A switch-on that fails leaves it off.
    let key = pc.server.root.join("state/agents.key");
    fs::create_dir_all(&key).expect("made");
    let on = pc.turn(&json!({ "on": true, "seen": view["seen"] }));
    assert_eq!((on.0, pc.look("/api/agents")["on"] == false), (409, true));
    fs::remove_dir(&key).expect("removed");
    let on = pc.switch_on();
    assert_eq!(states(&on), ["with", "with"], "{on}");
    let written = fs::read_to_string(pc.file(Agent::Claude)).expect("there");
    for line in on["files"][0]["lines"].as_array().expect("a list") {
        let text = line["text"].as_str().expect("a text");
        assert!(written.contains(text), "{text}");
    }
    assert!(written.contains("C:/old/sidegrid-agent.exe"), "1.x's stays");
    let copies = pc.server.root.join("agents-before");
    let copy = fs::read_dir(copies).expect("there").next().expect("one");
    let copy = fs::read_to_string(copy.expect("one").path()).expect("read");
    assert_eq!(copy, CLAUDE);

    pc.hook(Agent::Claude, &said("PreToolUse"));
    pc.hook(Agent::Codex, &said("UserPromptSubmit"));
    let rows = pc.value("agents.sessions", |rows| {
        // Both have the same id here, so it is one row, and the last one says how it is.
        rows[0]["name"] == "garden"
    });
    assert_eq!(rows[0]["state"], "working");
    is_nowhere(&pc.server.root);
    let values = pc.server.as_app("GET", "/api/values/now", &[], b"");
    let values = String::from_utf8_lossy(&values.body).into_owned();
    assert!(!PRIVATE.iter().any(|private| values.contains(private)));

    let off = pc.turn(&json!({ "on": false }));
    assert_eq!((off.0, &off.1["on"]), (200, &json!(false)));
    assert_eq!(states(&off.1), ["without", "without"]);
    assert_eq!(
        fs::read_to_string(pc.file(Agent::Claude)).expect("there"),
        CLAUDE
    );
    assert!(!pc.file(Agent::Codex).exists(), "it wasn't there before");
    assert!(!pc.server.root.join("state/agents.key").exists());
    pc.value("agents.sessions", Value::is_null);

    // The way it goes when Sidegrid is taken off the PC, with the server gone or not.
    pc.switch_on();
    let gone = Command::new(env!("CARGO_BIN_EXE_sidegrid-server"))
        .arg("--forget-agents")
        .env("SIDEGRID_DATA_DIR", &pc.server.root)
        .env(home::GIVEN, &pc.home)
        .output()
        .expect("ran");
    assert_eq!(gone.status.code(), Some(0));
    assert_eq!(
        fs::read_to_string(pc.file(Agent::Claude)).expect("there"),
        CLAUDE
    );
    assert!(!pc.file(Agent::Codex).exists());
}

/// 1.x is switched on after us, and wraps our line below the prompt. Another Sidegrid 2 has lines of its own in the same files.
#[test]
fn what_others_have_of_ours_or_beside_it_is_said_and_stays() {
    let pc = Pc::start("beside", true);
    pc.switch_on();
    let file = pc.file(Agent::Claude);
    let read =
        || -> Value { serde_json::from_slice(&fs::read(&file).expect("there")).expect("JSON") };
    let mut settings = read();
    let ours = settings["statusLine"]["command"]
        .as_str()
        .expect("one")
        .to_string();
    let wrapped = format!(
        "\"C:/old/sidegrid-agent.exe\" statusline --wrap={}",
        wrap::wrap(&ours)
    );
    settings["statusLine"]["command"] = wrapped.clone().into();
    fs::write(&file, settings.to_string()).expect("written");
    let off = pc.turn(&json!({ "on": false })).1;
    assert_eq!(off["files"][0]["state"], "other");
    let say = off["files"][0]["say"].as_str().expect("a sentence");
    assert!(say.contains("Sidegrid 1 first"), "{say}");
    let left = read();
    assert_eq!(left["statusLine"]["command"], wrapped);
    assert_eq!(left["hooks"]["PreToolUse"], Value::Null, "the rest is out");
    // Switched off in 1.x, which gives back what it had wrapped.
    settings["statusLine"]["command"] = ours.into();
    fs::write(&file, settings.to_string()).expect("written");
    pc.turn(&json!({ "on": false }));
    assert_eq!(read(), serde_json::from_str::<Value>(CLAUDE).expect("JSON"));

    pc.switch_on();
    let root = std::env::temp_dir().join(format!("sidegrid-agents-second-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let mut command = command(&root);
    command
        .env("SIDEGRID_SOURCES", "agents")
        .env("SIDEGRID_HOOK_PROGRAM", hook())
        .env(home::GIVEN, &pc.home);
    let second = Pc {
        home: pc.home.clone(),
        server: Server::by(root, command),
    };
    let view = second.view();
    assert_eq!(view["files"][1]["state"], "without", "{view}");
    second.switch_on();
    assert_eq!(
        pc.view()["files"][1]["state"],
        "with",
        "the first has its own"
    );
    pc.turn(&json!({ "on": false }));
    assert_eq!(second.view()["files"][1]["state"], "with");
    second.turn(&json!({ "on": false }));
    assert!(!pc.file(Agent::Codex).exists(), "a Sidegrid made it");
    let left = fs::read_to_string(&file).expect("there");
    assert!(!left.contains("sidegrid-hook"), "{left}");
}

#[test]
fn only_a_held_key_on_a_display_that_may_allows_something() {
    let pc = Pc::start("answer", true);
    pc.switch_on();
    let asks = said("PermissionRequest");
    let silent = |why: &str| {
        let began = Instant::now();
        assert_eq!(pc.hook(Agent::Claude, &asks), "", "{why}");
        assert!(began.elapsed() < Duration::from_millis(2500), "{why}");
    };
    silent("there is no display");
    let key = format!("Bearer {}", pc.server.pair("displays"));
    let page = || Page::with(&pc.server, &key, "names=&asks=1");
    let first = page();
    silent("the display may not");
    pc.change("displays", |doc| doc["displays"][0]["answer"] = true.into());
    silent("it is off in the settings");
    pc.change("settings", |doc| {
        doc["format"] = 1.into();
        doc["safety"]["agents"] = true.into();
    });
    drop(first);
    wait("its page is gone", || {
        let all = told(&pc.server.as_app("GET", "/api/displays", &[], b""));
        (all["displays"][0]["connections"] == 0).then_some(())
    });
    silent("no page of the display is open");
    let mut other = Page::with(&pc.server, &key, "names=");
    other.until("event: open").expect("open");
    silent("its page doesn't show them");
    drop(other);
    assert_eq!(pc.answers(), Vec::<Value>::new());

    let mut page = page();
    page.until("event: open").expect("open");
    let shown = |page: &mut Page| -> Value {
        let line = page.until("\"asks\":[{").expect("asked");
        let asks: Value = serde_json::from_str(line.trim_start_matches("data: ")).expect("JSON");
        asks["asks"][0].clone()
    };
    let waiting = pc.start_hook(Agent::Claude, &asks);
    let ask = shown(&mut page);
    let left = ask["left"].as_u64().expect("a number");
    assert!((20_000..=25_000).contains(&left), "{left}");
    assert_eq!(
        ask["fields"],
        json!([{ "name": "command", "text": PRIVATE[0] }])
    );
    assert_eq!(
        (&ask["project"], &ask["tool"]),
        (&json!("garden"), &json!("Bash"))
    );
    let body = |answer: &str, confirmed: bool| json!({ "id": ask["id"], "answer": answer, "confirmed": confirmed });
    let allow = body("allow", true);
    let app = pc.server.token.clone();
    assert_eq!(
        pc.answer(&app, &allow),
        (403, "not-yours".into()),
        "the app"
    );
    assert_eq!(pc.answer("Bearer 0", &allow).0, 401, "who isn't paired");
    let remote = format!("Bearer {}", pc.server.pair("remotes"));
    assert_eq!(pc.answer(&remote, &allow).0, 403, "a remote");
    let headers = [("Authorization", remote.as_str())];
    let state = pc.server.ask("GET", "/api/control", &headers, b"");
    let text = String::from_utf8_lossy(&state.body).into_owned();
    assert_eq!(told(&state)["agents"], 1, "only how many");
    let said = [
        PRIVATE[0],
        "garden",
        "Bash",
        ask["id"].as_str().expect("an id"),
    ];
    assert!(said.iter().all(|word| !text.contains(word)), "{text}");
    assert_eq!(pc.answer(&key, &body("allow", false)), (428, "hold".into()));
    let values = pc.server.as_app("GET", "/api/values/now", &[], b"");
    assert!(!String::from_utf8_lossy(&values.body).contains(PRIVATE[0]));
    assert_eq!(pc.answer(&key, &allow).0, 204);
    let decided: Value = serde_json::from_str(&ended(waiting)).expect("an answer");
    let decision = &decided["hookSpecificOutput"]["decision"];
    assert_eq!(decision, &json!({ "behavior": "allow" }));
    assert_eq!(pc.answer(&key, &allow), (409, "over".into()));
    page.until("\"asks\":[]").expect("it is over");

    // An agent that doesn't wait any more, and a display that goes away.
    let mut waiting = pc.start_hook(Agent::Claude, &asks);
    shown(&mut page);
    waiting.kill().expect("stopped");
    let _ = waiting.wait();
    page.until("\"asks\":[]").expect("it is over");
    let waiting = pc.start_hook(Agent::Codex, &asks);
    shown(&mut page);
    drop(page);
    assert_eq!(ended(waiting), "", "nobody can answer any more");
    let answers = wait("all are written down", || {
        let all = pc.answers();
        (all.len() == 3).then_some(all)
    });
    let of: Vec<_> = answers.iter().map(|one| one["answer"].clone()).collect();
    assert_eq!(of, ["none", "gone", "allow"]);
    assert_eq!(answers[2]["display"], "desk");
    is_nowhere(&pc.server.root);
}
