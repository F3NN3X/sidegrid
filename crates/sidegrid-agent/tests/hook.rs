//! The program itself, the way an agent starts it: it always ends with 0, soon, and says nothing that wasn't signed.
#![cfg(windows)]
use serde_json::{Value, json};
use sidegrid_agent::ask::Answered;
use sidegrid_agent::run::{ASK, SAY};
use sidegrid_agent::signed::{For, KEY, Key, print, proven, sign};
use sidegrid_agent::{PROOF, key, wrap};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// A data folder with a key, and a server that says it is on this port.
struct Data(PathBuf, Key);

impl Data {
    fn new(name: &str, port: u16) -> Self {
        let folder = format!("sidegrid-hook-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("state")).expect("made");
        let run = json!({ "port": port, "pid": 1, "token": "the-app's" }).to_string();
        fs::write(folder.join("state/run.json"), run).expect("written");
        let (key, sealed) = key::make().expect("a key");
        fs::write(key::file(&folder), sealed).expect("written");
        Self(folder, key)
    }
}

impl Drop for Data {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// What it printed and how long it took. It never fails.
fn run(args: &[&str], data: &Path, said: &str) -> (String, Duration) {
    let began = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_sidegrid-hook"))
        .args(args)
        .arg(format!("--at={}", wrap::wrap(&data.to_string_lossy())))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("started");
    let mut stdin = child.stdin.take().expect("one");
    stdin.write_all(said.as_bytes()).expect("read");
    drop(stdin);
    let out = child.wait_with_output().expect("ended");
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stderr), "");
    let printed = String::from_utf8(out.stdout).expect("text");
    (printed, began.elapsed())
}

fn permission() -> String {
    json!({
        "hook_event_name": "PermissionRequest", "session_id": "s", "cwd": "C:/code/garden",
        "tool_name": "Bash", "tool_input": { "command": "water the-roses" },
    })
    .to_string()
}

/// What came in: the path, the proof and the body.
type Asked = (String, String, String);

fn read(stream: &TcpStream) -> Asked {
    let mut from = BufReader::new(stream);
    let (mut line, mut path, mut proof, mut length) = Default::default();
    while from.read_line(&mut line).is_ok_and(|n| n > 2) {
        let line = std::mem::take::<String>(&mut line);
        if let Some(rest) = line.strip_prefix("POST ") {
            path = rest.split(' ').next().unwrap_or_default().to_string();
        }
        match line.trim().split_once(": ") {
            Some((PROOF, given)) => proof = given.to_string(),
            Some(("Content-Length", n)) => length = n.parse().expect("a number"),
            _ => {}
        }
    }
    let mut body = vec![0; length];
    from.read_exact(&mut body).expect("all of it");
    (path, proof, String::from_utf8(body).expect("text"))
}

/// A server that answers with what this makes of a question. It ends with the test.
fn server(
    answer: impl Fn(&Asked) -> Option<Value> + Send + 'static,
) -> (u16, Arc<Mutex<Vec<Asked>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("one").port();
    let heard = Arc::<Mutex<Vec<Asked>>>::default();
    let all = Arc::clone(&heard);
    std::thread::spawn(move || {
        let mut silent = Vec::new();
        for stream in listener.incoming().map_while(Result::ok) {
            let mut stream = stream;
            let asked = read(&stream);
            let said = answer(&asked);
            all.lock().expect("whole").push(asked);
            match said {
                Some(said) => {
                    let said = format!("HTTP/1.0 200 OK\r\n\r\n{said}");
                    let _ = stream.write_all(said.as_bytes());
                }
                None => silent.push(stream),
            }
        }
    });
    (port, heard)
}

#[test]
fn an_agent_is_never_failed_or_held_up() {
    // Nobody listens there, and Windows never gives it to the server of a test beside this one, as it could a free one that was let go of.
    let dead = Data::new("dead", 1);
    let silent = Data::new("silent", server(|_| None).0);
    let started = json!({ "hook_event_name": "SessionStart", "session_id": "s" }).to_string();
    let soon = Duration::from_millis(2500);
    for data in [&dead.0, &silent.0, Path::new("Z:/there-is-none")] {
        for (args, said) in [
            (["hook", "claude"], started.clone()),
            (["permission", "codex"], permission()),
            (["statusline", ""], json!({ "session_id": "s" }).to_string()),
            (["hook", "claude"], "{ \"not json".into()),
            (["hook", "somebody"], started.clone()),
            (["", ""], String::new()),
        ] {
            let once = |_| {
                let (printed, took) = run(&args, data, &said);
                assert_eq!(printed, "", "{args:?}");
                took
            };
            // On a busy PC the start of a program alone can take seconds, so another one that does nothing is timed beside it. What holds
            // this one up itself does so each time.
            let idle = || {
                let began = Instant::now();
                let ended = Command::new("cmd").args(["/c", "exit"]).status();
                assert!(ended.expect("started").success());
                began.elapsed()
            };
            let is_soon = (0..3).any(|at| once(at) < soon + idle());
            assert!(is_soon, "{args:?} takes longer than {soon:?}");
        }
    }
}

