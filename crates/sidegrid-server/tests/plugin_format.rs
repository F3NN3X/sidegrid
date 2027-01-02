//! The less usual things a plugin.json can say, each against a server on this PC: a sign-in by a session, pictures by a pattern, a question
//! that is sent, a form, a refusal that comes with 200, and what pages show now.
use crate::plugin_stand_ins;
use crate::studio;
use crate::support;

use plugin_stand_ins::{Asked, Made, Reply, StandIn, install, no, yes};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use studio::{Studio, which, with};
use support::Page;

const PASSWORD: &str = "a pass&word that stays 4471";
const FORM: &str = "password=a+pass%26word+that+stays+4471&username=me";

/// Lets a moment go by in which something would have happened that must not.
fn a_while() {
    std::thread::sleep(Duration::from_millis(2500));
}

fn session(n: usize) -> String {
    format!("session-{n}-that-nobody-sees")
}

fn body(asked: &Asked) -> &str {
    asked.all.split("\r\n\r\n").nth(1).unwrap_or_default()
}

/// A server that gives a session, and forgets it when `given` counts one more.
fn vault(given: Arc<AtomicUsize>, more: fn(&Asked) -> Reply) -> Arc<StandIn> {
    StandIn::start(move |asked| {
        let now = given.load(Ordering::SeqCst);
        let is_it = asked.header("cookie") == Some(&format!("SID={}", session(now)));
        match asked.path.as_str() {
            "/login" if asked.method == "POST" && body(asked) == FORM => {
                let cookie = format!("SID={}; HttpOnly; Path=/", session(now));
                let head = format!("200 OK\r\nSet-Cookie: other=1\r\nSet-Cookie: {cookie}");
                Some((head, b"Ok.".to_vec()))
            }
            // As qBittorrent says that a password is wrong.
            "/login" => Some(("200 OK".into(), b"Fails.".to_vec())),
            _ if !is_it => no("403 Forbidden"),
            "/api/echo" => yes(&json!({ "you": asked.header("cookie") })),
            _ => more(asked),
        }
    })
}

/// A plugin that signs in by a session.
fn plugin(asks: Value, mut values: Value) -> Value {
    for (name, value) in values.as_object_mut().expect("values") {
        value["label"] = name.as_str().into();
    }
    let login = json!({ "path": "login", "form": { "username": "{user}", "password": "{password}" }, "cookie": "SID" });
    json!({
        "format": 1,
        "connections": [{ "id": "box", "title": "Box", "address": "yours", "example": "http://192.168.1.2:80",
            "auth": { "session": login },
            "fields": [{ "type": "text", "id": "user", "title": "User", "default": "me" },
                { "type": "secret", "id": "password", "title": "Password" }] }],
        "asks": asks, "values": values
    })
}

fn at_box(server: &StandIn, password: &str) -> Value {
    json!({ "for": "acme.box/box", "title": "Home", "address": server.url(), "secrets": { "password": password } })
}

fn logins(server: &StandIn) -> usize {
    server.count("/login")
}

