//! The actions of Streamer.bot: only while the user has them on, only from the card that has them, and no other is told of the rest.
use crate::support;

use serde_json::{Value, json};
use std::net::{SocketAddr, TcpListener};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use support::{PATIENCE, Page, Server, code, command, told};
use tokio_tungstenite::tungstenite::{Message, accept};

const WAVE: &str = "47da7c2c-1b7e-4ee7-9bbf-306bf18ff1b8";
const RAID: &str = "a0ff6f91-a51e-4b7d-948b-5e03ff4a82f0";
const PLAN: &str = "0c5fd5a7-5a0e-4a32-8a3b-0a5b6f1f7e11";

/// In the place of Streamer.bot, without a password. What it ran is noted.
fn stand_in() -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = listener.local_addr().expect("an address");
    let ran = Arc::new(Mutex::new(Vec::new()));
    let own = Arc::clone(&ran);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let ran = Arc::clone(&own);
            std::thread::spawn(move || {
                let Ok(mut socket) = accept(stream) else {
                    return;
                };
                let hello = json!({ "request": "Hello", "authentication": null });
                let _ = socket.send(Message::text(hello.to_string()));
                while let Ok(said) = socket.read() {
                    let Message::Text(said) = said else { continue };
                    let said: Value = serde_json::from_str(&said).expect("JSON");
                    let mut answer = json!({ "id": said["id"], "status": "ok" });
                    if said["request"] == "GetActions" {
                        let one = |(id, name)| json!({ "id": id, "name": name, "enabled": true });
                        let all = [(WAVE, "Wave"), (RAID, "Raid"), (PLAN, "Secret plan")];
                        answer["actions"] = all.map(one).to_vec().into();
                    } else {
                        let id = said["action"]["id"].as_str().expect("an id");
                        ran.lock().expect("noted").push(id.to_string());
                    }
                    let _ = socket.send(Message::text(answer.to_string()));
                }
            });
        }
    });
    (at, ran)
}

#[test]
fn an_action_is_run_from_its_own_card_alone_and_nobody_is_told_of_the_others() {
    let (at, ran) = stand_in();
    let root = std::env::temp_dir().join(format!("sidegrid-streamerbot-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut own = command(&root);
    own.env("SIDEGRID_SOURCES", "streamerbot");
    let server = Server::by(root, own);
    let add = json!({ "for": "streamerbot", "address": format!("http://{at}") }).to_string();
    let added = server.as_app("POST", "/api/connections", &[], add.as_bytes());
    assert_eq!(
        added.status,
        201,
        "{}",
        String::from_utf8_lossy(&added.body)
    );
    let began = Instant::now();
    loop {
        let now = server.as_app("GET", "/api/values/now?names=streamerbot.actions", &[], b"");
        if told(&now)["set"]["streamerbot.actions"][2]["id"] == WAVE {
            break;
        }
        assert!(began.elapsed() < PATIENCE, "the actions are listed");
        std::thread::sleep(Duration::from_millis(50));
    }

    let card = |id: &str, at: u32, actions: Value| json!({ "id": id, "widget": "sidegrid/streamer-bot", "at": [at, 0, 2, 2], "settings": { "actions": actions } });
    let screen = json!({
        "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic",
        "pages": [{ "id": "one", "title": "One", "cards": [card("a", 0, json!([WAVE])), card("b", 2, json!([RAID]))] }]
    });
    let new = [("If-None-Match", "*")];
    let path = "/api/files/screens/desk";
    let done = server.as_app("PUT", path, &new, screen.to_string().as_bytes());
    assert_eq!(done.status, 201, "{}", String::from_utf8_lossy(&done.body));
    let (typed, secret) = server.wait();
    let more = json!({ "title": "Desk", "screen": "mine/desk" });
    assert_eq!(server.let_in("displays", &typed, &more).status, 201);
    let key = told(&server.fetch(&secret));
    let key = format!("Bearer {}", key["key"].as_str().expect("a key"));
    let press = |card: &str, action: &str| {
        let body = json!({ "do": "streamerbot.run", "with": { "action": action }, "card": card });
        let own = [("Authorization", key.as_str())];
        let done = server.ask("POST", "/api/do", &own, body.to_string().as_bytes());
        let why = if done.status < 400 {
            String::new()
        } else {
            code(&done)
        };
        (done.status, why)
    };
    assert_eq!(press("a", WAVE), (403, "off".into()), "it is off");
    let settings = json!({ "format": 1, "safety": { "streamerbot": true } }).to_string();
    let done = server.as_app("PUT", "/api/files/settings", &new, settings.as_bytes());
    assert!(done.status < 300);
    assert_eq!((press("a", WAVE).0, press("b", RAID).0), (202, 202));
    let not = (403, "not-on-it".to_string());
    assert_eq!((press("a", RAID), press("b", PLAN)), (not.clone(), not));
    assert_eq!(*ran.lock().expect("noted"), [WAVE, RAID]);

    let mut page = Page::with(&server, &key, "names=streamerbot.actions");
    let list = page.heard("streamerbot.actions").expect("the list");
    assert!(list.contains("Wave") && list.contains("Raid"), "{list}");
    assert!(
        !list.contains(PLAN) && !list.contains("Secret plan"),
        "{list}"
    );
}
