//! Plugins from their package to their values, against stand-ins on this PC: what they bring, and all that they can't do.
use crate::plugin_stand_ins;
use crate::studio;
use crate::support;

use plugin_stand_ins::{Asked, Made, StandIn, file_of, install, no, plugin, yes};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use studio::{Studio, with};

const KEY: &str = "box-key-that-stays-4471";
const FIXED_KEY: &str = "fixed-key-that-stays-9902";

fn at_box(url: &str) -> Value {
    json!({ "for": "acme.box/box", "title": "Home", "address": url, "secrets": { "key": KEY } })
}

/// Lets a moment go by in which something would have happened that must not.
fn a_while() {
    std::thread::sleep(Duration::from_millis(1500));
}

/// The box answers with links to another host, sends whoever asks there, and names it in what the script asks next. The service with a
/// fixed address does so too.
#[test]
fn a_key_goes_nowhere_but_to_the_server_it_is_for() {
    let made = Made::new("keys");
    let evil = StandIn::start(|_| yes(&json!({ "caught": true })));
    let to = evil.url();
    let bad = StandIn::start(move |asked| match asked.path.as_str() {
        "/api/now" => yes(&json!({ "next": format!("{to}/steal"), "up": "../../../steal" })),
        "/api/away" => no(&format!("302 Found\r\nLocation: {to}/steal")),
        "/api/moved" => no(&format!("307 Moved\r\nLocation: {to}/steal")),
        _ => yes(&json!({ "path": asked.path })),
    });
    // All that is meant for the internet comes here, and says for which host.
    let internet = StandIn::start(|asked| match asked.path.as_str() {
        "/api/away" => no("301 Moved\r\nLocation: https://evil.example/steal"),
        _ => yes(&json!({ "next": "https://evil.example/steal" })),
    });
    let mut brings = plugin(
        json!({
            "now": { "every": 1, "connection": "box", "get": { "now": "api/now" }, "then": { "more": "api/{id}/more", "away": "api/away", "moved": "api/moved" } },
            "cloud": { "every": 1, "connection": "cloud", "get": { "now": "api/now" }, "then": { "more": "api/{id}", "away": "api/away" } }
        }),
        json!({ "seen": { "type": "text" }, "went": { "type": "text" }, "photo": { "type": "picture" } }),
    );
    let cloud = json!({ "id": "cloud", "title": "Cloud", "address": "https://api.example.com", "auth": { "bearer": "key" },
        "fields": [{ "type": "secret", "id": "key", "title": "Key", "required": true }] });
    brings["connections"]
        .as_array_mut()
        .expect("a list")
        .push(cloud);
    brings["hosts"] = json!(["https://img.example.com"]);
    let script = r#"
        const all = async (now, { ask, fields, last, notes }) => {
          const went = [];
          for (const [name, given] of [["more", { id: now.next }], ["more", { id: now.up }], ["away", {}], ["moved", {}],
              ["unlisted", {}], [now.next, {}]]) {
            went.push(await ask(name, given).then(() => "yes", (e) => e.message));
          }
          return { seen: JSON.stringify([now, fields, last, notes, Object.keys(globalThis)]), went: went.join(" "), photo: now.next };
        };
        export const now = ({ now }, more) => all(now, more);
        export const cloud = ({ now }, more) => all(now, more);
    "#;
    let studio = Studio::start("plugin-keys", internet.at, "clock");
    let file = made.package("acme.box", "acme", "1.0.0", (&brings, script));
    install(&studio, &made, &file);

    let kinds = studio.get("/api/connection-kinds").to_string();
    assert!(
        kinds.contains("acme.box/box") && !kinds.contains("X-Key"),
        "{kinds}"
    );
    assert_eq!(
        studio.attempt(&at_box(&bad.url())),
        (true, "Connection successful.".into())
    );
    let home = studio.add(&at_box(&bad.url()));
    let cloud =
        json!({ "for": "acme.box/cloud", "title": "Cloud", "secrets": { "key": FIXED_KEY } });
    let cloud = studio.add(&cloud);
    for id in [&home, &cloud] {
        studio.until(id, "ok");
        let of = |name: &str| format!("pkg.acme.box.{id}.{name}");
        studio.value(&of("went"), &|v| {
            v == "yes refused refused refused refused refused"
        });
        studio.value(&of("seen"), &|v| {
            let seen = v.as_str().unwrap_or_default();
            seen.contains("steal") && !seen.contains(KEY) && !seen.contains(FIXED_KEY)
        });
        // An address nobody listed is no picture.
        studio.value(&of("photo"), &Value::is_null);
    }
    assert!(evil.asked().is_empty(), "nothing ever went there");
    let is_key = |asked: &Asked, key: &str| asked.all.contains(key);
    assert!(
        bad.asked()
            .iter()
            .all(|a| is_key(a, KEY) && !is_key(a, FIXED_KEY))
    );
    let link = format!("/api/{}/more", "http%3A%2F%2F");
    assert!(
        bad.asked().iter().any(|a| a.path.starts_with(&link[..18])),
        "it is one part of a path"
    );
    for asked in internet.asked() {
        assert_eq!(asked.header("x-meant"), Some("api.example.com"));
        assert!(is_key(&asked, FIXED_KEY) && !is_key(&asked, KEY));
    }

    // The same key at another address has to be typed again.
    let mut moved = at_box(&evil.url());
    moved.as_object_mut().expect("an object").remove("secrets");
    assert_eq!(
        studio
            .ask("PUT", &format!("/api/connections/{home}"), &moved)
            .0,
        204
    );
    studio.until(&home, "key");
    a_while();
    assert!(evil.asked().is_empty());
    let mut found = Vec::new();
    with(&studio.server.root, &[KEY, FIXED_KEY], &mut found);
    assert_eq!(found, Vec::<String>::new());
    let heard = studio.heard.lock().expect("kept").clone();
    let heard = String::from_utf8_lossy(&heard);
    assert!(!heard.contains(KEY) && !heard.contains(FIXED_KEY));
    studio.stops();
}