#[test]
fn a_session_is_got_renewed_once_and_told_to_nobody() {
    let made = Made::new("session");
    let given = Arc::<AtomicUsize>::default();
    let server = vault(Arc::clone(&given), |_| yes(&json!({ "n": 1 })));
    let studio = Studio::start("plugin-session", server.at, "clock");
    let brings = plugin(
        json!({ "now": { "every": 1, "get": { "now": "api/now" }, "then": { "echo": "api/echo" } } }),
        json!({ "seen": { "type": "text" }, "more": { "type": "text" }, "count": {} }),
    );
    let script = "export const now = async (got, more) => { more.notes.n = (more.notes.n ?? 0) + 1; return {
        seen: await more.ask('echo', {}).then(JSON.stringify, () => 'nothing'), more: JSON.stringify([got, more]), count: more.notes.n }; };";
    let file = made.package("acme.box", "acme", "1.0.0", (&brings, script));
    install(&studio, &made, &file);
    assert!(studio.attempt(&at_box(&server, PASSWORD)).0);
    let before = logins(&server);
    let home = studio.add(&at_box(&server, PASSWORD));
    let of = |name: &str| format!("pkg.acme.box.{home}.{name}");
    let runs = |n: u64| studio.value(&of("count"), &|v| v.as_u64() >= Some(n));
    runs(3);
    assert_eq!(logins(&server), before + 1);
    studio.value(&of("seen"), &|v| *v == "nothing");
    assert!(
        studio
            .until(&home, "ok")
            .contains("contained the access key")
    );

    // The server forgets it: one more sign-in, and what was asked is asked again. Nothing is missed.
    given.store(1, Ordering::SeqCst);
    let count = studio.get(&format!("/api/values/now?names={}", of("count")));
    runs(count["set"][of("count")].as_u64().expect("a number") + 3);
    assert_eq!(logins(&server), before + 2);

    // One that isn't taken is tried once, however often it is read: a server locks out who tries again and again.
    let wrong = StandIn::start(|_| Some(("200 OK".into(), b"Fails.".to_vec())));
    let other = studio.add(&at_box(&wrong, "not the password"));
    assert!(studio.until(&other, "wrong").contains("lock you out"));
    a_while();
    assert_eq!((logins(&wrong), wrong.asked().len()), (1, 1));

    // Without a password there is no sign-in, and it is asked as it is.
    let open = StandIn::start(|_| yes(&json!({ "n": 1 })));
    let mut plain = at_box(&open, "");
    plain["secrets"] = json!({});
    let plain = studio.add(&plain);
    studio.until(&plain, "ok");
    assert_eq!(logins(&open), 0);
    assert!(open.asked().iter().all(|a| a.header("cookie").is_none()));

    // Neither the password nor a session is in anything that was answered, noted or written.
    let (first, second) = (session(0), session(1));
    let keys = [PASSWORD, "pass%26word", &first, &second];
    studio.value(&of("more"), &|v| {
        v.as_str()
            .is_some_and(|all| all.contains("\"user\":\"me\""))
    });
    let heard = studio.heard.lock().expect("kept").clone();
    assert_eq!(which(&heard, &keys).next(), None);
    let mut found = Vec::new();
    assert!(with(&studio.server.root, &keys, &mut found) > 3);
    assert_eq!(found, [""; 0]);
    studio.stops();
}

/// All cookies that are named go along, only to that server, and nobody is told any of them. One that is missing is no sign-in.
#[test]
fn a_session_of_several_cookies_goes_along_whole_and_is_told_to_nobody() {
    const SEAL: &str = "a-seal-that-nobody-sees";
    let made = Made::new("cookies");
    let given = Arc::<AtomicUsize>::default();
    let kept = Arc::clone(&given);
    let server = StandIn::start(move |asked| {
        let now = session(kept.load(Ordering::SeqCst));
        let all = format!("SID={now}; seal={SEAL}");
        match asked.path.as_str() {
            "/login" => no(&format!(
                "200 OK\r\nSet-Cookie: seal={SEAL}; Path=/; Secure\r\nSet-Cookie: other=1\r\nSet-Cookie: SID={now}; HttpOnly"
            )),
            _ if asked.header("cookie") != Some(&all) => no("401 Unauthorized"),
            "/api/seal" => yes(&json!({ "you": format!("is {SEAL}") })),
            "/api/away" => no("302 Found\r\nLocation: http://localhost:1/away"),
            _ => yes(&json!({ "n": 1 })),
        }
    });
    let half = StandIn::start(|asked| match asked.path.as_str() {
        "/login" => no(&format!("200 OK\r\nSet-Cookie: SID={}", session(0))),
        _ => yes(&json!({ "n": 1 })),
    });
    let studio = Studio::start("plugin-cookies", server.at, "clock");
    let mut brings = plugin(
        json!({ "now": { "every": 1, "get": { "now": "api/now" }, "then": { "seal": "api/seal" } } }),
        json!({ "seen": { "type": "text" }, "count": {} }),
    );
    brings["connections"][0]["auth"]["session"]["cookie"] = json!(["SID", "seal"]);
    let script = "export const now = async (got, more) => { more.notes.n = (more.notes.n ?? 0) + 1; return {
        seen: await more.ask('seal', {}).then(JSON.stringify, () => 'nothing') + JSON.stringify([got, more]), count: more.notes.n }; };";
    let file = made.package("acme.box", "acme", "1.0.0", (&brings, script));
    install(&studio, &made, &file);
    let home = studio.add(&at_box(&server, PASSWORD));
    let of = |name: &str| format!("pkg.acme.box.{home}.{name}");
    studio.value(&of("count"), &|v| v.as_u64() >= Some(3));
    studio.value(&of("seen"), &|v| {
        v.as_str().is_some_and(|all| all.starts_with("nothing"))
    });
    assert_eq!(logins(&server), 1);
    // The server forgets one of them.
    given.store(1, Ordering::SeqCst);
    studio.wait("it signs in again", || (logins(&server) == 2).then_some(()));
    studio.value(&of("count"), &|v| v.as_u64() >= Some(6));

    let other = studio.add(&at_box(&half, PASSWORD));
    assert!(studio.until(&other, "wrong").contains("lock you out"));
    assert_eq!((logins(&half), half.asked().len()), (1, 1));
    assert!(studio.log("no cookie \"seal\"") > 0);
    assert!(studio.until(&home, "ok").contains("the cookie \"seal\""));

    let (first, second) = (session(0), session(1));
    let keys = [PASSWORD, SEAL, &first, &second];
    let heard = studio.heard.lock().expect("kept").clone();
    assert_eq!(which(&heard, &keys).next(), None);
    let mut found = Vec::new();
    assert!(with(&studio.server.root, &keys, &mut found) > 3);
    assert_eq!(found, [""; 0]);
    studio.stops();
}

