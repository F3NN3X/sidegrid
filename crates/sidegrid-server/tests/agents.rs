//! The coding agents from the switch to an answer, with a user's folder made for the test and what an agent says made up. Nothing here
//! comes near the agents of this PC: the server gets its folder from the test, and one that gets none reads and writes nothing.
use crate::support;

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

/// Settings as InfoPanel Studio 1.4.0-beta.9 left them, made by hand from how it writes them, and the same as they were before it.
/// Somebody's own lines are in them, one with a program that is nearly called as that of 1.x.
const OF_1X: [(Agent, &str, &str); 2] = [
    (
        Agent::Claude,
        include_str!("fixtures/agents/claude-beta9.json"),
        include_str!("fixtures/agents/claude-own.json"),
    ),
    (
        Agent::Codex,
        include_str!("fixtures/agents/codex-beta9.json"),
        include_str!("fixtures/agents/codex-own.json"),
    ),
];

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

    /// Puts what 1.x left in the place of what is there, with these ends of lines.
    fn has_1x(&self, end: &str) {
        for (agent, beta9, _) in OF_1X {
            fs::write(self.file(agent), beta9.replace('\n', end)).expect("written");
        }
    }

    fn text(&self, agent: Agent) -> String {
        fs::read_to_string(self.file(agent)).expect("there")
    }

    fn take_over(&self) -> Value {
        let seen = self.view()["seen"].clone();
        let on = self.turn(&json!({ "on": true, "seen": seen, "instead": true }));
        assert_eq!(on.0, 200, "{}", on.1);
        on.1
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
    // What a beta before kept there of Claude's limits is in nobody's way.
    let kept = pc.server.root.join("state/agents.json");
    let limits = fs::read_to_string(&kept).expect("there");
    let limits = limits.replacen('{', "{ \"limits\": true,", 1);
    fs::write(&kept, limits).expect("written");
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

/// 1.x is switched on after us, and wraps our line below the prompt. Another Sidegrid has lines of its own in the same files.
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
    assert!(say.contains("InfoPanel Studio first"), "{say}");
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

/// Who may do what with a file, as Windows says it.
fn rights(file: &Path, more: &[&str]) -> String {
    let said = Command::new("icacls").arg(file).args(more).output();
    let said = said.expect("ran");
    assert!(said.status.success());
    String::from_utf8_lossy(&said.stdout).into_owned()
}

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).expect("JSON")
}