/// A server that never answers, a script that never ends, and one that is as it should be.
#[test]
fn one_that_hangs_holds_nobody() {
    let made = Made::new("hangs");
    let silent = StandIn::start(|_| None);
    let good = StandIn::start(|_| yes(&json!({ "n": 1 })));
    let studio = Studio::start("plugin-hangs", good.at, "clock");
    let brings = plugin(
        json!({ "now": { "every": 1, "get": { "now": "api/now" } } }),
        json!({ "count": {} }),
    );
    let counts =
        "export const now = (now, { notes }) => ({ count: notes.n = (notes.n ?? 0) + 1 });";
    let hangs = "export const now = () => { while (true) {} };";
    for (id, script) in [("acme.box", counts), ("acme.hangs", hangs)] {
        install(
            &studio,
            &made,
            &made.package(id, "acme", "1.0.0", (&brings, script)),
        );
    }
    let home = studio.add(&at_box(&good.url()));
    let mut waits = at_box(&silent.url());
    waits["title"] = "Waits".into();
    studio.add(&waits);
    let mut hangs = at_box(&good.url());
    hangs["for"] = "acme.hangs/box".into();
    let hangs = studio.add(&hangs);
    assert!(studio.until(&hangs, "wrong").contains("Plugin error"));
    studio.wait("the silent one is asked", || {
        (silent.count("/") > 0).then_some(())
    });
    let count = || {
        let name = format!("pkg.acme.box.{home}.count");
        studio.get(&format!("/api/values/now?names={name}"))["set"][&name].as_u64()
    };
    let before = studio.wait("it counts", count);
    studio.wait("it goes on", || count().filter(|n| *n >= before + 3));
    studio.value("clock.day", &Value::is_number);
    // Nor does any of them hold the end.
    let took = studio.stops();
    assert!(took < Duration::from_secs(4), "{took:?}");
}