/// A day of readings comes through the script's own process, once: not again after a new start, and nothing that doesn't belong there.
#[test]
fn older_readings_are_handed_over_once() {
    const EACH: u64 = 30;
    let now = || {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        now.expect("a time").as_secs()
    };
    let made = Made::new("earlier");
    let began = now();
    let server = StandIn::start(move |asked| match asked.path.as_str() {
        "/api/past" => {
            // The newest first, one in the future, and one from long ago.
            let all = (1..24 * 3600 / EACH).map(|n| json!({ "t": began - n * EACH, "load": 40 }));
            let odd = [began + 3600, 1000].map(|t| json!({ "t": t, "load": 99 }));
            yes(&all.chain(odd).collect())
        }
        _ => yes(&json!({ "n": 5 })),
    });
    let mut studio = Studio::start("plugin-earlier", server.at, "clock");
    let brings = json!({
        "format": 1,
        "connections": [{ "id": "box", "title": "Box", "address": "yours", "example": "http://192.168.1.2:80" }],
        "asks": { "now": { "every": 1, "get": { "now": "api/now" } },
            "past": { "every": 1, "earlier": EACH, "get": { "all": "api/past" } } },
        "values": { "load": { "label": "Load", "history": true }, "plain": { "label": "Plain" },
            "disks": { "label": "Disks", "type": "list", "key": "id",
                "fields": { "id": { "type": "id" }, "used": { "history": true } } } }
    });
    let script = "export const now = ({ now }) => ({ load: now.n, plain: 1, disks: [{ id: 'sda', used: 7 }] });
        export const past = ({ all }) => { const own = all.map(({ t, load }) => [t * 1000, load]);
            return { load: own, 'disks.sda.used': own, plain: own, 'disks.gone.used': own }; };";
    let file = made.package("acme.box", "acme", "1.0.0", (&brings, script));
    install(&studio, &made, &file);
    let home = json!({ "for": "acme.box/box", "title": "Home", "address": server.url() });
    let home = studio.add(&home);
    let past = |studio: &Studio, name: &str| {
        let name = format!("pkg.acme.box.{home}.{name}");
        studio.get(&format!("/api/history?name={name}&span=1440"))
    };
    for name in ["load", "disks.sda.used"] {
        let read = studio.wait("the older readings are there", || {
            Some(past(&studio, name)).filter(|read| read["max"] == 40.0)
        });
        let points = read["points"].as_array().expect("points");
        assert!(points.len() > 500, "{}", points.len());
        assert!(points.iter().all(|p| !p[2].is_null()), "no gap");
    }
    assert_eq!(server.count("/api/past"), 1);
    assert!(studio.log("keeps no history") > 0 && studio.log("in the future") > 0);

    studio.restart(server.at, "clock", &[]);
    studio.value(&format!("pkg.acme.box.{home}.load"), &|v| *v == 5);
    a_while();
    assert_eq!(server.count("/api/past"), 1);
    assert_eq!(past(&studio, "load")["max"], 40.0);
    assert_eq!(past(&studio, "disks.gone.used")["points"], json!([]));
    assert!(studio.log("no reading now") > 0);
    studio.stops();
}

