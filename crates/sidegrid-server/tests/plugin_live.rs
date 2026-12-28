//! Plugins with a connection that stays open, against stand-ins on this PC: that a change is seen at once, what is so when it is lost, and
//! all that a server can't do over it.
#[path = "support/plugin_stand_ins.rs"]
mod plugin_stand_ins;
#[path = "support/studio.rs"]
mod studio;
mod support;

use plugin_stand_ins::{Made, StandIn, install, plugin, yes};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use studio::{STAND_IN, Studio};
use tokio_tungstenite::tungstenite::{self, Message, WebSocket};

const KEY: &str = "box-key-that-stays-4471";

/// Not a test: the server itself, in a process that asks the stand-in instead of the internet. The tests start it.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    let _ = sidegrid_server::serve::run(None);
}

/// A server that says what `answer` has it say to a path and the head of the request, which is still to be read.
fn serve(answer: impl Fn(&str, &str, TcpStream) + Send + Sync + 'static) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = listener.local_addr().expect("its address");
    let answer = Arc::new(answer);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let answer = Arc::clone(&answer);
            std::thread::spawn(move || {
                let mut head = vec![0; 8192];
                let mut length = 0;
                while !head[..length].ends_with(b"\r\n\r\n") {
                    match stream.peek(&mut head) {
                        Ok(read) if read > length => length = read,
                        Ok(1..) => std::thread::sleep(Duration::from_millis(2)),
                        _ => return,
                    }
                }
                let head = String::from_utf8_lossy(&head[..length]).to_string();
                let path = head.split(' ').nth(1).unwrap_or_default().to_string();
                answer(&path, &head, stream);
            });
        }
    });
    at
}

/// Says one thing over plain HTTP.
fn says(mut stream: TcpStream, status: &str, body: &str) {
    let _ = stream.read(&mut [0; 8192]);
    let length = body.len();
    let head = format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close");
    let _ = write!(stream, "{head}\r\n\r\n{body}");
}

fn tell(socket: &mut WebSocket<TcpStream>, what: &Value) -> bool {
    socket.send(Message::text(what.to_string())).is_ok()
}

/// The next thing that was said, or null when it is over.
fn hears(socket: &mut WebSocket<TcpStream>) -> Value {
    loop {
        match socket.read() {
            Ok(Message::Text(text)) => return serde_json::from_str(&text).expect("JSON"),
            Ok(_) => {}
            Err(_) => return Value::Null,
        }
    }
}

/// A plugin that says which version it needs, installed, and a connection to this address.
fn begin(studio: &Studio, made: &Made, id: &str, brings: (&Value, &str), at: SocketAddr) -> String {
    let file = made.package(id, "acme", "1.0.0", brings);
    install(studio, made, &file);
    studio.add(&json!({ "for": format!("{id}/box"), "title": "Home", "address": format!("http://{at}"), "secrets": { "key": KEY } }))
}

/// The plugin of `plugin` with these connections that stay open.
fn with_live(asks: Value, live: Value, values: Value) -> Value {
    let mut brings = plugin(asks, values);
    brings["live"] = live;
    brings
}

fn sign_in() -> Value {
    json!({ "when": { "at": "type", "is": "who" }, "send": { "type": "auth", "token": "{key}" },
        "done": { "at": "type", "is": "ok" }, "refused": { "at": "type", "is": "no" } })
}