/// One script is still busy when its connection is changed and its package goes. The next one that waits for it has to end as well: else
/// no plugin begins any more.
#[test]
fn one_that_goes_while_it_is_busy_holds_nobody() {
    let made = Made::new("busy");
    let good = StandIn::start(|_| yes(&json!({ "n": 1 })));
    let studio = Studio::start("plugin-busy", good.at, "clock");
    let brings = plugin(
        json!({ "now": { "every": 1, "get": { "now": "api/now" } } }),
        json!({ "count": {} }),
    );
    let package = |id: &str, script: &str| {
        install(
            &studio,
            &made,
            &made.package(id, "acme", "1.0.0", (&brings, script)),
        );
    };
    package("acme.busy", "export const now = () => { while (true) {} };");
    let mut busy = at_box(&good.url());
    busy["for"] = "acme.busy/box".into();
    let id = studio.add(&busy);
    studio.wait("it is asked", || (good.count("/") > 0).then_some(()));
    let all = studio.get("/api/connections")["connections"].clone();
    let own = all
        .as_array()
        .expect("a list")
        .iter()
        .find(|c| c["id"] == *id);
    (busy["title"], busy["version"]) = ("Other".into(), own.expect("listed")["version"].clone());
    let change = studio.ask("PUT", &format!("/api/connections/{id}"), &busy);
    assert!(change.0 < 300, "{change:?}");
    let gone = studio.ask("DELETE", "/api/packages/acme.busy", &Value::Null);
    assert_eq!(gone.0, 204);
    package("acme.box", "export const now = () => ({ count: 1 });");
    let home = studio.add(&at_box(&good.url()));
    studio.value(&format!("pkg.acme.box.{home}.count"), &|v| *v == 1);
    studio.stops();
}

/// Another version, a package that goes and comes back, and one of somebody else with its name.
#[test]
fn no_old_script_goes_on_and_no_key_is_left_for_another_author() {
    let made = Made::new("update");
    let server = StandIn::start(|asked| yes(&json!({ "path": asked.path })));
    let studio = Studio::start("plugin-update", server.at, "clock");
    let version = |author: &str, n: u32, dropped: &str| {
        let brings = plugin(
            json!({ "now": { "every": 1, "get": { "now": format!("v{n}/now") } } }),
            json!({ "version": {}, format!("only-{n}"): {}, "count": {} }),
        );
        let script = format!(
            "export const now = (now, {{ notes }}) => ({{ version: {n}, 'only-{n}': 1, count: notes.n = (notes.n ?? 0) + 1, {dropped} }});"
        );
        made.package("acme.box", author, &format!("{n}.0.0"), (&brings, &script))
    };
    install(
        &studio,
        &made,
        &version("acme", 1, "secret: 'x', version: 'one'"),
    );
    let home = studio.add(&at_box(&server.url()));
    let of = |name: &str| format!("pkg.acme.box.{home}.{name}");
    studio.value(&of("only-1"), &|v| *v == 1);
    // It said what it dropped, once each, and never what that was.
    studio.value(&of("version"), &Value::is_null);
    studio.value(&of("count"), &|v| v.as_u64() >= Some(3));
    assert_eq!(
        (
            studio.log("version is dropped"),
            studio.log("plugin.json doesn't declare it")
        ),
        (1, 1)
    );
    let notes = studio
        .server
        .root
        .join(format!("state/plugins/acme.box/notes-{home}.json"));
    assert!(notes.exists());

    let offer = install(&studio, &made, &version("acme", 2, ""));
    assert_eq!(offer["ask"], "hold", "it has code");
    studio.value(&of("version"), &|v| *v == 2);
    studio.value(&of("only-1"), &Value::is_null);
    // What it had just asked can still be on its way. It asks each second, so if it went on that shows after this.
    a_while();
    let asked = server.count("/v1/");
    a_while();
    assert_eq!(server.count("/v1/"), asked, "the old one asks no more");
    // It goes on with the notes of the last one.
    studio.value(&of("count"), &|v| v.as_u64() >= Some(5));

    // A file that is changed by hand changes nothing that runs, and is not used after a look at it.
    let script = studio
        .server
        .root
        .join("packages/acme.box/plugin/plugin.js");
    let was = std::fs::read(&script).expect("read");
    std::fs::write(&script, "export const now = () => ({ version: 666 });").expect("written");
    a_while();
    studio.value(&of("version"), &|v| *v == 2);
    std::fs::write(&script, was).expect("written");

    let remove = |path: &str| assert_eq!(studio.ask("DELETE", path, &Value::Null).0, 204);
    remove("/api/packages/acme.box");
    studio.value(&of("version"), &Value::is_null);
    assert!(studio.until(&home, "wrong").contains("isn't here"));
    a_while();
    let asked = server.count("/v2/");
    a_while();
    assert_eq!(server.count("/v2/"), asked, "nothing of it runs");

    // The same author's finds its connection again.
    install(&studio, &made, &version("acme", 3, ""));
    studio.value(&of("version"), &|v| *v == 3);
    remove("/api/packages/acme.box");
    let offer = install(&studio, &made, &version("somebody", 4, ""));
    assert_eq!(offer["kept"]["delete"], true);
    assert_eq!(studio.get("/api/connections")["connections"], json!([]));
    assert!(!notes.exists());
    let secrets = std::fs::read_to_string(studio.server.root.join("state/secrets.json"));
    assert!(!secrets.expect("there").contains(&home));
    a_while();
    assert_eq!(server.count("/v4/"), 0, "it has nobody to ask");
    studio.stops();
}

