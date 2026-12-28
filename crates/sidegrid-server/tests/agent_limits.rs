//! Claude's limits asked for directly, with a login made up for the test and a stand-in for Anthropic: the login goes there and nowhere
//! else, and is in no file, no log and no answer.
#[path = "support/studio.rs"]
mod studio;
mod support;

use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use studio::{STAND_IN, Studio, which, with};
use support::Page;

const LOGIN: &str = "made-up-login-4471";
/// What else is in the file, which is none of our business.
const RENEWS: &str = "made-up-renewal-9035";

/// Not a test: the server itself, in a process that asks the stand-in instead of the internet. The tests start it.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    let _ = sidegrid_server::serve::run(None);
}

/// Answers everything with this, and keeps what it was asked, whole.
fn anthropic(status: &'static str, body: String) -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = listener.local_addr().expect("its address");
    let asked = Arc::<Mutex<Vec<String>>>::default();
    let all = Arc::clone(&asked);
    std::thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let mut lines = BufReader::new(&stream).lines().map_while(Result::ok);
            let head: Vec<String> = lines.by_ref().take_while(|l| !l.is_empty()).collect();
            all.lock().expect("kept").push(head.join("\n"));
            let length = body.len();
            let answer = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            );
            let _ = (&stream).write_all(answer.as_bytes());
        }
    });
    (at, asked)
}

/// A user's folder with a login that is good for so many ms from now.
fn home(name: &str, good_for: i64) -> PathBuf {
    let folder = format!("sidegrid-limits-{name}-home-{}", std::process::id());
    let folder = std::env::temp_dir().join(folder);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join(".claude")).expect("made");
    let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("now");
    let login = json!({ "claudeAiOauth": {
        "accessToken": LOGIN, "refreshToken": RENEWS, "expiresAt": now.as_millis() as i64 + good_for,
        "scopes": ["user:profile"], "subscriptionType": "max" } });
    fs::write(folder.join(".claude/.credentials.json"), login.to_string()).expect("written");
    // Only its name counts here: no agent starts it.
    fs::write(folder.join("sidegrid-hook.exe"), "").expect("written");
    folder
}

fn start(name: &str, home: &Path, at: SocketAddr) -> Studio {
    let program = home.join("sidegrid-hook.exe");
    let set = [
        ("SIDEGRID_HOME", home.to_str().expect("text")),
        ("SIDEGRID_HOOK_PROGRAM", program.to_str().expect("text")),
    ];
    Studio::with(&format!("limits-{name}"), at, "agents", &set)
}

/// Switches it on as somebody does who has read what is said of it, with a page that has the limits. What it says then, and the page.
fn switch_on(studio: &Studio) -> Page {
    let limits = |on: bool| studio.ask("PUT", "/api/agents/limits", &json!({ "on": on }));
    assert_eq!(limits(true).0, 409, "not without the agents");
    let seen = studio.get("/api/agents?lines=1")["seen"].clone();
    let on = studio.ask("PUT", "/api/agents", &json!({ "on": true, "seen": seen }));
    assert_eq!((on.0, &on.1["limits"]["on"]), (200, &json!(false)));
    assert_eq!(limits(true).0, 200);
    Page::with(&studio.server, &studio.server.token, "names=agents.limits")
}

fn is_nowhere(studio: &Studio) {
    studio.get("/api/values/now?names=*");
    let mut found = Vec::new();
    let looked = with(&studio.server.root, &[LOGIN, RENEWS], &mut found);
    assert!(looked > 3 && found.is_empty(), "{found:?}");
    let heard = studio.heard.lock().expect("kept");
    assert_eq!(which(&heard, &[LOGIN, RENEWS]).count(), 0);
}

#[test]
fn the_login_goes_to_anthropic_and_nowhere_else() {
    let limit = json!({ "utilization": 42.0, "resets_at": "2099-01-01T00:00:00+00:00" });
    let body = json!({ "five_hour": limit, "seven_day": null, "extra_usage": null });
    let (at, asked) = anthropic("200 OK", body.to_string());
    let home = home("right", 3_600_000);
    let studio = start("right", &home, at);
    let page = switch_on(&studio);
    studio.value("agents.limits", &|all: &Value| {
        all[0]["name"] == "5 hours" && all[0]["used"] == 42
    });
    let heard = asked.lock().expect("kept").clone();
    assert_eq!(heard.len(), 1, "once");
    let head = heard[0].to_lowercase();
    assert!(
        head.starts_with("get /api/oauth/usage http/1.1\n"),
        "{head}"
    );
    for line in [
        format!("authorization: bearer {LOGIN}"),
        "anthropic-beta: oauth-2025-04-20".into(),
        "x-meant: api.anthropic.com".into(),
    ] {
        assert!(head.lines().any(|l| l == line), "{line}: {head}");
    }
    assert!(!head.contains(RENEWS));
    is_nowhere(&studio);

    // Switched off with the agents, and not on again with them.
    let off = studio.ask("PUT", "/api/agents", &json!({ "on": false })).1;
    assert_eq!(off["limits"]["on"], false);
    studio.value("agents.limits", &Value::is_null);
    drop(page);
    let _ = fs::remove_dir_all(&home);
}

/// How it goes when there are no limits, and what is said then.
fn says(name: &str, good_for: i64, status: &'static str, body: &str) -> (usize, String) {
    let (at, asked) = anthropic(status, body.into());
    let home = home(name, good_for);
    let studio = start(name, &home, at);
    let page = switch_on(&studio);
    let say = studio.wait("a sentence", || {
        let now = studio.get("/api/agents");
        now["limits"]["say"].as_str().map(str::to_string)
    });
    studio.value("agents.claude.limits", &Value::is_null);
    is_nowhere(&studio);
    drop(page);
    let _ = fs::remove_dir_all(&home);
    let asked = asked.lock().expect("kept").len();
    (asked, say)
}

#[test]
fn what_goes_wrong_is_said_and_never_a_number() {
    let sent_on = "302 Found\r\nLocation: https://elsewhere.example/api/oauth/usage";
    let odd = r#"{"five_hour":{"utilization":0.42},"seven_day":null}"#;
    let all = std::thread::scope(|scope| {
        let all = [
            scope.spawn(|| says("over", -1, "200 OK", odd)),
            scope.spawn(|| says("moved", 3_600_000, sent_on, "")),
            scope.spawn(|| says("odd", 3_600_000, "200 OK", odd)),
            scope.spawn(|| says("many", 3_600_000, "429 Too Many\r\nRetry-After: 0", "")),
        ];
        all.map(|one| one.join().expect("said"))
    });
    let has = |i: usize, times: usize, part: &str| {
        assert!(all[i].0 == times && all[i].1.contains(part), "{:?}", all[i]);
    };
    has(0, 0, "Open Claude Code");
    has(1, 1, "redirects");
    has(2, 1, "Unsupported Anthropic response");
    has(3, 1, "429");
}