#[test]
fn taken_over_from_1x_and_given_back_to_the_byte() {
    for (name, end) in [("over", "\n"), ("over-crlf", "\r\n")] {
        let pc = Pc::start(name, true);
        // The settings are really in another folder of the user, as somebody has it who keeps them all together.
        let (link, dotfiles) = (pc.home.join(".claude"), pc.home.join("dotfiles"));
        fs::rename(&link, &dotfiles).expect("moved");
        let mut make = Command::new("cmd");
        make.args(["/c", "mklink", "/J"]).arg(&link).arg(&dotfiles);
        assert!(make.output().expect("ran").status.success());
        pc.has_1x(end);
        rights(&pc.file(Agent::Claude), &["/grant", "*S-1-1-0:(R)"]);
        let rights_before = rights(&pc.file(Agent::Claude), &[]);

        let view = pc.view();
        for (i, (agent, beta9, _)) in OF_1X.into_iter().enumerate() {
            let old = &view["files"][i]["old"];
            let goes = old["goes"].as_array().expect("a list");
            assert_eq!(goes.len(), [13, 10][i], "{old}");
            for line in goes {
                let text = line["text"].as_str().expect("a text");
                assert!(beta9.replace('\n', end).contains(text), "{text}");
                assert!(!text.contains("my-sidegrid-agent"));
            }
            assert_eq!(old["gone"], true, "its program was never there");
            assert_eq!(pc.text(agent), beta9.replace('\n', end), "only looked at");
        }
        let own = parsed(OF_1X[0].2)["statusLine"]["command"].clone();
        assert_eq!(view["files"][0]["old"]["own"], own);

        // Changed by somebody after it was shown, also in what is no matter to us.
        let changed = pc.text(Agent::Claude).replace("opus", "haiku");
        fs::write(pc.file(Agent::Claude), &changed).expect("written");
        let asked = json!({ "on": true, "seen": view["seen"], "instead": true });
        assert_eq!(pc.turn(&asked).0, 409);
        assert_eq!(pc.text(Agent::Claude), changed);
        assert_eq!(pc.text(Agent::Codex), OF_1X[1].1.replace('\n', end));
        pc.has_1x(end);

        let on = pc.take_over();
        for (i, (agent, beta9, _)) in OF_1X.into_iter().enumerate() {
            let (file, text) = (&on["files"][i], pc.text(agent));
            assert_eq!((&file["state"], file.get("old")), (&json!("with"), None));
            let comes = &view["files"][i]["old"]["comes"];
            for line in comes.as_array().expect("a list") {
                assert!(text.contains(line["text"].as_str().expect("a text")));
            }
            assert!(!text.contains("Sidegrid/sidegrid-agent.exe"), "{text}");
            let copy = &file["copy"];
            assert_eq!(copy["gone"], true, "there is nothing to go back to");
            let copy = copy["file"].as_str().expect("where the copy is");
            let copy = fs::read_to_string(copy).expect("read");
            assert_eq!(copy, beta9.replace('\n', end));
        }
        let line = parsed(&pc.text(Agent::Claude))["statusLine"].clone();
        assert_eq!(line["padding"], 1);
        let line = line["command"].as_str().expect("one");
        let wrapped = wrap::wrap(&own.to_string());
        assert!(line.ends_with(&format!("--wrap={wrapped}")), "{line}");

        let before = OF_1X.map(|(agent, ..)| pc.text(agent));
        pc.take_over();
        assert_eq!(OF_1X.map(|(agent, ..)| pc.text(agent)), before, "once more");
        let off = pc.turn(&json!({ "on": false })).1;
        assert!(off["files"][0]["copy"].is_object(), "it is still said");
        for (agent, _, own) in OF_1X {
            assert_eq!(pc.text(agent), own.replace('\n', end));
        }
        assert_eq!(rights(&pc.file(Agent::Claude), &[]), rights_before);
        // Fails when it is a folder by now.
        fs::read_link(&link).expect("still a link");
        fs::remove_dir(&link).expect("removed");
    }
}

/// 1.x made the line below the prompt, and the user set something beside its command. The clock was ahead when they pressed before.
#[test]
fn what_is_set_beside_the_line_of_1x_stays_and_so_does_the_newest_copy() {
    let pc = Pc::start("set", true);
    let its = r#""\"C:/old/sidegrid-agent.exe\" statusline --url=http://127.0.0.1:3922""#;
    let was = format!(
        "{{\n  \"statusLine\": {{\n    \"padding\": 3, \"command\": {its},\n    \"type\": \"command\",\n    \"refreshInterval\" : 9\n  }},\n  \"model\": \"opus\"\n}}\n"
    );
    let file = pc.file(Agent::Claude);
    fs::write(&file, &was).expect("written");
    let copies = pc.server.root.join("agents-before");
    fs::create_dir_all(&copies).expect("made");
    for n in 1..=5 {
        let name = format!("from-1x-claude-20990101-00000{n}-01.json");
        fs::write(copies.join(name), "{}").expect("written");
    }
    let on = pc.take_over();
    let copy = on["files"][0]["copy"]["file"].as_str().expect("a copy");
    assert_eq!(fs::read_to_string(copy).expect("still there"), was);
    assert_eq!(on["copies"], json!(copies));
    let now = pc.text(Agent::Claude);
    let ours = parsed(&now)["statusLine"]["command"].to_string();
    assert!(ours.contains("sidegrid-hook"), "{ours}");
    let head = was.replace(its, &ours);
    assert!(now.starts_with(head.trim_end_matches("\n}\n")), "{now}");
    let say = on["files"][0]["say"].as_str().expect("a sentence");
    assert!(say.contains("padding: 3, refreshInterval: 9"), "{say}");
    // Written anew, as after an update.
    fs::write(&file, now.replacen("\"timeout\": 5", "\"timeout\": 6", 1)).expect("written");
    assert_eq!(pc.view()["files"][0]["state"], "other");
    pc.switch_on();
    let anew = pc.text(Agent::Claude);
    assert!(anew.starts_with(head.trim_end_matches("\n}\n")), "{anew}");

    // A second name since then: it says which file, and what can be done.
    let second = pc.home.join("second.json");
    fs::hard_link(&file, &second).expect("made");
    let off = pc.turn(&json!({ "on": false })).1;
    let say = off["files"][0]["say"].as_str().expect("a sentence");
    assert!(
        say.contains("settings.json") && say.contains("manually remove entries"),
        "{say}"
    );
    assert_eq!(pc.text(Agent::Claude), anew);
    fs::remove_file(second).expect("removed");
    pc.turn(&json!({ "on": false }));
    assert_eq!(pc.text(Agent::Claude), "{\n  \"model\": \"opus\"\n}\n");
}