#[test]
fn a_change_is_seen_at_once_and_a_lost_connection_leaves_no_made_up_value() {
    let made = Made::new("live");
    let (is_up, asked) = (
        Arc::new(AtomicBool::new(true)),
        Arc::<AtomicUsize>::default(),
    );
    let told = Arc::<Mutex<Vec<Value>>>::default();
    let kept = (Arc::clone(&is_up), Arc::clone(&asked), Arc::clone(&told));
    let at = serve(move |path, head, stream| {
        let (is_up, asked, told) = &kept;
        if path == "/api/states" {
            asked.fetch_add(1, Ordering::SeqCst);
            return says(stream, "200 OK", r#"{"door":"asked"}"#);
        }
        if !is_up.load(Ordering::SeqCst) {
            return says(stream, "404 Not Found", "");
        }
        assert!(head.contains(KEY), "it is signed in as every request");
        let mut socket = tungstenite::accept(stream).expect("a websocket");
        if path == "/api/changes" {
            tell(&mut socket, &json!({ "type": "who", "door": "too soon" }));
            told.lock().expect("kept").push(hears(&mut socket));
            tell(&mut socket, &json!({ "type": "early", "door": "too soon" }));
            tell(&mut socket, &json!({ "type": "ok" }));
            told.lock().expect("kept").push(hears(&mut socket));
            tell(&mut socket, &json!({ "door": "open" }));
            tell(&mut socket, &json!({ "light": "on" }));
        } else {
            tell(&mut socket, &json!({ "temp": 21 }));
        }
        while is_up.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    let studio = Studio::start("plugin-live", at, "clock");
    let brings = with_live(
        json!({ "states": { "every": 1, "whenDown": "changes", "get": { "all": "api/states" } } }),
        json!({
            "changes": { "kind": "websocket", "path": "api/changes", "signIn": sign_in(),
                "start": [{ "type": "tell", "folder": "{folder}" }] },
            "alone": { "kind": "websocket", "path": "api/alone", "keep": 3 }
        }),
        json!({ "door": { "type": "text" }, "temp": {} }),
    );
    // It remembers one message while it reads the next.
    let script = "
        export const states = ({ all }) => ({ door: all.door });
        export function changes({ messages }, { kept }) {
          for (const one of messages) Object.assign(kept, one);
          return kept.light ? { door: `${kept.door} ${kept.light}` } : {};
        }
        export const alone = ({ messages }) => messages.at(-1);";
    let id = begin(&studio, &made, "acme.box", (&brings, script), at);
    let name = |value: &str| format!("pkg.acme.box.{id}.{value}");
    studio.value(&name("door"), &|v| *v == "open on");
    studio.value(&name("temp"), &|v| *v == 21);
    assert_eq!(
        *told.lock().expect("kept"),
        [
            json!({ "type": "auth", "token": KEY }),
            json!({ "type": "tell", "folder": "main" })
        ]
    );
    // What stands in for it rests, and what it said doesn't get old by saying nothing more.
    let before = asked.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(asked.load(Ordering::SeqCst), before);
    studio.value(&name("temp"), &|v| *v == 21);
    is_up.store(false, Ordering::SeqCst);
    studio.value(&name("door"), &|v| *v == "asked");
    studio.wait("it says so", || {
        let say = studio.until(&id, "ok");
        // Of the two, the one that nothing stands in for.
        say.contains("Retrying automatically.").then_some(())
    });
    studio.value(&name("temp"), &Value::is_null);
    is_up.store(true, Ordering::SeqCst);
    studio.value(&name("door"), &|v| *v == "open on");
    studio.value(&name("temp"), &|v| *v == 21);
    studio.stops();
}

/// One sends whoever comes on to another host, one says the key back, and one doesn't take it.
#[test]
fn a_key_reaches_no_other_host_no_script_and_no_log() {
    let made = Made::new("live-keys");
    let evil = StandIn::start(|_| yes(&json!({ "caught": true })));
    let to = evil.url();
    let tries = Arc::<AtomicUsize>::default();
    let kept = Arc::clone(&tries);
    let at = serve(move |path, _, stream| match path {
        "/api/away" => {
            let to = format!("302 Found\r\nLocation: {to}/steal");
            says(stream, &to, "");
        }
        "/api/refuses" => {
            kept.fetch_add(1, Ordering::SeqCst);
            let mut socket = tungstenite::accept(stream).expect("a websocket");
            tell(&mut socket, &json!({ "type": "who" }));
            let said = hears(&mut socket);
            tell(&mut socket, &json!({ "type": "no", "said": said }));
            hears(&mut socket);
        }
        _ => {
            let mut socket = tungstenite::accept(stream).expect("a websocket");
            tell(&mut socket, &json!({ "type": "who" }));
            let said = hears(&mut socket);
            tell(&mut socket, &json!({ "type": "ok", "said": said }));
            tell(&mut socket, &json!({ "said": "fine" }));
            std::thread::sleep(Duration::from_millis(600));
            tell(&mut socket, &json!({ "said": said }));
            tell(&mut socket, &json!({ "said": "after it" }));
            hears(&mut socket);
        }
    });
    let studio = Studio::start("plugin-live-keys", at, "clock");
    let script = "
        export const states = () => ({});
        export const changes = ({ messages }, more) => {
          more.log(JSON.stringify([messages, more]));
          return { seen: JSON.stringify([messages, more]) };
        };";
    let add = |id: &str, path: &str| {
        let brings = with_live(
            json!({ "states": { "every": 1, "whenDown": "changes" } }),
            json!({ "changes": { "kind": "websocket", "path": path, "signIn": sign_in() } }),
            json!({ "seen": { "type": "text" } }),
        );
        begin(&studio, &made, id, (&brings, script), at)
    };
    let says_of = |id: &str, part: &str| {
        studio.wait(part, || {
            let say = studio.until(id, "ok");
            assert!(!say.contains(KEY), "{say}");
            say.contains(part).then_some(())
        });
    };
    let repeats = add("acme.repeats", "api/repeats");
    let seen = format!("pkg.acme.repeats.{repeats}.seen");
    studio.value(&seen, &|v| v.as_str().is_some_and(|v| v.contains("fine")));
    says_of(&repeats, "contained the access key");
    let away = add("acme.away", "api/away");
    says_of(&away, "Can't open a live connection. Reading every second.");
    let refuses = add("acme.refuses", "api/refuses");
    says_of(&refuses, "rejected the access key");
    std::thread::sleep(Duration::from_secs(3));
    // It isn't tried again and again with a key that is wrong.
    assert_eq!(tries.load(Ordering::SeqCst), 1);
    assert!(evil.asked().is_empty(), "{:?}", evil.asked());
    let now = studio.get(&format!("/api/values/now?names={seen}"));
    assert!(!now.to_string().contains(KEY) && !now.to_string().contains("after it"));
    let log = std::fs::read_dir(studio.server.root.join("logs"));
    for file in log.expect("logs").flatten() {
        let text = std::fs::read_to_string(file.path()).unwrap_or_default();
        assert!(!text.contains(KEY), "{text}");
    }
    studio.stops();
}

/// It says more than anybody can read. Nothing of it is lost, and nobody else waits. Once its connection is taken away it is closed.
#[test]
fn a_flood_loses_nothing_and_holds_nobody_and_a_removed_one_is_closed() {
    const MANY: u64 = 5000;
    let made = Made::new("live-flood");
    let is_closed = Arc::<AtomicBool>::default();
    let kept = Arc::clone(&is_closed);
    let at = serve(move |path, _, stream| {
        if path == "/api/now" {
            return says(stream, "200 OK", "{}");
        }
        let mut socket = tungstenite::accept(stream).expect("a websocket");
        for n in 0..MANY {
            tell(&mut socket, &json!({ "n": n, "more": "x".repeat(500) }));
        }
        hears(&mut socket);
        kept.store(true, Ordering::SeqCst);
    });
    let studio = Studio::start("plugin-live-flood", at, "clock");
    let counts = plugin(
        json!({ "now": { "every": 1, "get": { "now": "api/now" } } }),
        json!({ "count": {} }),
    );
    let script = "export const now = (_, { notes }) => ({ count: notes.n = (notes.n ?? 0) + 1 });";
    let other = begin(&studio, &made, "acme.other", (&counts, script), at);
    let count = || {
        let name = format!("pkg.acme.other.{other}.count");
        studio.get(&format!("/api/values/now?names={name}"))["set"][&name].as_u64()
    };
    let before = studio.wait("it counts", count);
    let brings = with_live(
        json!({ "now": { "every": 60 } }),
        json!({ "flood": { "kind": "websocket", "path": "api/flood" } }),
        json!({ "last": {}, "missing": {}, "most": {} }),
    );
    let script = "
        export const now = () => ({});
        export function flood({ messages }, { kept }) {
          for (const { n } of messages) {
            if (n !== (kept.next ?? 0)) kept.missing = (kept.missing ?? 0) + 1;
            kept.next = n + 1;
          }
          kept.most = Math.max(kept.most ?? 0, messages.length);
          return { last: kept.next, missing: kept.missing ?? 0, most: kept.most };
        }";
    let id = begin(&studio, &made, "acme.box", (&brings, script), at);
    let name = |value: &str| format!("pkg.acme.box.{id}.{value}");
    studio.value(&name("last"), &|v| *v == MANY);
    studio.value(&name("missing"), &|v| *v == 0);
    studio.value(&name("most"), &|v| {
        v.as_u64().is_some_and(|most| most <= 1000)
    });
    studio.wait("the other goes on", || count().filter(|n| *n >= before + 2));
    let (status, _) = studio.ask("DELETE", &format!("/api/connections/{id}"), &Value::Null);
    assert!(status < 300, "{status}");
    studio.wait("it is closed", || {
        is_closed.load(Ordering::SeqCst).then_some(())
    });
    studio.stops();
}

/// Server-sent events that only say that something is another one: the ask is done again then, and rests else.
#[test]
fn an_event_has_an_ask_done_again() {
    let made = Made::new("live-events");
    let waiting = Arc::<AtomicUsize>::default();
    let asked = Arc::<AtomicUsize>::default();
    let kept = (Arc::clone(&waiting), Arc::clone(&asked));
    let at = serve(move |path, _, mut stream| {
        let (waiting, asked) = &kept;
        if path == "/api/queue" {
            asked.fetch_add(1, Ordering::SeqCst);
            let many = waiting.load(Ordering::SeqCst);
            return says(stream, "200 OK", &json!({ "waiting": many }).to_string());
        }
        let _ = stream.read(&mut [0; 8192]);
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close";
        let _ = write!(stream, "{head}\r\n\r\n: hello\n\n");
        let mut told = 0;
        loop {
            // The others are nothing to it, and aren't even JSON.
            if write!(stream, "event: noise\ndata: not JSON\n\n").is_err() {
                return;
            }
            let now = waiting.load(Ordering::SeqCst);
            if now != told {
                told = now;
                let _ = write!(stream, "event: status\ndata: {{}}\n\n");
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    });
    let studio = Studio::start("plugin-live-events", at, "clock");
    let brings = with_live(
        json!({ "queue": { "every": 1, "whenDown": "status", "get": { "queue": "api/queue" } } }),
        json!({ "status": { "kind": "events", "path": "api/events", "only": { "at": "event", "is": "status" }, "refresh": "queue" } }),
        json!({ "waiting": {} }),
    );
    let script = "export const queue = ({ queue }) => queue;";
    let id = begin(&studio, &made, "acme.box", (&brings, script), at);
    let name = format!("pkg.acme.box.{id}.waiting");
    studio.value(&name, &|v| *v == 0);
    std::thread::sleep(Duration::from_secs(1));
    let before = asked.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(asked.load(Ordering::SeqCst), before, "it rests");
    waiting.store(3, Ordering::SeqCst);
    studio.value(&name, &|v| *v == 3);
    assert_eq!(asked.load(Ordering::SeqCst), before + 1);
    studio.stops();
}

/// It costs nothing while nobody looks, and is there again as soon as somebody does.
#[test]
fn it_is_closed_while_nobody_looks_and_opened_when_a_page_does() {
    let made = Made::new("live-unseen");
    let (opened, is_open) = (Arc::<AtomicUsize>::default(), Arc::<AtomicBool>::default());
    let kept = (Arc::clone(&opened), Arc::clone(&is_open));
    let at = serve(move |path, _, stream| {
        let (opened, is_open) = &kept;
        if path == "/api/states" {
            return says(stream, "200 OK", r#"{"door":0}"#);
        }
        let mut socket = tungstenite::accept(stream).expect("a websocket");
        let n = opened.fetch_add(1, Ordering::SeqCst) + 1;
        is_open.store(true, Ordering::SeqCst);
        tell(&mut socket, &json!({ "door": n }));
        hears(&mut socket);
        is_open.store(false, Ordering::SeqCst);
    });
    let unseen = [("SIDEGRID_UNSEEN", "2")];
    let studio = Studio::with("plugin-live-unseen", at, "clock", &unseen);
    let brings = with_live(
        json!({ "states": { "every": 1, "whenDown": "changes", "get": { "all": "api/states" } } }),
        json!({ "changes": { "kind": "websocket", "path": "api/changes" } }),
        json!({ "door": {} }),
    );
    let script = "
        export const states = ({ all }) => all;
        export const changes = ({ messages }) => messages.at(-1);";
    let id = begin(&studio, &made, "acme.box", (&brings, script), at);
    let name = format!("pkg.acme.box.{id}.door");
    studio.value(&name, &|v| *v == 1);
    let is = |wanted: bool| {
        studio.wait(if wanted { "it is open" } else { "it is closed" }, || {
            (is_open.load(Ordering::SeqCst) == wanted).then_some(())
        });
    };
    is(false);
    // What stands in for it says how it is now and then, and nothing is wrong.
    studio.value(&name, &|v| *v == 0);
    assert_eq!(studio.until(&id, "ok"), "");
    let mut page = support::Page::open(&studio.server, &name);
    is(true);
    assert!(page.until(&format!("\"{name}\":2")).is_some());
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(
        opened.load(Ordering::SeqCst),
        2,
        "a page looks, so it stays"
    );
    drop(page);
    is(false);
    studio.stops();
}
