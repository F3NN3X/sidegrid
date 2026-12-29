//! Signing in over Discord's pipe, and what is read then. With stand-ins for the pipe and for Discord's website: nothing here looks for a
//! real Discord, and nothing leaves this PC.
#![cfg(windows)]
#[path = "support/accounts.rs"]
mod services;
#[path = "support/studio.rs"]
mod studio;
mod support;

use serde_json::{Value, json};
use services::{Accounts, accounts};
use sidegrid_formats::types::WireSignIn;
use sidegrid_formats::{Kind, create};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use studio::{STAND_IN, Studio, which, with};
use support::{Page, Server, command, told};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};

const CLIENT: &str = "4242";
const NAME: &str = "Quiet Fox 7731";

/// Not a test: the server itself, in a process that asks the stand-in instead of the internet. The test starts it.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    let _ = sidegrid_server::serve::run(None);
}

fn answer(accounts: &Accounts, asked: &Value) -> Result<Value, i64> {
    let with = &asked["args"];
    let me = json!({ "nick": NAME, "user": { "id": "1", "username": "x" }, "voice_state": {} });
    match asked["cmd"].as_str().unwrap_or_default() {
        "AUTHORIZE" => {
            assert_eq!(
                (&with["client_id"], &with["code_challenge_method"]),
                (&json!(CLIENT), &json!("S256"))
            );
            let challenge = with["code_challenge"].as_str().expect("a challenge");
            Ok(json!({ "code": accounts.state().code("dc", challenge) }))
        }
        "AUTHENTICATE" => {
            let token = with["access_token"].as_str().unwrap_or_default();
            let is_good = accounts.state().is_good("dc", token);
            is_good
                .then(|| json!({ "user": { "id": "1" } }))
                .ok_or(4009)
        }
        "GET_VOICE_SETTINGS" => Ok(json!({ "mute": false, "deaf": false })),
        "GET_SELECTED_VOICE_CHANNEL" | "GET_CHANNEL" => {
            Ok(json!({ "id": "10", "name": "Room", "voice_states": [me] }))
        }
        "SUBSCRIBE" => Ok(json!({})),
        _ => Err(4002),
    }
}

/// One program at the pipe, until it goes or `cuts` says that every line is cut.
async fn speak(mut pipe: NamedPipeServer, accounts: Arc<Accounts>, cuts: Arc<AtomicUsize>) {
    let began = cuts.load(Ordering::SeqCst);
    while cuts.load(Ordering::SeqCst) == began {
        let mut head = [0; 8];
        tokio::select! {
            read = pipe.read_exact(&mut head) => if read.is_err() { return },
            () = tokio::time::sleep(std::time::Duration::from_millis(20)) => continue,
        }
        let number = |at: usize| u32::from_le_bytes(head[at..at + 4].try_into().expect("four"));
        let mut body = vec![0; number(4) as usize];
        pipe.read_exact(&mut body).await.expect("all of it");
        let said: Value = serde_json::from_slice(&body).expect("JSON");
        let reply = match (number(0), answer(&accounts, &said)) {
            (0, _) => json!({ "cmd": "DISPATCH", "evt": "READY", "data": {} }),
            (_, Ok(data)) => json!({ "cmd": said["cmd"], "nonce": said["nonce"], "data": data }),
            (_, Err(code)) => json!({ "cmd": said["cmd"], "nonce": said["nonce"], "evt": "ERROR",
                "data": { "code": code, "message": NAME } }),
        };
        let reply = reply.to_string();
        let head = [1_u32.to_le_bytes(), (reply.len() as u32).to_le_bytes()].concat();
        let sent = pipe.write_all(&[&head, reply.as_bytes()].concat()).await;
        if sent.is_err() {
            return;
        }
    }
}