#[test]
fn taken_over_where_both_have_lines_or_another_sidegrid_did_it() {
    let pc = Pc::start("both", true);
    pc.has_1x("\n");
    let beside = pc.switch_on();
    assert_eq!(beside["files"][0]["state"], "with");
    let goes = &beside["files"][0]["old"]["goes"];
    assert_eq!(goes[12]["name"], "statusLine.command");
    assert!(
        pc.text(Agent::Claude)
            .contains("Sidegrid/sidegrid-agent.exe")
    );
    pc.take_over();
    // Switched on once more, 1.x has our line inside its own.
    let mut settings = parsed(&pc.text(Agent::Claude));
    let ours = settings["statusLine"]["command"].clone();
    let line = format!(
        "\"C:/old/sidegrid-agent.exe\" statusline --wrap={} --url=http://127.0.0.1:3922",
        wrap::wrap(ours.as_str().expect("one"))
    );
    settings["statusLine"]["command"] = line.into();
    let text = serde_json::to_string_pretty(&settings).expect("written");
    fs::write(pc.file(Agent::Claude), text).expect("written");
    assert_eq!(pc.take_over()["files"][0]["state"], "with");
    let now = parsed(&pc.text(Agent::Claude));
    assert_eq!(now["statusLine"]["command"], ours);

    // One has taken over, and another Sidegrid comes to the same files.
    let root = std::env::temp_dir().join(format!("sidegrid-agents-third-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let mut command = command(&root);
    command
        .env("SIDEGRID_SOURCES", "agents")
        .env("SIDEGRID_HOOK_PROGRAM", hook())
        .env(home::GIVEN, &pc.home);
    let next = Pc {
        home: pc.home.clone(),
        server: Server::by(root, command),
    };
    let codex = pc.text(Agent::Codex);
    let view = next.view();
    let mut files = view["files"].as_array().expect("a list").iter();
    assert!(files.all(|file| file.get("old").is_none()));
    next.take_over();
    let now = parsed(&pc.text(Agent::Claude));
    assert_eq!(now["statusLine"]["command"], ours, "the first one's stays");
    next.turn(&json!({ "on": false }));
    assert_eq!(pc.text(Agent::Codex), codex);
    pc.turn(&json!({ "on": false }));
    assert_eq!(pc.text(Agent::Codex), OF_1X[1].2);
    assert_eq!(parsed(&pc.text(Agent::Claude)), parsed(OF_1X[0].2));
}

#[test]
fn what_cant_be_read_or_only_looks_like_1x_stays() {
    let pc = Pc::start("stays", true);
    let broken = OF_1X[0].1.replacen("\n}", ",\n}", 1);
    fs::write(pc.file(Agent::Claude), &broken).expect("written");
    // Somebody made more of 1.x's line, and the file has a second name.
    let changed = OF_1X[1].1.replacen("3922\"", "3922 && bell\"", 1);
    fs::write(pc.file(Agent::Codex), &changed).expect("written");
    let second = pc.home.join("second.json");
    fs::hard_link(pc.file(Agent::Codex), &second).expect("made");
    let over = pc.take_over();
    for file in over["files"].as_array().expect("a list") {
        assert_eq!((&file["state"], file.get("old")), (&json!("closed"), None));
        assert!(file["say"].is_string());
    }
    assert_eq!(pc.text(Agent::Codex), changed);
    fs::remove_file(second).expect("removed");
    let codex = &pc.view()["files"][1];
    assert_eq!(codex["old"]["goes"].as_array().map(Vec::len), Some(9));
    let say = codex["say"].as_str().expect("a sentence");
    assert!(say.contains("looks like"), "{say}");
    pc.take_over();
    let left = pc.text(Agent::Codex);
    assert_eq!(left.matches("sidegrid-agent.exe").count(), 1, "{left}");
    assert!(left.contains("3922 && bell"));
    assert_eq!(pc.text(Agent::Claude), broken);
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