/// What is wrong now is said, and not that older readings can't be used, whatever their ask is called.
#[test]
fn older_readings_that_cannot_be_used_hide_no_real_fault() {
    let made = Made::new("unusable");
    let server = StandIn::start(|asked| match asked.path.as_str() {
        // Seconds, where milliseconds are wanted.
        "/api/past" => yes(&json!([[1_767_225_600, 1]])),
        _ => no("404 Not Found"),
    });
    let studio = Studio::start("plugin-unusable", server.at, "clock");
    let brings = json!({
        "format": 1,
        "connections": [{ "id": "box", "title": "Box", "address": "yours", "example": "http://192.168.1.2:80" }],
        "asks": { "history": { "every": 1, "earlier": 60, "get": { "all": "api/past" } },
            "now": { "every": 60, "get": { "now": "api/now" } } },
        "values": { "load": { "label": "Load", "history": true } }
    });
    let script = "export const now = ({ now }) => ({ load: now.n });
        export const history = ({ all }) => ({ load: all });";
    let file = made.package("acme.box", "acme", "1.0.0", (&brings, script));
    install(&studio, &made, &file);
    let home = json!({ "for": "acme.box/box", "title": "Home", "address": server.url() });
    let home = studio.add(&home);
    let before = studio.until(&home, "wrong");
    studio.wait("the older readings are looked at", || {
        (studio.log("in the future") > 0).then_some(())
    });
    a_while();
    assert_eq!(studio.until(&home, "wrong"), before);
    assert!(!before.contains("lder readings"), "{before}");
    studio.stops();
}

/// Whatever a server says to a name and a password that aren't right, it hears them once.
#[test]
fn a_wrong_password_is_not_sent_again_and_again() {
    let made = Made::new("wrong");
    // It gives everybody a session with every answer, and says no only to what is asked with it.
    let polite = StandIn::start(|asked| {
        let cookie =
            "Set-Cookie: SID=deleted; Max-Age=0\r\nSet-Cookie: SID=for-anybody-at-all; Path=/";
        let status = match asked.path.as_str() {
            "/login" => "200 OK",
            _ => "403 Forbidden",
        };
        Some((format!("{status}\r\n{cookie}"), b"{}".to_vec()))
    });
    let studio = Studio::start("plugin-wrong", polite.at, "clock");
    let brings = plugin(
        json!({ "now": { "every": 1, "get": { "now": "api/now" } } }),
        json!({ "count": {} }),
    );
    let script = "export const now = ({ now }) => ({ count: now.n });";
    let file = made.package("acme.box", "acme", "1.0.0", (&brings, script));
    install(&studio, &made, &file);
    studio.add(&at_box(&polite, "not the password"));

    let gone = "\r\nSet-Cookie: SID=deleted; Max-Age=0";
    let mut all = Vec::new();
    for status in [
        "200 OK",
        "302 Found\r\nLocation: /login?wrong",
        "401 Unauthorized\r\nSet-Cookie: SID=not-a-session",
        "404 Not Found",
        "423 Locked",
        "429 Too Many Requests\r\nRetry-After: 1",
        "500 Internal Server Error",
        "503 Service Unavailable\r\nRetry-After: 1",
    ] {
        let server = StandIn::start(move |_| Some((format!("{status}{gone}"), Vec::new())));
        let id = studio.add(&at_box(&server, "not the password"));
        all.push((status, id, server));
    }
    // Signed in, and sent on to a page that nobody asks for.
    let moves = StandIn::start(|asked| match asked.path.as_str() {
        "/login" => no("302 Found\r\nLocation: /home\r\nSet-Cookie: SID=a-real-session"),
        "/api/now" if asked.header("cookie") == Some("SID=a-real-session") => {
            yes(&json!({ "n": 3 }))
        }
        _ => no("404 Not Found"),
    });
    let home = studio.add(&at_box(&moves, PASSWORD));
    studio.value(&format!("pkg.acme.box.{home}.count"), &|v| *v == 3);
    assert_eq!(moves.count("/home"), 0);

    studio.wait("it is asked again", || {
        (polite.count("/api/now") >= 3).then_some(())
    });
    assert_eq!(logins(&polite), 1);
    for (status, id, server) in &all {
        // One that isn't ready says nothing of the password.
        let says = match status.starts_with("503") {
            true => "not ready",
            false => "lock you out",
        };
        assert!(studio.until(id, "wrong").contains(says), "{status}");
        assert_eq!((logins(server), server.asked().len()), (1, 1), "{status}");
    }
    studio.stops();
}