fn open(place: &str, accounts: &Arc<Accounts>, cuts: &Arc<AtomicUsize>) {
    let name = format!(r"\\.\pipe\{place}-0");
    let (accounts, cuts) = (Arc::clone(accounts), Arc::clone(cuts));
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread();
        let runtime = { runtime }.enable_all().build().expect("a runtime");
        runtime.block_on(async {
            loop {
                let pipe = ServerOptions::new().create(&name).expect("a pipe");
                pipe.connect().await.expect("a program");
                tokio::spawn(speak(pipe, Arc::clone(&accounts), Arc::clone(&cuts)));
            }
        });
    });
}

#[test]
fn from_a_sign_in_over_the_pipe_to_a_new_token_and_nothing_of_it_is_written() {
    let accounts = accounts();
    let place = format!("sidegrid-signs-in-{}", std::process::id());
    let cuts = Arc::new(AtomicUsize::new(0));
    open(&place, &accounts, &cuts);
    let more = [("SIDEGRID_DISCORD_PIPE", place.as_str())];
    let studio = Studio::with("discord", accounts.at, "discord,obs,meld", &more);

    let id = studio.add(&json!({ "for": "discord", "fields": { "client": CLIENT } }));
    studio.until(&id, "out");
    let path = format!("/api/connections/{id}");
    let (status, said) = studio.ask("POST", &format!("{path}/sign-in"), &Value::Null);
    let to_do: WireSignIn = serde_json::from_value(said).expect("as the schema has it");
    assert_eq!((status, &to_do.page, &to_do.code), (200, &None, &None));
    assert!(to_do.say.contains("Authorize"));
    studio.until(&id, "ok");
    let _page = Page::open(&studio.server, "discord.*");
    let is_there = |v: &Value| v[0]["name"] == NAME && v[0]["me"] == true;
    studio.value("discord.people", &is_there);
    assert_eq!(studio.get("/api/before-quit"), json!({}));

    // The token has run out, and the line is cut: another one is asked for, without a secret.
    accounts.state().run_out("dc");
    cuts.fetch_add(1, Ordering::SeqCst);
    studio.value("discord.people", &Value::is_null);
    studio.value("discord.people", &is_there);
    let asked = accounts.state().asked.join("\n");
    assert!(
        asked.contains("grant_type=refresh_token") && !asked.contains("secret"),
        "{asked}"
    );

    studio.get("/api/report");
    let given = accounts.state().given.clone();
    let mut keys: Vec<_> = given.iter().map(String::as_str).collect();
    keys.push(NAME);
    let mut found = Vec::new();
    assert!(with(&studio.server.root, &keys, &mut found) > 0);
    assert_eq!(found, [""; 0]);
    let heard = studio.heard.lock().expect("kept").clone();
    // The name is only among the values.
    assert_eq!(which(&heard, &keys).collect::<Vec<_>>(), [NAME]);

    assert_eq!(studio.ask("DELETE", &path, &Value::Null).0, 204);
    let asked = accounts.state().asked.join("\n");
    assert!(asked.contains("/api/oauth2/token/revoke") && asked.contains(CLIENT));
}

