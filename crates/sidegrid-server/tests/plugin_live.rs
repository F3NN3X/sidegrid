//! Plugins with a connection that stays open, against stand-ins on this PC: that a change is seen at once, what is so when it is lost, and
//! all that a server can't do over it.
use crate::plugin_stand_ins;
use crate::studio;
use crate::support;

use plugin_stand_ins::{Made, StandIn, install, plugin, yes};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use studio::Studio;
use tokio_tungstenite::tungstenite::{self, Message, WebSocket};

const KEY: &str = "box-key-that-stays-4471";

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

/// A slow script reads seldom while much comes and nobody waits. What a command does is read as soon as a script may read again.
#[test]
fn what_a_command_does_is_not_held_up_by_a_slow_script() {
    let made = Made::new("live-slow");
    let is_open = Arc::<AtomicBool>::default();
    let kept = Arc::clone(&is_open);
    let at = serve(move |path, _, stream| {
        if path == "/api/open" {
            kept.store(true, Ordering::SeqCst);
            return says(stream, "200 OK", "{}");
        }
        let mut socket = tungstenite::accept(stream).expect("a websocket");
        while tell(&mut socket, &json!({ "open": kept.load(Ordering::SeqCst) })) {
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    let studio = Studio::start("plugin-live-slow", at, "clock");
    let mut brings = with_live(
        json!({ "first": { "every": 3600 } }),
        json!({ "changes": { "kind": "websocket", "path": "api/changes" } }),
        json!({ "rested": {}, "opened": {} }),
    );
    brings["commands"] =
        json!({ "open": { "title": "Open", "send": { "method": "POST", "path": "api/open" } } });
    // It says itself how long it wasn't run: that is so on a busy PC too.
    let script = "
        export const first = () => ({});
        export function changes({ messages }, { kept }) {
          const began = Date.now();
          const rested = began - (kept.ended ?? began);
          if (messages.some(({ open }) => open)) kept.opened ??= rested;
          while (Date.now() - began < 60);
          kept.ended = Date.now();
          return kept.opened === undefined ? { rested } : { rested, opened: kept.opened };
        }";
    let id = begin(&studio, &made, "acme.box", (&brings, script), at);
    let name = |value: &str| format!("pkg.acme.box.{id}.{value}");
    studio.value(&name("rested"), &|v| v.as_u64() >= Some(900));
    let open = json!({ "do": name("open"), "with": {} });
    assert_eq!(studio.ask("POST", "/api/do", &open).0, 202);
    studio.value(&name("opened"), &|v| {
        v.as_u64().is_some_and(|rested| rested < 900)
    });
    studio.stops();
}

/// Two of one plugin to which much comes, with a slow script. One has nothing to show for it, and the other is read all the same.
#[test]
fn one_that_brings_nothing_does_not_keep_another_from_being_read() {
    let made = Made::new("live-two");
    let at = serve(|_, _, stream| {
        let mut socket = tungstenite::accept(stream).expect("a websocket");
        let mut n = 0;
        while tell(&mut socket, &json!({ "last": n })) {
            n += 1;
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    let studio = Studio::start("plugin-live-two", at, "clock");
    let live = json!({ "kind": "websocket", "path": "api/changes" });
    let brings = with_live(
        json!({ "first": { "every": 3600 } }),
        json!({ "nothing": live, "something": live }),
        json!({ "last": {} }),
    );
    let script = "
        const slow = () => { const began = Date.now(); while (Date.now() - began < 60); };
        export const first = () => ({});
        export const nothing = () => { slow(); return {}; };
        export const something = ({ messages }) => { slow(); return messages.at(-1); };";
    let id = begin(&studio, &made, "acme.box", (&brings, script), at);
    studio.value(&format!("pkg.acme.box.{id}.last"), &|v| {
        v.as_u64() >= Some(100)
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

/// Whoever sends a wrong key again and again is locked out by some servers. So it goes out once, however the server says no, also when
/// somebody looks again who didn't for a while.
#[test]
fn a_key_that_may_be_wrong_is_not_sent_again_and_again() {
    let made = Made::new("live-refused");
    let tries = Arc::<Mutex<Vec<String>>>::default();
    let kept = Arc::clone(&tries);
    let at = serve(move |path, _, stream| {
        kept.lock().expect("kept").push(path.to_string());
        if matches!(path, "/api/shut" | "/api/events" | "/api/first") {
            return says(stream, "401 Unauthorized", "");
        }
        let mut socket = tungstenite::accept(stream).expect("a websocket");
        tell(&mut socket, &json!({ "type": "who" }));
        hears(&mut socket);
        if path == "/api/refuses" {
            tell(&mut socket, &json!({ "type": "no" }));
            hears(&mut socket);
        }
        // The other one closes without a word.
    });
    let unseen = [("SIDEGRID_UNSEEN", "2")];
    let studio = Studio::with("plugin-live-refused", at, "clock", &unseen);
    let script = "
        export const first = () => ({});
        export const changes = () => ({ seen: 1 });";
    let socket = |path: &str| json!({ "kind": "websocket", "path": path });
    let signed = |path: &str| json!({ "kind": "websocket", "path": path, "signIn": sign_in() });
    let none = json!({ "every": 3600 });
    let all = [
        ("shut", none.clone(), socket("api/shut")),
        (
            "events",
            none.clone(),
            json!({ "kind": "events", "path": "api/events" }),
        ),
        ("refuses", none.clone(), signed("api/refuses")),
        ("closes", none, signed("api/closes")),
        (
            "first",
            json!({ "every": 3600, "get": { "first": "api/first" } }),
            json!({ "kind": "websocket", "path": "api/never", "after": "first" }),
        ),
    ];
    let mut names = Vec::new();
    for (name, first, live) in &all {
        let brings = with_live(
            json!({ "first": first }),
            json!({ "changes": live }),
            json!({ "seen": {} }),
        );
        let package = format!("acme.{name}");
        let id = begin(&studio, &made, &package, (&brings, script), at);
        names.push(format!("pkg.{package}.{id}.seen"));
    }
    let many = || tries.lock().expect("kept").len();
    studio.wait("each was tried", || (many() >= all.len()).then_some(()));
    // By now nobody has looked for long enough, and then somebody does.
    std::thread::sleep(Duration::from_secs(4));
    // Each is told when a page asks for something, and sees that this one asks for nothing of it.
    let _other = support::Page::open(&studio.server, "clock.day");
    std::thread::sleep(Duration::from_secs(1));
    let _page = support::Page::open(&studio.server, &names.join(","));
    std::thread::sleep(Duration::from_secs(3));
    let mut tried = tries.lock().expect("kept").clone();
    tried.sort();
    let once = ["closes", "events", "first", "refuses", "shut"];
    assert_eq!(tried, once.map(|name| format!("/api/{name}")));
    studio.stops();
}

/// With one ask and four that stay open a wrong key goes out twice: the ask says no, and then the first of the four. A good one opens all.
#[test]
fn a_wrong_key_does_not_go_out_with_each_connection_at_once() {
    let made = Made::new("live-once");
    let tries = Arc::<Mutex<Vec<String>>>::default();
    let (is_good, kept) = (Arc::new(AtomicBool::new(false)), Arc::clone(&tries));
    let good = Arc::clone(&is_good);
    let at = serve(move |path, _, stream| {
        kept.lock().expect("kept").push(path.to_string());
        if !good.load(Ordering::SeqCst) {
            return says(stream, "401 Unauthorized", "");
        }
        if path == "/api/now" {
            return says(stream, "200 OK", "{}");
        }
        let mut socket = tungstenite::accept(stream).expect("a websocket");
        while tell(&mut socket, &json!({ "n": 1 })) {
            std::thread::sleep(Duration::from_millis(200));
        }
    });
    let studio = Studio::start("plugin-live-once", at, "clock");
    let live = |n: usize| json!({ "kind": "websocket", "path": format!("api/live{n}") });
    let brings = with_live(
        json!({ "now": { "every": 3600, "get": { "now": "api/now" } } }),
        json!({ "one": live(1), "two": live(2), "three": live(3), "four": live(4) }),
        json!({ "seen": {} }),
    );
    let script = "
        export const now = () => ({});
        export const one = () => ({ seen: 1 });
        export const two = one, three = one, four = one;";
    let id = begin(&studio, &made, "acme.box", (&brings, script), at);
    let _page = support::Page::open(&studio.server, &format!("pkg.acme.box.{id}.seen"));
    studio.until(&id, "wrong");
    std::thread::sleep(Duration::from_secs(3));
    let tried = tries.lock().expect("kept").clone();
    assert_eq!(tried.len(), 2, "{tried:?}");
    assert_eq!(tried[0], "/api/now");

    is_good.store(true, Ordering::SeqCst);
    let home = json!({ "title": "Home", "for": "acme.box/box", "address": format!("http://{at}"), "secrets": { "key": KEY } });
    let path = format!("/api/connections/{id}");
    assert_eq!(studio.ask("PUT", &path, &home).0, 204);
    studio.wait("all are open", || {
        let tried = tries.lock().expect("kept");
        let is_open = |n: usize| tried[2..].contains(&format!("/api/live{n}"));
        (1..=4).all(is_open).then_some(())
    });
    studio.until(&id, "ok");
    studio.stops();
}

/// What a message brings that isn't what plugin.json says can't be shown. What was there before is old then, and goes.
#[test]
fn a_value_that_no_longer_fits_is_not_shown_as_live() {
    let made = Made::new("live-fits");
    let at = serve(|_, _, stream| {
        let mut socket = tungstenite::accept(stream).expect("a websocket");
        tell(&mut socket, &json!({ "a": 1, "b": 1 }));
        std::thread::sleep(Duration::from_secs(1));
        tell(&mut socket, &json!({ "a": "text", "b": 2 }));
        // Five that are too much for one call.
        let more = "x".repeat(3_500_000);
        for n in 3..8 {
            tell(&mut socket, &json!({ "b": n, "more": more }));
        }
        hears(&mut socket);
    });
    let studio = Studio::start("plugin-live-fits", at, "clock");
    let brings = with_live(
        json!({ "first": { "every": 3600 } }),
        json!({ "changes": { "kind": "websocket", "path": "api/changes", "keep": 2 } }),
        json!({ "a": {}, "b": {} }),
    );
    let script = "
        export const first = () => ({});
        export function changes({ messages }) {
          const { more, ...values } = messages.at(-1);
          return values;
        }";
    let id = begin(&studio, &made, "acme.box", (&brings, script), at);
    let name = |value: &str| format!("pkg.acme.box.{id}.{value}");
    studio.value(&name("a"), &|v| *v == 1);
    studio.value(&name("a"), &Value::is_null);
    studio.value(&name("b"), &|v| *v == 7);
    std::thread::sleep(Duration::from_secs(3));
    studio.value(&name("b"), &|v| *v == 7);
    assert!(!studio.until(&id, "ok").contains("Live connection"));
    studio.stops();
}

/// Tells the server, and no other program, what Windows says when the PC goes to sleep and wakes up, each of it twice.
#[allow(unsafe_code)]
fn wakes(pid: u32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetWindowThreadProcessId, PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND,
        SendMessageW, WM_POWERBROADCAST,
    };
    let class: Vec<u16> = "SidegridSession\0".encode_utf16().collect();
    let mut window = std::ptr::null_mut();
    loop {
        // SAFETY: the name ends with a zero, and the number is written into a local.
        let owner = unsafe {
            let none = std::ptr::null_mut();
            window = FindWindowExW(none, window, class.as_ptr(), std::ptr::null());
            assert!(!window.is_null(), "the server has its window");
            let mut owner = 0;
            GetWindowThreadProcessId(window, &raw mut owner);
            owner
        };
        if owner == pid {
            let (sleeps, wakes) = (PBT_APMSUSPEND, PBT_APMRESUMEAUTOMATIC);
            for says in [sleeps, sleeps, wakes, wakes] {
                // SAFETY: only numbers, to a window of the server that this test started.
                unsafe { SendMessageW(window, WM_POWERBROADCAST, says as usize, 0) };
            }
            return;
        }
    }
}

/// The other side of a connection that events come over can be gone while the PC slept, and nothing says so.
#[test]
fn what_stays_open_is_opened_again_when_the_pc_wakes() {
    let made = Made::new("live-wakes");
    let opened = Arc::<AtomicUsize>::default();
    let counts = Arc::clone(&opened);
    let at = serve(move |_, _, mut stream| {
        let nth = counts.fetch_add(1, Ordering::SeqCst) + 1;
        let _ = stream.read(&mut [0; 8192]);
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close";
        let _ = write!(stream, "{head}\r\n\r\ndata: {{\"nth\":{nth}}}\n\n");
        // Nothing comes any more, and it isn't closed either.
        std::thread::sleep(Duration::from_secs(60));
    });
    let studio = Studio::start("plugin-live-wakes", at, "clock");
    let brings = with_live(
        json!({ "first": { "every": 3600 } }),
        json!({ "changes": { "kind": "events", "path": "api/changes" } }),
        json!({ "nth": {} }),
    );
    let script = "
        export const first = () => ({});
        export const changes = ({ messages }) => ({ nth: messages.at(-1).data.nth });";
    let id = begin(&studio, &made, "acme.box", (&brings, script), at);
    let name = format!("pkg.acme.box.{id}.nth");
    studio.value(&name, &|v| *v == 1);
    wakes(studio.server.child.id());
    studio.value(&name, &|v| *v == 2);
    assert_eq!(opened.load(Ordering::SeqCst), 2);
    studio.stops();
}

/// Two servers whose events cost much to read and say nothing. The other packages go on, and so does the end of the server.
#[test]
fn events_that_say_nothing_hold_nobody() {
    let made = Made::new("live-empty");
    let at = serve(|path, _, mut stream| {
        if path == "/api/now" {
            return says(stream, "200 OK", "{}");
        }
        let _ = stream.read(&mut [0; 8192]);
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close";
        let id = "7".repeat(4_000_000);
        let _ = write!(stream, "{head}\r\n\r\nid: {id}\n");
        while stream.write_all(&[b'\n'; 65536]).is_ok() {}
    });
    let studio = Studio::start("plugin-live-empty", at, "clock");
    let brings = with_live(
        json!({ "first": { "every": 3600 } }),
        json!({ "one": { "kind": "events", "path": "api/one" }, "two": { "kind": "events", "path": "api/two" } }),
        json!({ "seen": {} }),
    );
    let script = "
        export const first = () => ({});
        export const one = () => ({ seen: 1 });
        export const two = () => ({ seen: 1 });";
    begin(&studio, &made, "acme.box", (&brings, script), at);
    std::thread::sleep(Duration::from_secs(1));
    let counts = plugin(
        json!({ "now": { "every": 1, "get": { "now": "api/now" } } }),
        json!({ "count": {} }),
    );
    let script = "export const now = (_, { notes }) => ({ count: notes.n = (notes.n ?? 0) + 1 });";
    let other = begin(&studio, &made, "acme.other", (&counts, script), at);
    let name = format!("pkg.acme.other.{other}.count");
    let began = std::time::Instant::now();
    studio.value(&name, &|v| v.as_u64().is_some_and(|n| n >= 3));
    assert!(
        began.elapsed() < Duration::from_secs(8),
        "{:?}",
        began.elapsed()
    );
    let took = studio.stops();
    assert!(took < Duration::from_secs(4), "{took:?}");
}
