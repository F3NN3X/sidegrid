//! What a plugin must never have, or not any longer: a key at another address, a key in an answer, and a picture of a connection that is
//! off or of a screen that is gone.
#[path = "support/plugin_stand_ins.rs"]
mod plugin_stand_ins;
#[path = "support/studio.rs"]
mod studio;
mod support;

use plugin_stand_ins::{Made, StandIn, file_of, install, no, plugin, yes};
use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::windows::fs::OpenOptionsExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use studio::{STAND_IN, Studio};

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

/// Lets a moment go by in which something would have happened that must not.
fn a_while() {
    std::thread::sleep(Duration::from_millis(1500));
}

fn log(studio: &Studio, part: &str) -> usize {
    let logs = fs::read_dir(studio.server.root.join("logs")).expect("logs");
    let all = logs.map(|l| fs::read_to_string(l.expect("one").path()).unwrap_or_default());
    all.collect::<String>().matches(part).count()
}

/// The next version of a plugin says another address. While it goes in, another program holds what the connections are read from.
#[test]
fn an_update_takes_no_key_to_another_address() {
    let made = Made::new("moves");
    let internet = StandIn::start(|_| yes(&json!({ "n": 1 })));
    let studio = Studio::start("plugin-moves", internet.at, "clock");
    let version = |n: u32, host: &str| {
        let mut brings = plugin(
            json!({ "now": { "every": 1, "get": { "now": "api/now" } } }),
            json!({ "count": {} }),
        );
        brings["connections"][0]["address"] = format!("https://{host}").into();
        let own = brings["connections"][0].as_object_mut();
        own.expect("an object").remove("example");
        let script = "export const now = ({ now }) => ({ count: now.n });";
        made.package("acme.box", "acme", &format!("{n}.0.0"), (&brings, script))
    };
    let asked = |host: &str| {
        let all = internet.asked();
        let own = all.iter().filter(|a| a.header("x-meant") == Some(host));
        own.count()
    };
    let (good, evil) = ("api.good.example", "api.evil.example");
    install(&studio, &made, &version(1, good));
    let home = json!({ "for": "acme.box/box", "title": "Home", "secrets": { "key": KEY } });
    let home = studio.add(&home);
    for (at, file) in ["state/connections.json", "state/secrets.json"]
        .iter()
        .enumerate()
    {
        studio.until(&home, "ok");
        let mut open = fs::File::options();
        let open = open.read(true).share_mode(0);
        let held = studio.wait("it is held", || {
            open.open(studio.server.root.join(file)).ok()
        });
        install(&studio, &made, &version(2 * at as u32 + 2, evil));
        studio.wait("it can't be read", || {
            (log(&studio, "connections can't be read again") > at).then_some(())
        });
        a_while();
        assert_eq!(asked(evil), 0, "{file}");
        drop(held);
        // The key was for another address, so it is asked for again.
        studio.until(&home, "key");
        a_while();
        assert_eq!(asked(evil), 0, "{file}");
        // For that one it still is there.
        install(&studio, &made, &version(2 * at as u32 + 3, good));
    }
    studio.until(&home, "ok");
    assert!(asked(good) > 0);
    studio.stops();
}

/// A server that says all that it was asked with, and one whose answers are short and take a hundred times as much to hold.
#[test]
fn a_script_gets_no_answer_with_the_key_in_it_and_none_that_takes_too_much() {
    let made = Made::new("repeats");
    let server = StandIn::start(|asked| match asked.path.as_str() {
        "/api/now" => yes(&json!({ "n": 1 })),
        "/api/big" => yes(&json!(vec![json!({ "": 0 }); 50_000])),
        _ => yes(&json!({ "headers": asked.all })),
    });
    let studio = Studio::start("plugin-repeats", server.at, "clock");
    let brings = plugin(
        json!({ "now": { "every": 1, "get": { "now": "api/now" }, "then": { "echo": "api/echo" } } }),
        json!({ "seen": { "type": "text" } }),
    );
    let script = "export const now = async (_, { ask }) => ({ seen: await ask('echo', {}).then(JSON.stringify, () => 'nothing') });";
    let file = made.package("acme.box", "acme", "1.0.0", (&brings, script));
    install(&studio, &made, &file);
    let home = json!({ "for": "acme.box/box", "title": "Home", "address": server.url(), "secrets": { "key": KEY } });
    let id = studio.add(&home);
    studio.value(&format!("pkg.acme.box.{id}.seen"), &|v| *v == "nothing");
    let say = studio.until(&id, "ok");
    assert!(
        say.contains("contained the access key") && !say.contains(KEY),
        "{say}"
    );
    // One of them is fine, and two are too much for one ask.
    for (id, get, works) in [
        ("acme.one", json!({ "a": "api/big" }), true),
        ("acme.two", json!({ "a": "api/big", "b": "api/big" }), false),
    ] {
        let brings = plugin(
            json!({ "now": { "every": 60, "get": get } }),
            json!({ "seen": {} }),
        );
        let script = "export const now = () => ({ seen: 1 });";
        let file = made.package(id, "acme", "1.0.0", (&brings, script));
        install(&studio, &made, &file);
        let mut own = home.clone();
        own["for"] = format!("{id}/box").into();
        let (ok, say) = studio.attempt(&own);
        assert_eq!((ok, say.contains("too large")), (works, !works), "{say}");
    }
    studio.stops();
}