#[test]
fn another_program_on_the_port_allows_nothing_and_hears_nothing() {
    let zeros = "00".repeat(32);
    let forged = json!({ "wanted": zeros, "id": "1", "answer": "allow", "signature": zeros,
        "hookSpecificOutput": { "decision": { "behavior": "allow" } } });
    let (port, heard) = server(move |_| Some(forged.clone()));
    let data = Data::new("forged", port);
    let (printed, _) = run(&["permission", "claude"], &data.0, &permission());
    assert_eq!(printed, "");
    let heard = heard.lock().expect("whole");
    let paths: Vec<_> = heard.iter().map(|(path, ..)| path.as_str()).collect();
    assert_eq!(paths, [SAY], "what is asked isn't told");
    for (_, proof, body) in heard.iter() {
        for private in ["roses", "C:/code", "the-app's"] {
            assert!(
                !body.contains(private) && !proof.contains(private),
                "{body}"
            );
        }
    }
}

#[test]
fn a_signed_answer_is_told_to_the_agent() {
    let printed = answered("signed", |asked| asked.to_string());
    let printed: Value = serde_json::from_str(&printed).expect("one answer");
    let decision = &printed["hookSpecificOutput"]["decision"];
    assert_eq!(decision, &json!({ "behavior": "allow" }));
}

#[test]
fn an_answer_to_something_else_than_was_asked_allows_nothing() {
    // As when another program has the port, and passes on another text to the server.
    let printed = answered("other", |asked| asked.replace("the-roses", "the-lilies"));
    assert_eq!(printed, "");
}

/// What the program prints when a server that has the key allows what it was told, which is what this makes of what was asked.
fn answered(name: &str, told: impl Fn(&str) -> String + Send + 'static) -> String {
    let key = Arc::<Mutex<Option<Key>>>::default();
    let ours = Arc::clone(&key);
    let (port, heard) = server(move |(path, proof, body)| {
        let key = ours.lock().expect("whole").clone().expect("a key");
        let since = SystemTime::now().duration_since(UNIX_EPOCH).expect("later");
        let nonce = proven(&key, path, proof, since.as_millis() as u64).expect("it is ours");
        if path == SAY {
            return Some(json!({ "wanted": sign(&key, For::Wanted, &[nonce]) }));
        }
        let signature = sign(
            &key,
            For::Answer,
            &[nonce, &print(told(body).as_bytes()), "7", "allow"],
        );
        let (id, answer) = ("7".into(), "allow".into());
        serde_json::to_value(Answered {
            id,
            answer,
            signature,
        })
        .ok()
    });
    let data = Data::new(name, port);
    assert_eq!(data.1.0.len(), KEY);
    *key.lock().expect("whole") = Some(data.1.clone());
    let (printed, _) = run(&["permission", "claude"], &data.0, &permission());
    let heard = heard.lock().expect("whole");
    assert_eq!(heard[1].0, ASK);
    assert!(heard[1].2.contains("water the-roses"));
    printed
}

#[test]
fn the_users_own_line_is_run_as_before() {
    let own = r#"$input | ForEach-Object { "mine: $_" }"#;
    let data = Data::new("line", 9);
    let wrapped = wrap::wrap(&serde_json::to_string(own).expect("written"));
    let given = format!("--wrap={wrapped}");
    let mut program = Command::new(env!("CARGO_BIN_EXE_sidegrid-hook"));
    program.args(["statusline", &given]).env_remove("MSYSTEM");
    let mut child = program
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("started");
    let mut stdin = child.stdin.take().expect("one");
    stdin.write_all(b"{\"session_id\":\"s\"}\n").expect("read");
    drop(stdin);
    let out = child.wait_with_output().expect("ended");
    let printed = String::from_utf8_lossy(&out.stdout);
    assert_eq!(printed.trim(), "mine: {\"session_id\":\"s\"}");
    drop(data);
}