#[test]
fn tokens_that_come_after_it_was_removed_are_taken_back_with_its_client() {
    let accounts = accounts();
    let place = format!("sidegrid-removed-{}", std::process::id());
    open(&place, &accounts, &Arc::new(AtomicUsize::new(0)));
    let more = [("SIDEGRID_DISCORD_PIPE", place.as_str())];
    let studio = Studio::with("discord-gone", accounts.at, "discord,obs,meld", &more);
    let wait = |what: &str, is_so: &dyn Fn(&[String]) -> bool| {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !is_so(&accounts.state().asked) {
            assert!(
                std::time::Instant::now() < until,
                "{what}: {:?}",
                accounts.state().asked
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    accounts.state().slow = std::time::Duration::from_millis(1500);
    let id = studio.add(&json!({ "for": "discord", "fields": { "client": CLIENT } }));
    let path = format!("/api/connections/{id}");
    let begun = studio.ask("POST", &format!("{path}/sign-in"), &Value::Null);
    assert_eq!(begun.0, 200);
    wait("it trades the code", &|asked| {
        asked
            .iter()
            .any(|one| one.contains("grant_type=authorization_code"))
    });
    assert_eq!(studio.ask("DELETE", &path, &Value::Null).0, 204);
    wait("it takes them back", &|asked| {
        let revoked = |one: &&String| one.starts_with("/api/oauth2/token/revoke");
        let mut all = asked.iter().filter(revoked);
        all.any(|one| one.contains(CLIENT) && one.contains("dc-"))
    });
}

/// A display with these on it, and the key it has.
fn display(server: &Server, name: &str, cards: &Value) -> String {
    let doc = json!({
        "format": 1, "title": name, "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic", "pages": [{ "id": "one", "title": "One", "cards": cards }]
    });
    let path = format!("/api/files/screens/{name}");
    let new = [("If-None-Match", "*")];
    let done = server.as_app("PUT", &path, &new, doc.to_string().as_bytes());
    assert_eq!(done.status, 201, "{}", String::from_utf8_lossy(&done.body));
    let (typed, secret) = server.wait();
    let more = json!({ "title": name, "screen": format!("mine/{name}") });
    assert_eq!(server.let_in("displays", &typed, &more).status, 201);
    let paired = told(&server.fetch(&secret));
    format!("Bearer {}", paired["key"].as_str().expect("a key"))
}

#[test]
fn no_package_gets_the_call_and_the_widget_of_sidegrid_does() {
    let root = std::env::temp_dir().join(format!("sidegrid-call-package-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let server = Server::by(root.clone(), command(&root));
    let made = root.with_file_name(format!("sidegrid-call-made-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&made);
    std::fs::create_dir_all(&made).expect("made");
    let folder = create(Kind::Widget, "acme.lights", &made).expect("a package");
    let offer = |view: Value| {
        let doc = json!({
            "format": 1, "title": "Lights", "about": "A lamp.", "icon": "play", "view": view,
            "settings": [{ "type": "value", "id": "shown", "title": "Shown", "default": "cpu.load" }]
        });
        let file = folder.join("widgets/lights/widget.json");
        std::fs::write(file, doc.to_string()).expect("written");
        let body = json!({ "folder": folder }).to_string();
        told(&server.as_app("POST", "/api/package-folder", &[], body.as_bytes()))
    };
    for view in [
        json!({ "text": "{discord.channel} {set.shown}" }),
        json!({ "col": [{ "text": "{set.shown}" }, { "button": "x", "tap": { "do": "discord.leave" } }] }),
    ] {
        let said = offer(view).to_string();
        assert!(said.contains("no package gets it"), "{said}");
    }
    let good = offer(json!({ "text": "{{set.shown}} now" }));
    let path = format!(
        "/api/package-offers/{}",
        good["offer"].as_str().expect("one")
    );
    assert_eq!(
        server.as_app("POST", &path, &[], b"{\"yes\":true}").status,
        204
    );

    let theirs = |shown: &str| json!({ "id": "a", "widget": "acme.lights/lights", "at": [0, 0, 4, 1], "settings": { "shown": shown } });
    let call = json!({ "id": "call", "widget": "sidegrid/call", "at": [0, 1, 4, 1] });
    let asks = |key: &str, name: &str| {
        let path = format!("/api/values/now?names={name}");
        server
            .ask("GET", &path, &[("Authorization", key)], b"")
            .status
    };
    let typed = display(&server, "typed", &json!([theirs("discord.channel")]));
    let other = display(&server, "other", &json!([theirs("cpu.temp"), call]));
    assert_eq!(
        (asks(&typed, "discord.channel"), asks(&other, "cpu.temp")),
        (403, 200)
    );
    assert_eq!(asks(&other, "discord.people"), 200);
    let press = |card: &str| {
        let body = json!({ "do": "discord.leave", "with": {}, "card": card }).to_string();
        let own = [("Authorization", other.as_str())];
        server.ask("POST", "/api/do", &own, body.as_bytes()).status
    };
    assert_eq!(press("a"), 403);
    // It may, and Discord isn't read here.
    assert_ne!(press("call"), 403);
    let _ = std::fs::remove_dir_all(&made);
}