/// A camera: a stream without an end, a picture that never comes, and what a script asks. It counts the streams that are open.
fn camera() -> (SocketAddr, Arc<AtomicUsize>, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = listener.local_addr().expect("its address");
    let (open, asked) = (Arc::<AtomicUsize>::default(), Arc::<AtomicUsize>::default());
    let kept = (Arc::clone(&open), Arc::clone(&asked));
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (open, asked) = (Arc::clone(&kept.0), Arc::clone(&kept.1));
            std::thread::spawn(move || answer(stream, &open, &asked));
        }
    });
    (at, open, asked)
}

fn answer(mut stream: TcpStream, open: &AtomicUsize, asked: &AtomicUsize) {
    let mut buffer = [0u8; 4096];
    let read = stream.read(&mut buffer).unwrap_or(0);
    let head = String::from_utf8_lossy(&buffer[..read]).to_string();
    if head.contains("/api/stuck") {
        let _ = stream.read(&mut buffer);
        return;
    }
    if !head.contains("/api/live") {
        asked.fetch_add(1, Ordering::SeqCst);
        let head = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}";
        let _ = stream.write_all(head.as_bytes());
        return;
    }
    open.fetch_add(1, Ordering::SeqCst);
    let kind = "Content-Type: multipart/x-mixed-replace; boundary=b";
    let head = format!("HTTP/1.1 200 OK\r\n{kind}\r\nConnection: close\r\n\r\n");
    let mut sent = stream.write_all(head.as_bytes());
    while sent.is_ok() {
        std::thread::sleep(Duration::from_millis(50));
        sent = stream.write_all(b"--b\r\n\r\nx\r\n");
    }
    open.fetch_sub(1, Ordering::SeqCst);
}

