//! Rust Panel on another PC, from the code that it shows to its readings: the key it gives is seen by nobody, and is good for one address.
#[path = "support/studio.rs"]
mod studio;
mod support;

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::{Arc, Mutex, MutexGuard};
use studio::{STAND_IN, Studio, which, with};

const CODE: &str = "ABCXYZ";
const KEY: &str = "rpk_made-up-4410-";

/// Not a test: the server itself, in a process of its own. The test starts it.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    let _ = sidegrid_server::serve::run(None);
}

/// Rust Panel's gate. All is on one PC here, so who is far is said and not seen.
#[derive(Default)]
struct Gate {
    is_far: bool,
    /// The code that is shown now.
    code: Option<&'static str>,
    /// The keys that let in.
    keys: Vec<String>,
    /// The names that came with a code.
    names: Vec<String>,
    /// Each request, whole.
    asked: Vec<String>,
}

type Shared = Arc<Mutex<Gate>>;

fn held(gate: &Shared) -> MutexGuard<'_, Gate> {
    gate.lock().expect("held")
}

fn answer(gate: &mut Gate, asked: &str) -> (u16, Value) {
    let mut words = asked.split(' ');
    let (method, path) = (
        words.next().unwrap_or_default(),
        words.next().unwrap_or_default(),
    );
    // It can be behind a path of another server.
    let path = path.strip_prefix("/panel").unwrap_or(path);
    let about = json!({ "app": "rust-panel", "version": "2.0", "pairing": 1 });
    if (method, path) == ("POST", "/api/pair") {
        let body = asked.split("\r\n\r\n").nth(1).unwrap_or_default();
        let body: Value = serde_json::from_str(body).unwrap_or_default();
        gate.names
            .push(body["name"].as_str().unwrap_or_default().into());
        let is_right = gate.code.is_some_and(|code| body["code"] == code);
        if !is_right || asked.to_lowercase().contains("\r\norigin:") {
            return (403, json!({ "error": "code" }));
        }
        gate.code = None;
        let key = format!("{KEY}{}", gate.names.len());
        gate.keys.push(key.clone());
        return (
            200,
            json!({ "key": key, "app": "rust-panel", "version": "2.0" }),
        );
    }
    let is_in = |key: &String| asked.contains(&format!("Bearer {key}\r\n"));
    match path {
        "/api" => (200, about),
        _ if gate.is_far && !gate.keys.iter().any(is_in) => {
            (401, json!({ "error": "pair", "pairing": 1 }))
        }
        "/api/sensors" => (
            200,
            json!({ "sensors": { "libre.acme_core_8_cpu_total": { "name": "Acme Core 8 CPU Total", "value": if gate.is_far { 37 } else { 12 }, "unit": "%" } } }),
        ),
        _ => (404, Value::Null),
    }
}

fn serve(is_far: bool) -> (SocketAddr, Shared) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = listener.local_addr().expect("its address");
    let gate = Arc::new(Mutex::new(Gate {
        is_far,
        ..Gate::default()
    }));
    let own = Arc::clone(&gate);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.expect("a connection");
            let mut asked = String::new();
            while !(asked.contains("\r\n\r\n")
                && (!asked.starts_with("POST") || asked.ends_with('}')))
            {
                let mut part = [0u8; 4096];
                match stream.read(&mut part) {
                    Ok(n) if n > 0 => asked.push_str(&String::from_utf8_lossy(&part[..n])),
                    _ => break,
                }
            }
            let (status, body) = answer(&mut held(&own), &asked);
            held(&own).asked.push(asked);
            let body = body.to_string();
            let length = body.len();
            let answer = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            );
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    (at, gate)
}

