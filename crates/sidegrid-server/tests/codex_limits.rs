//! Codex' limits asked for from Codex itself, with a stand-in where Codex would be: nothing is started before it is switched on, what is
//! started ends, and what the last session said stays when there is no answer.
#[path = "support/studio.rs"]
mod studio;
mod support;

use serde_json::{Value, json};
use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use studio::{STAND_IN, Studio};
use support::Page;

/// Not a test: the server itself, in a process that asks the stand-in instead of the internet. The tests start it.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    let _ = sidegrid_server::serve::run(None);
}

struct Home(PathBuf);

impl Home {
    /// A user's folder with a Codex that answers this, and the record of a session from long ago in which 80 % were used.
    fn new(name: &str, answer: &Value, stays: bool) -> Self {
        let folder = format!("sidegrid-codex-{name}-home-{}", std::process::id());
        let home = Self(std::env::temp_dir().join(folder));
        let _ = fs::remove_dir_all(&home.0);
        let own = std::env::current_exe().expect("this program");
        let mut all = own.ancestors().map(|at| at.join("examples/codex.exe"));
        let stand_in = all.find(|file| file.is_file());
        let stand_in = stand_in.expect("the stand-in, which `cargo build --examples` builds");
        fs::create_dir_all(home.beside("")).expect("made");
        fs::copy(stand_in, home.beside("codex.exe")).expect("copied");
        fs::write(home.beside("answer.json"), answer.to_string()).expect("written");
        if stays {
            fs::write(home.beside("stays"), "").expect("written");
        }
        let window =
            json!({ "used_percent": 80.0, "window_minutes": 10080, "resets_at": 4_070_908_800u64 });
        let line = json!({
            "timestamp": "2026-01-31T10:00:00.000Z", "type": "event_msg",
            "payload": { "type": "token_count", "info": null, "rate_limits": { "primary": window, "secondary": null } },
        });
        let day = home.0.join(".codex/sessions/2026/01/31");
        fs::create_dir_all(&day).expect("made");
        fs::write(day.join("rollout-a.jsonl"), format!("{line}\n")).expect("written");
        // Only its name counts here: no agent starts it.
        fs::write(home.0.join("sidegrid-hook.exe"), "").expect("written");
        home
    }

    fn beside(&self, name: &str) -> PathBuf {
        let folder = self.0.join(r"AppData\Local\Programs\OpenAI\Codex\bin");
        folder.join(name)
    }

    fn asked(&self) -> String {
        fs::read_to_string(self.beside("asked.txt")).unwrap_or_default()
    }

    /// The server with the agents switched on, and a page that has the limits.
    fn start(&self, name: &str) -> (Studio, Page) {
        let program = self.0.join("sidegrid-hook.exe");
        let text = |path: &Path| path.to_str().expect("text").to_string();
        let set = [
            ("SIDEGRID_HOME", text(&self.0)),
            ("SIDEGRID_HOOK_PROGRAM", text(&program)),
        ];
        let set = set.each_ref().map(|(name, value)| (*name, value.as_str()));
        let nobody = SocketAddr::from(([127, 0, 0, 1], 9));
        let studio = Studio::with(&format!("codex-{name}"), nobody, "agents", &set);
        let seen = studio.get("/api/agents?lines=1")["seen"].clone();
        let on = studio.ask("PUT", "/api/agents", &json!({ "on": true, "seen": seen }));
        assert_eq!((on.0, &on.1["codex"]["on"]), (200, &json!(false)));
        let page = Page::with(&studio.server, &studio.server.token, "names=agents.limits");
        (studio, page)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn switch(studio: &Studio, on: bool) {
    let shown = studio.get("/api/agents")["codex"]["file"].clone();
    let body = json!({ "on": on, "agent": "codex", "file": shown });
    assert_eq!(studio.ask("PUT", "/api/agents/limits", &body).0, 200);
}

/// What the last session said, and that it is old.
fn is_from_records(all: &Value) -> bool {
    all[0]["used"] == 80 && all[0]["as-of"].is_number()
}

#[test]
fn codex_is_asked_only_when_that_is_on_and_ends_for_sure() {
    let window =
        json!({ "usedPercent": 25, "windowDurationMins": 10080, "resetsAt": 4_070_908_800u64 });
    let answer = json!({ "result": { "rateLimits": { "primary": window, "secondary": null } } });
    // It doesn't end when it is told to, and neither does what it has started.
    let home = Home::new("right", &answer, true);
    let (studio, page) = home.start("right");
    studio.value("agents.limits", &is_from_records);
    assert_eq!(home.asked(), "", "nothing was started");

    // Only the one that was shown is ever started.
    let other = json!({ "on": true, "agent": "codex", "file": r"C:\Windows\notepad.exe" });
    assert_eq!(studio.ask("PUT", "/api/agents/limits", &other).0, 409);
    switch(&studio, true);
    studio.value("agents.limits", &|all: &Value| {
        all[0]["used"] == 25 && all[0]["as-of"].is_null()
    });
    let asked = home.asked();
    let lines: Vec<&str> = asked.lines().collect();
    assert_eq!(lines[0], "-c features.plugins=false app-server");
    let method =
        |line: &str| serde_json::from_str::<Value>(line).expect("a message")["method"].clone();
    let methods: Vec<Value> = lines[1..].iter().map(|line| method(line)).collect();
    assert_eq!(
        methods,
        ["initialize", "initialized", "account/rateLimits/read"]
    );
    // A program that runs can't be removed, by nobody.
    studio.wait("it and the other one end", || {
        fs::remove_file(home.beside("codex.exe")).ok()
    });

    switch(&studio, false);
    studio.value("agents.limits", &is_from_records);
    assert_eq!(home.asked(), asked, "once");
    drop(page);
}

#[test]
fn the_last_session_stays_when_codex_has_no_answer() {
    let error = json!({ "code": -32600, "message": "codex account authentication required to read rate limits" });
    let home = Home::new("signed-out", &json!({ "error": error }), false);
    let (studio, page) = home.start("signed-out");
    switch(&studio, true);
    let say = studio.wait("a sentence", || {
        let now = studio.get("/api/agents");
        now["codex"]["say"].as_str().map(str::to_string)
    });
    assert!(say.contains("Sign in to Codex"), "{say}");
    studio.value("agents.limits", &is_from_records);
    studio.wait("it is told to end", || {
        home.asked().ends_with("the end\n").then_some(())
    });
    // Switched off and on, it is asked again only when its time comes, and until then nothing old is said of it.
    switch(&studio, false);
    switch(&studio, true);
    assert_eq!(studio.get("/api/agents")["codex"]["say"], Value::Null);
    drop(page);
}