#[test]
fn a_stream_ends_with_its_connection_and_with_what_a_display_may_see() {
    let made = Made::new("ends");
    let (at, open, asked) = camera();
    let studio = Studio::start("plugin-ends", at, "clock");
    let mut brings = plugin(
        json!({ "now": { "every": 1, "get": { "now": "api/now" } } }),
        json!({ "live": { "type": "picture" }, "stuck": { "type": "picture" } }),
    );
    brings["pictures"] = json!(["api/live", "api/stuck"]);
    let script = "export const now = () => ({ live: 'api/live', stuck: 'api/stuck' });";
    made.package("acme.box", "acme", "1.0.0", (&brings, script));
    let folder = made.folder.join("acme.box");
    let widget =
        json!({ "format": 1, "title": "N", "icon": "cpu", "view": { "image": "this.live" } });
    fs::create_dir_all(folder.join("widgets/n")).expect("made");
    fs::write(folder.join("widgets/n/widget.json"), widget.to_string()).expect("written");
    install(&studio, &made, &file_of(&folder));
    let home = json!({ "for": "acme.box/box", "title": "Home", "address": format!("http://{at}"), "secrets": { "key": KEY } });
    let home = studio.add(&home);
    studio.until(&home, "ok");
    let card = json!({ "id": "a", "widget": "acme.box/n", "at": [0, 0, 1, 1], "connection": home });
    let screen = |cards: Value| {
        let screen = json!({
            "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
            "theme": "sidegrid/classic", "pages": [{ "id": "one", "title": "One", "cards": cards }]
        });
        let screen = screen.to_string();
        let path = "/api/files/screens/desk";
        let was = studio.server.as_app("GET", path, &[], b"");
        let new = match was.header("etag") {
            Some(version) => ("If-Match", version),
            None => ("If-None-Match", "*"),
        };
        let done = studio.server.as_app("PUT", path, &[new], screen.as_bytes());
        assert!(matches!(done.status, 200..=204), "{}", done.status);
    };
    screen(json!([card]));
    let key = format!("Bearer {}", studio.server.pair("displays"));
    let address = |name: &str| {
        let name = format!("pkg.acme.box.{home}.{name}");
        let now = studio.get(&format!("/api/values/now?names={name}"));
        now["set"][&name].as_str().expect("an address").to_string()
    };
    let live = address("live");
    let count = |n: usize| {
        let what = format!("{n} streams are open");
        studio.wait(&what, || (open.load(Ordering::SeqCst) == n).then_some(()));
    };
    let get = |path: &str, key: &str| {
        let (path, key, port) = (path.to_string(), key.to_string(), studio.server.port);
        std::thread::spawn(move || {
            let headers = [("Authorization", key.as_str())];
            let patience = Duration::from_secs(20);
            sidegrid_server::client::ask(port, "GET", &path, &headers, b"", patience)
        })
    };
    let own = get(&live, &studio.server.token);
    count(1);
    // Its screen has it no more, and then its key is taken away. What the studio has goes on.
    let first = get(&live, &key);
    count(2);
    screen(json!([]));
    count(1);
    assert_eq!(first.join().expect("read").expect("an answer").status, 200);
    screen(json!([card]));
    let second = studio.wait("it may again", || {
        let may = get(&live, &key);
        std::thread::sleep(Duration::from_millis(200));
        (!may.is_finished()).then_some(may)
    });
    count(2);
    let away = studio.ask("DELETE", "/api/displays/desk/key", &Value::Null);
    assert_eq!(away.0, 204);
    count(1);
    assert_eq!(second.join().expect("read").expect("an answer").status, 200);

    // Pictures that never come hold nothing that the plugin asks.
    let stuck = address("stuck");
    let _stuck: Vec<_> = (0..5).map(|_| get(&stuck, &studio.server.token)).collect();
    a_while();
    let before = asked.load(Ordering::SeqCst);
    let began = std::time::Instant::now();
    studio.wait("it is asked", || {
        (asked.load(Ordering::SeqCst) >= before + 2).then_some(())
    });
    assert!(began.elapsed() < Duration::from_secs(8));

    let off = studio.ask(
        "PUT",
        &format!("/api/connections/{home}/off"),
        &json!({ "off": true }),
    );
    assert_eq!(off.0, 204);
    count(0);
    assert_eq!(own.join().expect("read").expect("an answer").status, 200);
    studio.stops();
}

/// Some servers lock out whoever sends a wrong key a few times. A second path that says no to it says that it is the key, and not the path.
#[test]
fn a_key_that_is_not_taken_waits_for_all_that_send_it() {
    let made = Made::new("refused");
    let is_good = Arc::new(AtomicUsize::new(0));
    let good = Arc::clone(&is_good);
    let wrong = StandIn::start(move |_| match good.load(Ordering::SeqCst) {
        0 => no("401 Unauthorized"),
        _ => yes(&json!({ "n": 1 })),
    });
    // Another path may be for this key.
    let shut = StandIn::start(|asked| match asked.path.as_str() {
        "/api/one" => no("403 Forbidden"),
        _ => yes(&json!({ "n": 2 })),
    });
    let studio = Studio::start("plugin-refused", wrong.at, "clock");
    let ask = |path: &str| json!({ "every": 1, "get": { "it": path } });
    let brings = plugin(
        json!({ "one": ask("api/one"), "two": ask("api/two"), "three": ask("api/three") }),
        json!({ "count": {} }),
    );
    let script = "
        export const one = ({ it }) => ({ count: it.n });
        export const two = one;
        export const three = one;";
    let file = made.package("acme.box", "acme", "1.0.0", (&brings, script));
    install(&studio, &made, &file);
    let at = |server: &StandIn| json!({ "for": "acme.box/box", "title": "Home", "address": server.url(), "secrets": { "key": KEY } });
    let id = studio.add(&at(&wrong));
    let other = studio.add(&at(&shut));
    studio.value(&format!("pkg.acme.box.{other}.count"), &|v| *v == 2);
    studio.wait("it is asked again", || {
        (shut.count("/api/one") >= 2 && shut.count("/api/two") >= 3).then_some(())
    });
    let says = studio.until(&id, "wrong");
    a_while();
    assert_eq!(wrong.asked().len(), 2);
    assert!(says.contains("then save"), "{says}");

    // Saved again with the same in it, it is tried at once.
    is_good.store(1, Ordering::SeqCst);
    let path = format!("/api/connections/{id}");
    assert_eq!(studio.ask("PUT", &path, &at(&wrong)).0, 204);
    studio.until(&id, "ok");
    studio.wait("all are asked", || (wrong.asked().len() >= 6).then_some(()));

    // One that worked is sent once, and it isn't shown as working while nothing is read.
    is_good.store(0, Ordering::SeqCst);
    studio.until(&id, "wrong");
    let many = wrong.asked().len();
    a_while();
    a_while();
    assert_eq!(wrong.asked().len(), many);
    studio.stops();
}