#[test]
fn a_code_becomes_a_key_for_one_address_that_nobody_sees() {
    let (far, gate) = serve(true);
    let (near, other) = serve(false);
    let (far, near) = (format!("http://{far}"), format!("http://{near}"));
    let studio = Studio::start(
        "rust-panel",
        far["http://".len()..].parse().expect("one"),
        "sensor-api",
    );
    let code = |said: &Value| {
        let code = &said["error"]["code"];
        code.as_str().unwrap_or_default().to_string()
    };
    let put = |address: &str, typed: &str| {
        let body = json!({ "address": address, "code": typed });
        studio.ask("PUT", "/api/rust-panel", &body)
    };
    let kept = || studio.get("/api/rust-panel");
    // As the studio does it: what is chosen is in the settings, and nowhere else.
    let choose = |address: &str| {
        let file = studio.server.root.join("state/settings.json");
        let settings = json!({ "format": 1, "network": { "data": { "address": address } } });
        std::fs::write(file, settings.to_string()).expect("written");
    };

    // It is found out by trying. What can't be a code isn't sent, and a wrong one is said.
    let (_, tried) = studio.ask("POST", "/api/sensor-try", &json!({ "address": far }));
    assert_eq!(
        (&tried["ok"], &tried["pairs"]),
        (&json!(false), &json!(true))
    );
    for typed in ["", "ABC", "ABC123"] {
        let (status, said) = put(&far, typed);
        assert_eq!((status, code(&said).as_str()), (422, "pair"), "{said}");
    }
    assert_eq!(held(&gate).names, [""; 0]);
    held(&gate).code = Some(CODE);
    let (status, said) = put(&far, "ZZZZZZ");
    assert_eq!((status, code(&said).as_str()), (422, "pair"), "{said}");
    assert_eq!(kept(), json!({ "paired": false }));
    // An address that can't be kept costs no code.
    assert_eq!(put(&format!("{far}/?more"), CODE).0, 422);
    assert_eq!(put(&far, "ABC XYZ").0, 204);
    assert!(held(&gate).names[1].starts_with("Sidegrid on "));
    assert_eq!(kept(), json!({ "address": far, "paired": true }));
    // Saved again it is the same key, whatever is still typed.
    assert_eq!(put(&far, CODE).0, 204);
    assert_eq!(held(&gate).names.len(), 2);

    // Its path is part of the choice, and the key is the same.
    let far = format!("{far}/panel");
    assert_eq!(put(&far, "").0, 204);
    assert_eq!(kept(), json!({ "address": far, "paired": true }));
    choose(&far);
    studio.value("cpu.load", &|v| *v == 37);
    let (_, tried) = studio.ask("POST", "/api/sensor-try", &json!({ "address": far }));
    assert_eq!(tried["say"], "Rust Panel 2.0 connected · 1 reading.");
    // Another program and back again: it is still there.
    choose("http://infopanel-2.localhost");
    studio.value("cpu.load", &Value::is_null);
    assert_eq!(kept()["paired"], true);
    choose(&far);
    studio.value("cpu.load", &|v| *v == 37);

    // The whole folder, the log and a backup in it, a report, and all that was ever answered. It is no connection of the lists.
    assert_eq!(studio.ask("POST", "/api/backups", &Value::Null).0, 201);
    studio.get("/api/files/connections");
    let told = studio.get("/api/connections");
    assert_eq!(told["connections"], json!([]));
    let own = json!({ "for": "rust-panel", "address": far, "secrets": { "key": "rpk_own" } });
    assert_eq!(studio.ask("POST", "/api/connections", &own).0, 404);
    let secrets = [KEY, CODE, "ABC XYZ"];
    let mut found = Vec::new();
    let looked = with(&studio.server.root, &secrets, &mut found);
    assert!(looked > 3 && found.is_empty(), "{looked}: {found:?}");
    let heard = studio.heard.lock().expect("kept").clone();
    assert_eq!(which(&heard, &secrets).collect::<Vec<_>>(), [""; 0]);

    // It is taken back there, and a new code lets this PC in again.
    held(&gate).keys.clear();
    studio.value("cpu.load", &Value::is_null);
    studio.wait("it is said", || {
        let told = studio.get("/api/report").to_string();
        assert!(!told.contains(&far["http://".len()..]), "{told}");
        told.contains("sensor-api: stopped: pair").then_some(())
    });
    held(&gate).code = Some(CODE);
    assert_eq!(put(&far, CODE).0, 204);
    studio.value("cpu.load", &|v| *v == 37);

    // Another address needs no code here, gets no key, and the one before is forgotten.
    choose(&near);
    studio.value("cpu.load", &|v| *v == 12);
    studio.wait("it is forgotten", || {
        (kept() == json!({ "paired": false })).then_some(())
    });
    assert_eq!(put(&near, "").0, 204);
    assert_eq!(kept(), json!({ "address": near, "paired": false }));
    let asked = held(&other).asked.concat().to_lowercase();
    assert!(!asked.contains("authorization") && !asked.contains("post "));
}