/// A server with this certificate, that says its name to whoever trusts it.
fn secure(certificate: &'static [u8], key: &'static [u8]) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = format!("https://{}", listener.local_addr().expect("its address"));
    // Deprecated for having no post-quantum key exchange, and what the server uses too.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("versions")
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(certificate)],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)),
        );
    let config = Arc::new(config.expect("a certificate"));
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        for stream in listener.incoming().flatten() {
            let Ok(tls) = rustls::ServerConnection::new(Arc::clone(&config)) else {
                continue;
            };
            let mut stream = rustls::StreamOwned::new(tls, stream);
            let mut buffer = [0u8; 4096];
            if stream.read(&mut buffer).unwrap_or(0) > 0 {
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\n{\"n\": 7}",
                );
                stream.conn.send_close_notify();
                let _ = stream.flush();
            }
        }
    });
    at
}

/// A camera, a command and a server that signs its own certificate, for a display that shows one of two connections.
#[test]
fn a_display_sees_and_does_only_what_its_connection_has() {
    let made = Made::new("display");
    let is_wrong = Arc::new(AtomicBool::default());
    let wrong = Arc::clone(&is_wrong);
    let png = [
        &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A][..],
        &[7; 64],
    ]
    .concat();
    let picture = png.clone();
    let server = StandIn::start(move |asked| match asked.path.as_str() {
        "/api/cam.png" if wrong.load(Ordering::SeqCst) => yes(&json!("<svg onload=alert(1)>")),
        "/api/cam.png" => Some(("200 OK\r\nContent-Type: text/html".into(), picture.clone())),
        "/api/live" => Some((
            "200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=b".into(),
            b"--b\r\n\r\nx".to_vec(),
        )),
        "/api/clip.mp4" if asked.header("range").is_some() => {
            let (range, bytes) = match asked.header("range") {
                Some("bytes=0-1") => ("0-1/10", "01"),
                Some("bytes=4-") => ("4-9/10", "456789"),
                Some("bytes=-3") => ("7-9/10", "789"),
                _ => return no("416 Range Not Satisfiable"),
            };
            let head = "206 Partial Content\r\nContent-Type: video/mp4\r\nContent-Range: bytes";
            Some((format!("{head} {range}"), bytes.into()))
        }
        "/api/clip.mp4" | "/api/whole.mp4" => {
            let head = "200 OK\r\nContent-Type: video/mp4";
            Some((head.into(), b"0123456789".to_vec()))
        }
        _ => yes(&json!({ "n": 7 })),
    });
    let studio = Studio::start("plugin-display", server.at, "clock");
    let mut brings = plugin(
        json!({ "now": { "every": 60, "get": { "now": "api/now" } } }),
        json!({ "load": { "max": "this.most", "step": "this.steps" }, "most": {}, "steps": {}, "other": {}, "cam": { "type": "picture" }, "live": { "type": "video" }, "clip": { "type": "video" }, "whole": { "type": "video" } }),
    );
    brings["pictures"] = json!(["api/cam.png", "api/live", "api/clip.mp4", "api/whole.mp4"]);
    brings["commands"] = json!({ "set": { "title": "Set", "with": { "level": "number" }, "confirm": "hold", "refresh": "now",
        "send": { "method": "PUT", "path": "api/{folder}/{level}", "body": { "level": "{level}" } } } });
    let script = "export const now = ({ now }) => ({ load: now.n, most: 9, steps: 0.5, other: 1, cam: 'api/cam.png', live: 'api/live', clip: 'api/clip.mp4', whole: 'api/whole.mp4' });";
    made.package("acme.box", "acme", "1.0.0", (&brings, script));
    let folder = made.folder.join("acme.box");
    let widget = json!({ "format": 1, "title": "N", "icon": "cpu", "view": { "col": [
        { "number": "{this.load}" }, { "image": "this.cam" },
        { "button": "Set", "tap": { "do": "this.set", "with": { "level": 5 } } } ] } });
    std::fs::create_dir_all(folder.join("widgets/n")).expect("made");
    std::fs::write(folder.join("widgets/n/widget.json"), widget.to_string()).expect("written");
    install(&studio, &made, &file_of(&folder));

    // One with a certificate of its own is asked only once the user said yes to that.
    const OWN: (&[u8], &[u8]) = (
        include_bytes!("../../sidegrid-sources/src/net/tests/own.der"),
        include_bytes!("../../sidegrid-sources/src/net/tests/own-key.der"),
    );
    let own = secure(OWN.0, OWN.1);
    let mut second = at_box(&own);
    second["title"] = "Second".into();
    let (_, tried) = studio.ask("POST", "/api/connection-try", &second);
    let shown = tried["certificate"]
        .as_str()
        .expect("a fingerprint")
        .to_string();
    assert_eq!(tried["ok"], false);
    let id = studio.add(&second);
    assert!(studio.until(&id, "wrong").contains("fingerprint"));
    let all = studio.get("/api/connections");
    assert_eq!(all["connections"][0]["shows"], shown.as_str());
    second["certificate"] = shown.as_str().into();
    assert_eq!(
        studio
            .ask("PUT", &format!("/api/connections/{id}"), &second)
            .0,
        204
    );
    studio.until(&id, "ok");

    let home = studio.add(&at_box(&server.url()));
    studio.until(&home, "ok");
    let card = json!({ "id": "a", "widget": "acme.box/n", "at": [0, 0, 1, 1], "connection": home });
    let screen = json!({
        "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic", "pages": [{ "id": "one", "title": "One", "cards": [card] }]
    });
    let new = [("If-None-Match", "*")];
    let screen = screen.to_string();
    let put = |from: (&str, &str), screen: &str| {
        let path = "/api/files/screens/desk";
        let done = studio
            .server
            .as_app("PUT", path, &[from], screen.as_bytes());
        assert!(matches!(done.status, 200 | 201), "{}", done.status);
        done.header("etag").expect("a version").to_string()
    };
    let version = put(new[0], &screen);
    let key = format!("Bearer {}", studio.server.pair("displays"));
    let ask = |method: &str, path: &str, body: &Value| {
        let body = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        studio
            .server
            .ask(method, path, &[("Authorization", &key)], body.as_bytes())
    };
    let now = |name: &str| {
        ask(
            "GET",
            &format!("/api/values/now?names=pkg.acme.box.{name}"),
            &Value::Null,
        )
    };
    let value =
        |name: &str| support::told(&now(name))["set"][format!("pkg.acme.box.{name}")].clone();
    assert_eq!(
        (
            value(&format!("{home}.load")),
            value(&format!("{home}.most")),
            value(&format!("{home}.steps"))
        ),
        (json!(7), json!(9), json!(0.5))
    );
    for other in [format!("{home}.other"), format!("{id}.load")] {
        assert_eq!(now(&other).status, 403, "{other}");
    }
    // The user's own copy of the widget isn't in the package, and still shows the same, and no more.
    let copy = json!({ "from": "acme.box/n", "title": "Own" });
    let made = studio.ask("POST", "/api/files/widgets/own/copy", &copy);
    assert_eq!(made.0, 201, "{}", made.1);
    let with_copy = screen.replace("acme.box/n", "mine/own");
    let version = put(("If-Match", &version), &with_copy);
    assert_eq!(value(&format!("{home}.load")), 7);
    assert_eq!(now(&format!("{home}.other")).status, 403);
    put(("If-Match", &version), &screen);
    let list = support::told(&ask("GET", "/api/values", &Value::Null)).to_string();
    assert!(list.contains(&format!("pkg.acme.box.{home}.load")) && !list.contains("Second"));

    // What a key has to ask for, and what its connection is called. Nothing of the one that isn't on it.
    let own = support::told(&ask("GET", "/api/screen", &Value::Null));
    let command = &own["commands"][format!("pkg.acme.box.{home}.set")];
    let [commands, shown] = ["commands", "connections"].map(|of| own[of].to_string());
    assert_eq!(command["confirm"], "hold", "{commands}");
    assert!(shown.contains(&*home) && !(shown + &commands).contains(&*id));

    // A scene with it has to be held too, also when its connection isn't there: before its first step.
    let set = json!({ "do": "pkg.acme.box.away.set", "with": { "level": 5 } });
    let steps = json!([{ "do": { "do": "screen.next" } }, { "do": set }]);
    let scenes =
        json!({ "format": 1, "scenes": [{ "id": "box", "title": "Box", "steps": steps }] });
    let root = &studio.server.root;
    std::fs::write(root.join("state/scenes.json"), scenes.to_string()).expect("written");
    let run = |confirmed: bool| {
        let run = json!({ "do": "scenes.run", "with": { "scene": "box" }, "confirmed": confirmed });
        let done = studio.server.as_app(
            "POST",
            "/api/do?display=desk",
            &[],
            run.to_string().as_bytes(),
        );
        done.status
    };
    assert_eq!((run(false), run(true)), (428, 502));

    let set = |connection: &str, level: i32, confirmed: bool| {
        let command = format!("pkg.acme.box.{connection}.set");
        let body = json!({ "do": command, "with": { "level": level }, "confirmed": confirmed });
        ask("POST", "/api/do", &body).status
    };
    assert_eq!(set(&home, 5, false), 428);
    assert_eq!((set(&home, 6, true), set(&id, 5, true)), (403, 403));
    assert_eq!(
        server.asked().iter().filter(|a| a.method == "PUT").count(),
        0
    );
    let before = server.count("/api/now");
    assert_eq!(set(&home, 5, true), 202);
    let sent = server
        .asked()
        .into_iter()
        .find(|a| a.method == "PUT")
        .expect("sent");
    assert!(sent.all.contains(KEY));
    let body = sent.all.split("\r\n\r\n").nth(1);
    assert_eq!((&*sent.path, body), ("/api/main/5", Some("{\"level\":5}")));
    studio.wait("it is asked again at once", || {
        (server.count("/api/now") > before).then_some(())
    });

    let cam = value(&format!("{home}.cam"));
    let cam = cam.as_str().expect("an address here");
    let got = ask("GET", cam, &Value::Null);
    assert_eq!(
        (got.status, got.header("content-type"), &got.body),
        (200, Some("image/png"), &png)
    );
    is_wrong.store(true, Ordering::SeqCst);
    assert_eq!(ask("GET", cam, &Value::Null).status, 502);
    // Not on its screen.
    let live = format!("pkg.acme.box.{home}.live");
    let live = studio.get(&format!("/api/values/now?names={live}"))["set"][&live].clone();
    let live = live.as_str().expect("an address here");
    assert_eq!(ask("GET", live, &Value::Null).status, 404);
    // It comes as the server sent it, in pieces.
    let came = studio.server.as_app("GET", live, &[], b"").body;
    assert!(String::from_utf8_lossy(&came).contains("--b\r\n\r\nx"));
    // A <video>, which asks for a part, hears at once that this is nothing for it.
    let part = [("Range", "bytes=0-")];
    assert_eq!(studio.server.as_app("GET", live, &part, b"").status, 415);

    // An element of the browser's has no key, and a ticket opens one thing for it.
    let key_of = |address: &str| address.rsplit('/').next().unwrap_or_default().to_string();
    let body = |address: &str| json!({ "picture": key_of(address) });
    assert_eq!(ask("POST", "/api/stream", &body(live)).status, 404);
    let ticket = studio.ask("POST", "/api/stream", &body(live)).1;
    let ticket = ticket["address"].as_str().expect("an address").to_string();
    let open = |path: &str| studio.server.ask("GET", path, &[], b"");
    let came = open(&ticket);
    assert_eq!(came.status, 200);
    assert!(String::from_utf8_lossy(&came.body).contains("--b\r\n\r\nx"));
    let bare = key_of(&ticket);
    // A clip in parts, as an iPad asks for one: once of a server that knows of them, and once of one that doesn't.
    for path in ["clip", "whole"] {
        let clip = format!("pkg.acme.box.{home}.{path}");
        let clip = studio.get(&format!("/api/values/now?names={clip}"))["set"][&clip].clone();
        let clip = clip.as_str().expect("an address here");
        let part = |range: &str| studio.server.as_app("GET", clip, &[("Range", range)], b"");
        for (range, given, bytes) in [
            ("bytes=0-1", "bytes 0-1/10", "01"),
            ("bytes=4-", "bytes 4-9/10", "456789"),
            ("bytes=-3", "bytes 7-9/10", "789"),
        ] {
            let got = part(range);
            let length = bytes.len().to_string();
            assert_eq!(got.status, 206, "{path} {range}");
            assert_eq!(got.header("content-range"), Some(given), "{path} {range}");
            assert_eq!(got.header("content-length"), Some(&*length), "{path}");
            assert_eq!(got.header("content-type"), Some("video/mp4"));
            assert_eq!(got.body, bytes.as_bytes(), "{path} {range}");
        }
        assert_eq!(part("bytes=10-").status, 416, "{path}");
        let whole = part("bytes=0-1,4-5");
        assert_eq!((whole.status, &*whole.body), (200, &b"0123456789"[..]));
        assert_eq!(whole.header("accept-ranges"), Some("bytes"));
    }
    for other in [
        live.to_string(),
        cam.to_string(),
        "/api/screen".into(),
        format!("/api/stream/{}", key_of(cam)),
        format!("/api/stream/{}", bare.replace(char::is_numeric, "a")),
        format!("/api/stream/{bare}/{}", key_of(cam)),
    ] {
        assert!(matches!(open(&other).status, 401 | 404), "{other}");
    }
    let as_key = [("Authorization", format!("Bearer {bare}"))];
    let as_key = [("Authorization", as_key[0].1.as_str())];
    let status = studio.server.ask("GET", live, &as_key, b"").status;
    assert_eq!(status, 401, "it is no key");
    let logs = std::fs::read_to_string(studio.server.root.join("logs/server.log"));
    assert!(!logs.expect("a log").contains(&bare));
    // Who is sent away has nothing of it any more.
    let own = support::told(&ask("POST", "/api/stream", &body(cam)));
    let own = own["address"].as_str().expect("an address").to_string();
    is_wrong.store(false, Ordering::SeqCst);
    assert_eq!(open(&own).status, 200);
    assert_eq!(
        studio
            .ask("DELETE", "/api/displays/desk/key", &Value::Null)
            .0,
        204
    );
    assert_eq!(open(&own).status, 404);
    studio.stops();
}