/// The session stands in the answer and goes along as plugin.json says. That it is over comes with 200. An empty token sends no header.
#[test]
fn a_session_can_be_a_value_and_an_empty_token_is_not_sent() {
    let made = Made::new("value");
    let given = Arc::<AtomicUsize>::default();
    let kept = Arc::clone(&given);
    let server = StandIn::start(move |asked| {
        let now = session(kept.load(Ordering::SeqCst));
        if asked.path == "/auth" {
            assert_eq!(body(asked), json!({ "passwd": PASSWORD }).to_string());
            return yes(&json!({ "data": { "sid": now } }));
        }
        let is_it = asked.path == format!("/size?a=1&_sid={now}")
            && asked.header("x-session") == Some(&format!("is {now}"));
        match is_it {
            true => yes(&json!({ "n": 7 })),
            false => yes(&json!({ "error": { "code": 119 } })),
        }
    });
    let bare = StandIn::start(|_| yes(&json!({ "n": 8 })));
    let studio = Studio::start("plugin-value", server.at, "clock");
    let mut brings = plugin(
        json!({ "size": { "every": 1, "connection": "box", "get": { "size": "size?a=1" } },
            "open": { "every": 1, "connection": "open", "get": { "size": "size" } } }),
        json!({ "size": {} }),
    );
    brings["connections"][0]["auth"] = json!({ "session": { "path": "auth", "body": { "passwd": "{password}" }, "at": "data.sid",
        "query": { "_sid": "{session}" }, "headers": { "X-Session": "is {session}" }, "ended": { "at": "error.code", "is": [106, 119] } } });
    let mut open = brings["connections"][0].clone();
    (open["id"], open["auth"]) = ("open".into(), json!({ "bearer": "password" }));
    brings["connections"]
        .as_array_mut()
        .expect("connections")
        .push(open);
    let script =
        "export const size = ({ size }) => ({ size: size.n ?? -1 }); export const open = size;";
    let file = made.package("acme.box", "acme", "1.0.0", (&brings, script));
    install(&studio, &made, &file);
    let mut home = at_box(&server, PASSWORD);
    home["address"] = server.url().into();
    let home = studio.add(&home);
    let size = format!("pkg.acme.box.{home}.size");
    studio.value(&size, &|v| *v == 7);
    given.store(1, Ordering::SeqCst);
    studio.wait("it signs in again", || {
        (server.count("/auth") == 2).then_some(())
    });
    a_while();
    studio.value(&size, &|v| *v == 7);
    assert_eq!(server.count("/auth"), 2);

    let plain = json!({ "for": "acme.box/open", "title": "Open", "address": bare.url() });
    let plain = studio.add(&plain);
    studio.value(&format!("pkg.acme.box.{plain}.size"), &|v| *v == 8);
    let asked = bare.asked();
    assert!(asked.iter().all(|a| a.header("authorization").is_none()));
    studio.stops();
}