/// The same beside this PC's own sensors: each is a connection with a name, and its values go by what it was called first.
#[test]
fn another_pc_is_added_with_a_code_and_keeps_its_names_when_it_is_called_something_else() {
    let (far, gate) = serve(true);
    let (near, other) = serve(false);
    let studio = Studio::start("other-pcs", far, "sensors-pc");
    let (far, near) = (format!("http://{far}"), format!("http://{near}"));
    let typed = |title: &str, address: &str, code: &str| {
        let secrets = if code.is_empty() {
            json!({})
        } else {
            json!({ "key": code })
        };
        json!({ "for": "sensors-pc", "title": title, "address": address, "secrets": secrets })
    };
    let add = |body: &Value| studio.ask("POST", "/api/connections", body);
    let code = |said: &Value| {
        said["error"]["code"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };

    // A test spends no code, and nor does what can't be saved or can't be a code.
    let (ok, say) = studio.attempt(&typed("Gaming PC", &far, CODE));
    assert!(ok && say.contains("Save to use the code"), "{say}");
    assert!(!studio.attempt(&typed("Gaming PC", &far, "")).0);
    for (address, text) in [
        (&far, ""),
        (&far, "ABC123"),
        (&format!("{far}/?more"), CODE),
    ] {
        let (status, said) = add(&typed("Gaming PC", address, text));
        assert_eq!(status, 422, "{said}");
    }
    let with_a_name = far.replacen("http://", "http://me:word@", 1);
    assert_eq!(add(&typed("Gaming PC", &with_a_name, CODE)).0, 422);
    assert_eq!(held(&gate).names, [""; 0]);
    held(&gate).code = Some(CODE);
    let (status, said) = add(&typed("Gaming PC", &far, "ZZZZZZ"));
    assert_eq!((status, code(&said).as_str()), (422, "pair"), "{said}");
    // Without how, as people type it.
    let bare = far.trim_start_matches("http://");
    let id = studio.add(&typed("Gaming PC", bare, "ABC XYZ"));
    assert_eq!((id.as_str(), held(&gate).names.len()), ("gaming-pc", 2));

    let name = "sensors-pc.gaming-pc.libre.acme-core-8-cpu-total";
    let _page = support::Page::with(
        &studio.server,
        &studio.server.token,
        &format!("names={name}"),
    );
    studio.value(name, &|v| *v == 37);
    let source = |title: &str| {
        let list = studio.get("/api/values");
        let mut all = list["sources"].as_array().expect("a list").iter();
        let is_it = all.any(|one| one["id"] == "sensors-pc.gaming-pc" && one["title"] == title);
        let mut values = list["values"].as_array().expect("a list").iter();
        is_it && values.any(|v| v["id"] == name && v["source"] == "sensors-pc.gaming-pc")
    };
    studio.wait("it is a source by its name", || {
        source("Gaming PC").then_some(())
    });

    // Another name needs nobody there, and changes no value's name.
    let path = format!("/api/connections/{id}");
    let asked = held(&gate).names.len();
    let (status, said) = studio.ask("PUT", &path, &typed("Living room", &far, ""));
    assert_eq!(status, 204, "{said}");
    studio.wait("it is called that", || source("Living room").then_some(()));
    studio.value(name, &|v| *v == 37);
    assert_eq!(held(&gate).names.len(), asked);

    // A test takes the key that is kept, and only to its own address.
    for address in [&far, &near] {
        let mut again = typed("Living room", address, "");
        again["id"] = id.as_str().into();
        let (ok, say) = studio.attempt(&again);
        assert!(ok, "{say}");
    }

    // Another address needs no code here, and gets no key.
    assert_eq!(
        studio.ask("PUT", &path, &typed("Living room", &near, "")).0,
        204
    );
    studio.value(name, &|v| *v == 12);
    let heard = held(&other).asked.concat().to_lowercase();
    assert!(!heard.contains("authorization") && !heard.contains("post "));
    // Nor is the key still there for the address before.
    let (status, said) = studio.ask("PUT", &path, &typed("Living room", &far, ""));
    assert_eq!((status, code(&said).as_str()), (422, "pair"), "{said}");

    // One whose key was lost is asked again whether it wants one.
    let mut lost = typed("Living room", &far, "");
    lost["secrets"]["key"] = "".into();
    let (status, said) = studio.ask("PUT", &path, &lost);
    assert_eq!((status, code(&said).as_str()), (422, "pair"), "{said}");

    // Four, and no more. The fifth costs no code.
    for n in 2..=4 {
        studio.add(&typed(&format!("PC {n}"), &near, ""));
    }
    held(&gate).code = Some(CODE);
    let asked = held(&gate).names.len();
    let (status, said) = add(&typed("PC 5", &far, CODE));
    assert_eq!(status, 422);
    let say = said["error"]["say"].as_str().unwrap_or_default();
    assert!(say.contains("Up to four"), "{said}");
    assert_eq!(held(&gate).names.len(), asked);

    // With a key again, and away: it is said that the other PC still has it.
    assert_eq!(
        studio
            .ask("PUT", &path, &typed("Living room", &far, CODE))
            .0,
        204
    );
    assert_eq!(studio.ask("POST", "/api/backups", &Value::Null).0, 201);
    studio.get("/api/files/connections");
    studio.get("/api/report");
    let (status, said) = studio.ask("DELETE", &path, &Value::Null);
    assert_eq!(status, 200, "{said}");
    assert!(
        said["say"]
            .as_str()
            .is_some_and(|say| say.contains("Take back"))
    );
    // What uses a value of it is said of no other PC, also when only one is left.
    let screen = json!({ "format": 1, "title": "Desk", "size": { "width": 1920, "height": 550 },
        "grid": { "columns": 24, "rows": 8 }, "theme": { "use": "sidegrid/classic" },
        "pages": [{ "id": "main", "title": "Main", "cards": [{ "id": "load", "widget": "sidegrid/value",
            "at": [0, 0, 4, 4], "settings": { "value": name } }] }] });
    let new = [("If-None-Match", "*")];
    let made = "/api/files/screens/desk";
    let made = studio
        .server
        .as_app("PUT", made, &new, screen.to_string().as_bytes());
    assert_eq!(made.status, 201, "{}", String::from_utf8_lossy(&made.body));
    for n in [2, 3] {
        let path = format!("/api/connections/pc-{n}");
        assert_eq!(studio.ask("DELETE", &path, &Value::Null).0, 204);
    }
    let says = json!({ "do": "obs.scene", "with": { "scene": "{sensors-pc.pc-4.libre.x}" } });
    let scenes = json!({ "format": 1, "scenes": [
        { "id": "evening", "title": "Evening", "steps": [{ "do": says }] }] });
    let made = "/api/files/scenes";
    let made = studio
        .server
        .as_app("PUT", made, &new, scenes.to_string().as_bytes());
    assert_eq!(made.status, 201, "{}", String::from_utf8_lossy(&made.body));
    let uses = studio.get("/api/connections/pc-4/uses").to_string();
    assert!(!uses.contains("Desk") && uses.contains("Evening"), "{uses}");

    // The main source is let in there, and one that is added goes in with the same key. So that key isn't gone with it.
    held(&gate).code = Some(CODE);
    let main = json!({ "address": far, "code": CODE });
    assert_eq!(studio.ask("PUT", "/api/rust-panel", &main).0, 204);
    let shared = studio.add(&typed("Shared", &far, ""));
    let (status, said) = studio.ask(
        "DELETE",
        &format!("/api/connections/{shared}"),
        &Value::Null,
    );
    let say = said["say"].as_str().unwrap_or_default();
    assert!(status == 200 && say.contains("still has a key"), "{said}");

    let secrets = [KEY, CODE, "ABC XYZ"];
    let mut found = Vec::new();
    let looked = with(&studio.server.root, &secrets, &mut found);
    assert!(looked > 3 && found.is_empty(), "{looked}: {found:?}");
    let heard = studio.heard.lock().expect("kept").clone();
    assert_eq!(which(&heard, &secrets).collect::<Vec<_>>(), [""; 0]);
}