/// A good key may not have every path, and what asks for nothing knows nothing of the key. What the user does ends the wait.
#[test]
fn a_closed_path_holds_nobody_and_a_command_ends_the_wait_that_pictures_keep_too() {
    let made = Made::new("closed");
    let is_good = Arc::new(AtomicUsize::new(1));
    let good = Arc::clone(&is_good);
    let server = StandIn::start(move |asked| match asked.path.as_str() {
        "/api/admin" => no("401 Unauthorized"),
        "/api/wake" => yes(&json!({})),
        _ if good.load(Ordering::SeqCst) == 0 => no("401 Unauthorized"),
        _ => yes(&json!({ "n": 1 })),
    });
    let studio = Studio::start("plugin-closed", server.at, "clock");
    let ask = |path: &str| json!({ "every": 1, "get": { "it": path } });
    let mut brings = plugin(
        json!({ "admin": ask("api/admin"), "data": ask("api/data"), "idle": { "every": 1, "get": {} },
            "tries": { "every": 1, "get": {}, "then": { "more": "api/admin?more" } } }),
        json!({ "count": {}, "cover": { "type": "picture" }, "idles": {} }),
    );
    brings["pictures"] = json!(["api/cover"]);
    brings["commands"] = json!({ "wake": { "title": "Wake", "refresh": "data", "send": { "method": "POST", "path": "api/wake" } } });
    let script = "
        let n = 0;
        export const admin = () => ({});
        export const data = ({ it }) => ({ count: it.n, cover: 'api/cover' });
        export const idle = () => ({ idles: ++n });
        export const tries = async (_, { ask }) => { await ask('more', {}).catch(() => 0); return {}; };";
    let file = made.package("acme.box", "acme", "1.0.0", (&brings, script));
    install(&studio, &made, &file);
    let home = json!({ "for": "acme.box/box", "title": "Home", "address": server.url(), "secrets": { "key": KEY } });
    let id = studio.add(&home);
    let name = |of: &str| format!("pkg.acme.box.{id}.{of}");
    studio.value(&name("count"), &|v| *v == 1);
    studio.wait("the others go on", || {
        (server.count("/api/data") >= 3).then_some(())
    });
    let own = || {
        server
            .asked()
            .iter()
            .filter(|a| a.path == "/api/admin")
            .count()
    };
    assert_eq!(own(), 1);
    assert!(studio.until(&id, "ok").contains("The others go on"));
    let now = studio.get(&format!("/api/values/now?names={}", name("cover")));
    let cover = now["set"][name("cover")]
        .as_str()
        .expect("an address")
        .to_string();
    studio.server.as_app("GET", &cover, &[], b"");
    assert_eq!(server.count("/api/cover"), 1);

    is_good.store(0, Ordering::SeqCst);
    let says = studio.until(&id, "wrong");
    assert!(says.contains("then save"), "{says}");
    let many = server.asked().len();
    a_while();
    studio.server.as_app("GET", &cover, &[], b"");
    assert_eq!(server.asked().len(), many);
    assert!(studio.until(&id, "wrong").contains("then save"));

    is_good.store(1, Ordering::SeqCst);
    let wake = json!({ "do": name("wake"), "with": {} });
    let (status, said) = studio.ask("POST", "/api/do", &wake);
    assert!(status < 300, "{status} {said}");
    studio.until(&id, "ok");
    studio.stops();
}

/// A server that wants a key where none was filled in: there is none that it could lock out, nor one to correct.
#[test]
fn a_connection_without_a_key_does_not_wait_for_one() {
    let made = Made::new("keyless");
    let server = StandIn::start(|_| no("401 Unauthorized"));
    let studio = Studio::start("plugin-keyless", server.at, "clock");
    let mut brings = plugin(
        json!({ "now": { "every": 1, "get": { "now": "api/now" } } }),
        json!({ "count": {} }),
    );
    brings["connections"][0]["fields"][0]["required"] = false.into();
    brings["connections"][0]["auth"]["headers"]["X-Version"] = "2".into();
    let script = "export const now = ({ now }) => ({ count: now.n });";
    let file = made.package("acme.box", "acme", "1.0.0", (&brings, script));
    install(&studio, &made, &file);
    let id =
        studio.add(&json!({ "for": "acme.box/box", "title": "Home", "address": server.url() }));
    studio.wait("it is asked again", || {
        (server.asked().len() >= 3).then_some(())
    });
    let says = studio.until(&id, "wrong");
    assert!(!says.contains("then save"), "{says}");
    studio.stops();
}