fn library(asked: &Asked) -> Reply {
    let png = b"\x89PNG\r\n\x1a\n and what is in it".to_vec();
    match (asked.method.as_str(), asked.path.as_str(), body(asked)) {
        ("GET", "/api/items/a%20b/cover?size=300", _) => Some(("200 OK".into(), png)),
        ("POST", "/api/report", r#"{"query":"SELECT 1","who":"me"}"#) => yes(&json!({ "n": 5 })),
        ("POST", "/api/pause", "ids=a%26b") => yes(&json!({ "status": true })),
        ("POST", "/api/pause", "ids=echo&why=x") => {
            yes(&json!({ "status": false, "error": asked.header("cookie") }))
        }
        ("POST", "/api/pause", _) => {
            yes(&json!({ "status": false, "error": "It is locked\u{202e}" }))
        }
        ("GET", path, _) if path.starts_with("/api/parts/") => yes(&json!({ "n": path })),
        _ => no("404 Not Found"),
    }
}

#[test]
fn a_pattern_a_question_that_is_sent_a_form_and_what_pages_show() {
    let made = Made::new("format");
    let server = vault(Arc::default(), library);
    let studio = Studio::start("plugin-format", server.at, "clock");
    let mut brings = plugin(
        json!({ "now": { "every": 60, "get": { "report":
                { "path": "api/report", "method": "POST", "body": { "query": "SELECT 1", "who": "{user}" } } } },
            "parts": { "every": 60, "watches": ["parts.*", "more.*"], "then": { "parts": "api/parts/{item}" } } }),
        json!({ "report": {}, "told": { "type": "text" }, "parts.*": { "type": "text" }, "more.*": { "type": "text" },
            "covers": { "type": "list", "key": "id", "fields": { "id": { "type": "id" }, "cover": { "type": "picture" } } } }),
    );
    brings["pictures"] = json!(["api/items/*/cover?size=300"]);
    brings["commands"] = json!({ "pause": { "title": "Pause", "with": { "item": { "type": "text", "required": true }, "why": "text" },
        "send": { "method": "POST", "path": "api/pause", "form": { "ids": "{item}", "why": "{why}" } },
        "done": { "at": "status", "is": true, "why": "error" } } });
    let named = [
        "api/items/a%20b/cover?size=300",
        "api/items/a/b/cover?size=300",
        "api/items/a%2Fb/cover?size=300",
        "api/items/a%252Fb/cover?size=300",
        "api/items/a%5Cb/cover?size=300",
        "api/items/../cover?size=300",
        "api/items/%2e%2e/cover?size=300",
        "api/items/..;/cover?size=300",
        "api/items//cover?size=300",
        "api/items/a%3Fb/cover?size=300",
        "api/items/a/cover",
        "api/items/a/cover?size=300&more=1",
        "api/items/a/cover?size=300#x",
        "api/other/a/cover?size=300",
        "api/items/a/cover/more?size=300",
        "https://evil.example/api/items/a/cover?size=300",
        "//evil.example/api/items/a/cover?size=300",
    ];
    let script = format!(
        "export const now = ({{ report }}) => ({{ report: report.n, covers: {}.map((cover, id) => ({{ id: id + 1, cover }})) }});
        export async function parts(_, {{ ask, watched }}) {{
            const shown = {{ told: JSON.stringify(watched) }};
            for (const item of watched['parts.*']) shown[`parts.${{item}}`] = (await ask('parts', {{ item }})).n;
            return shown;
        }}",
        json!(named)
    );
    let file = made.package("acme.box", "acme", "1.0.0", (&brings, &script));
    let offer = install(&studio, &made, &file);
    let asks = offer.to_string();
    assert!(
        asks.contains("Sends POST requests to api/report with data"),
        "{asks}"
    );
    let home = studio.add(&at_box(&server, PASSWORD));
    let of = |name: &str| format!("pkg.acme.box.{home}.{name}");
    studio.value(&of("report"), &|v| *v == 5);

    // Only the first is one whole part and nothing else.
    let covers = studio.get(&format!("/api/values/now?names={}", of("covers")));
    let covers = covers["set"][of("covers")]
        .as_array()
        .expect("rows")
        .clone();
    assert_eq!(covers.len(), named.len());
    for (row, named) in covers.iter().zip(named).skip(1) {
        assert_eq!(row["cover"], Value::Null, "{named}");
    }
    let cover = covers[0]["cover"].as_str().expect("an address here");
    let got = studio.server.as_app("GET", cover, &[], b"");
    assert_eq!(
        (got.status, got.header("content-type")),
        (200, Some("image/png"))
    );

    // A form, and what the server says when it answers with 200 and did nothing.
    let pause = |with: Value| {
        studio.ask(
            "POST",
            "/api/do",
            &json!({ "do": of("pause"), "with": with }),
        )
    };
    assert_eq!(pause(json!({ "item": "a&b" })).0, 202);
    let (status, said) = pause(json!({ "item": "other" }));
    assert!(
        status == 502 && said.to_string().contains("\"It is locked\""),
        "{said}"
    );
    let (status, said) = pause(json!({ "item": "echo", "why": "x" }));
    assert!(
        status == 502 && said.to_string().contains("Server rejected the request"),
        "{said}"
    );

    // What pages show now is told at once, of its own values and once each. A page that asks for all shows none of it.
    studio.value(&of("told"), &|v| *v == r#"{"more.*":[],"parts.*":[]}"#);
    let _all = Page::open(&studio.server, "*");
    let names = ["parts.i-1", "more.i-1", "more.i-2", "report", "parts.UP"].map(of);
    let other = "pkg.acme.box.other.parts.i-3".to_string();
    let _page = Page::open(&studio.server, &format!("{},{other}", names.join(",")));
    studio.value(&of("told"), &|v| {
        *v == r#"{"more.*":["i-1","i-2"],"parts.*":["i-1"]}"#
    });
    studio.value(&of("parts.i-1"), &|v| *v == "/api/parts/i-1");
    a_while();
    assert_eq!(server.count("/api/parts/"), 1);
    studio.stops();
}