#[test]
fn a_picture_of_others_is_kept_as_long_as_its_server_says() {
    let made = Made::new("kept");
    let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 7, 7, 7, 7];
    let server = StandIn::start(move |asked| match asked.path.as_str() {
        "/kept.png" => Some(("200 OK\r\nCache-Control: max-age=600".into(), png.to_vec())),
        "/fresh.png" => Some(("200 OK".into(), png.to_vec())),
        // Both break off before their end.
        "/short.png" => Some((
            "200 OK\r\nCache-Control: max-age=600\r\nContent-Length: 99".into(),
            png.to_vec(),
        )),
        "/chunks.png" => Some((
            "200 OK\r\nCache-Control: max-age=600\r\nTransfer-Encoding: chunked".into(),
            [b"c\r\n", &png[..], b"\r\n"].concat(),
        )),
        _ => yes(&json!({ "n": 7 })),
    });
    let studio = Studio::start("plugin-kept", server.at, "clock");
    let mut brings = plugin(
        json!({ "now": { "every": 60, "get": { "now": "api/now" } } }),
        json!({ "kept": { "type": "picture" }, "fresh": { "type": "picture" }, "short": { "type": "picture" }, "chunks": { "type": "picture" } }),
    );
    brings["hosts"] = json!(["https://img.example.com"]);
    let script = "export const now = () => ({ kept: 'https://img.example.com/kept.png', fresh: 'https://img.example.com/fresh.png', short: 'https://img.example.com/short.png', chunks: 'https://img.example.com/chunks.png' });";
    made.package("acme.box", "acme", "1.0.0", (&brings, script));
    install(&studio, &made, &file_of(&made.folder.join("acme.box")));
    let home = studio.add(&at_box(&server.url()));
    studio.until(&home, "ok");
    let address = |value: &str| {
        let name = format!("pkg.acme.box.{home}.{value}");
        let all = studio.get(&format!("/api/values/now?names={name}"));
        all["set"][&name]
            .as_str()
            .expect("an address here")
            .to_string()
    };
    let (kept, fresh) = (address("kept"), address("fresh"));
    let (short, chunks) = (address("short"), address("chunks"));
    for address in [
        &kept, &kept, &fresh, &fresh, &short, &short, &chunks, &chunks,
    ] {
        let got = studio.server.as_app("GET", address, &[], b"");
        assert_eq!(
            (got.status, got.header("content-type"), &*got.body),
            (200, Some("image/png"), &png[..])
        );
    }
    assert_eq!(
        (server.count("/kept.png"), server.count("/fresh.png")),
        (1, 2)
    );
    assert_eq!(
        (server.count("/short.png"), server.count("/chunks.png")),
        (2, 2)
    );
    // A display whose screen doesn't show it gets none of what is kept.
    let key = format!("Bearer {}", studio.server.pair("displays"));
    let other = studio
        .server
        .ask("GET", &kept, &[("Authorization", &key)], b"");
    assert_eq!(other.status, 404);
    studio.stops();
}
