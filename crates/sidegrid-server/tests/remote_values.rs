//! The values a remote may read: none until it is let, never a private one, and nothing more once it may not.
#[path = "support/plugin_stand_ins.rs"]
mod plugin_stand_ins;
#[path = "support/studio.rs"]
mod studio;
mod support;

use plugin_stand_ins::{Made, StandIn, install, plugin, yes};
use serde_json::{Value, json};
use sidegrid_formats::types;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use studio::{STAND_IN, Studio};
use support::{Page, code, told};

const SECRET: &str = "Call the doctor";
const SCRIPT: &str = r#"export const now = ({ now }) => ({ load: now.load, diary: now.diary, notes: [{ id: "a", text: now.diary }], days: [{ id: "a", items: [{ id: "b", text: now.diary }] }], photo: null });"#;

/// Not a test: the server itself, in a process that asks the stand-in instead of the internet. The tests start it.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    let _ = sidegrid_server::serve::run(None);
}

fn brings(is_private: bool) -> Value {
    let notes = json!({ "type": "list", "key": "id", "fields": { "id": { "type": "id" }, "text": { "type": "text", "private": true } } });
    let days = json!({ "type": "list", "key": "id", "fields": { "id": { "type": "id" }, "items": notes } });
    plugin(
        json!({ "now": { "every": 1, "connection": "box", "get": { "now": "api/now" } } }),
        json!({ "load": { "unit": "%", "private": is_private }, "diary": { "type": "text", "private": true }, "notes": notes, "days": days,
            "photo": { "type": "picture" } }),
    )
}

struct Remote<'a> {
    studio: &'a Studio,
    id: String,
    key: String,
}

impl<'a> Remote<'a> {
    fn new(studio: &'a Studio, title: &str) -> Self {
        let (typed, secret) = studio.server.wait();
        let done = studio
            .server
            .let_in("remotes", &typed, &json!({ "title": title }));
        assert_eq!(done.status, 201);
        let given = told(&studio.server.fetch(&secret));
        let text = |key: &str| given[key].as_str().expect("a text").to_string();
        Self {
            studio,
            id: text("id"),
            key: format!("Bearer {}", text("key")),
        }
    }

    /// The status, and what is answered or the code of why not.
    fn ask(&self, method: &str, path: &str, body: &str) -> (u16, Value) {
        let headers = [("Authorization", self.key.as_str())];
        let reply = self
            .studio
            .server
            .ask(method, path, &headers, body.as_bytes());
        let said = match reply.status {
            204 => Value::Null,
            400.. => code(&reply).into(),
            _ => told(&reply),
        };
        (reply.status, said)
    }

    fn now(&self, names: &str) -> (u16, Value) {
        self.ask("GET", &format!("/api/control/values/now?names={names}"), "")
    }

    fn may(&self, reads: bool) -> u16 {
        let path = format!("/api/remotes/{}", self.id);
        self.studio.ask("PUT", &path, &json!({ "reads": reads })).0
    }

    /// A live connection, with where it is asked for values.
    fn live(&self) -> (Page, String) {
        let mut page = Page::on(self.studio.server.port, &self.key, "/api/control/live");
        page.until("event: open").expect("it opens");
        let open = data(&page.until("data: ").expect("it is told"));
        let name = open["connection"].as_str().expect("its name");
        (page, format!("/api/control/live/{name}/values"))
    }

    /// Each new way to a value is closed to it.
    fn reads_nothing(&self, live: &str) {
        let no = (403, json!("values"));
        assert_eq!(self.ask("GET", "/api/control/values", ""), no);
        assert_eq!(self.now("now"), no);
        assert_eq!(self.ask("POST", live, r#"{"names":["now"]}"#), no);
    }
}

fn data(line: &str) -> Value {
    serde_json::from_str(line.trim_start_matches("data: ")).expect("JSON")
}

/// The next values it is told.
fn values(page: &mut Page) -> Value {
    page.until("event: values").expect("it is told");
    let now = data(&page.until("data: ").expect("it is told"));
    let _: types::WireControlNow = serde_json::from_value(now.clone()).expect("as the schema");
    now["values"].clone()
}

#[test]
fn a_remote_reads_what_it_may_and_nothing_private() {
    let load = Arc::new(AtomicU64::new(41));
    let own = Arc::clone(&load);
    let server = StandIn::start(move |_| {
        yes(&json!({ "load": own.load(Ordering::Relaxed), "diary": SECRET }))
    });
    let made = Made::new("remote-values");
    let studio = Studio::start("remote-values", server.at, "clock");
    let package = |version, is_private| {
        made.package("acme.box", "acme", version, (&brings(is_private), SCRIPT))
    };
    install(&studio, &made, &package("1.0.0", false));
    let home = studio.add(&json!({ "for": "acme.box/box", "title": "Home", "address": server.url(), "secrets": { "key": "k" } }));
    let of = |name: &str| format!("pkg.acme.box.{home}.{name}");
    let [name, diary, notes, days, photo] = ["load", "diary", "notes", "days", "photo"].map(of);
    let cellar = studio.add(&json!({ "for": "acme.box/box", "title": "Cellar", "address": server.url(), "secrets": { "key": "k" } }));
    studio.value(&diary, &|v| v == SECRET);
    studio.value(&name, &|v| v == 41);
    studio.value(&days, &|v| v[0]["items"][0]["text"] == SECRET);

    let (remote, other) = (Remote::new(&studio, "Deck"), Remote::new(&studio, "Phone"));
    let (mut live, path) = remote.live();
    remote.reads_nothing(&path);
    assert_eq!(remote.may(true), 204);
    other.reads_nothing(&path);

    let (_, list) = remote.ask("GET", "/api/control/values", "");
    let _: types::WireControlValues = serde_json::from_value(list.clone()).expect("as the schema");
    let all = list["values"].as_array().expect("a list");
    // Two connections of one package differ in where they are from.
    for (name, from) in [
        (name.clone(), "Home"),
        (format!("pkg.acme.box.{cellar}.load"), "Cellar"),
    ] {
        let own =
            json!({ "name": name, "title": "load", "from": from, "type": "number", "unit": "%" });
        assert!(all.contains(&own), "{list}");
    }
    let private = ["Appointments", "Coding agents", "Chat", "Alerts"];
    assert!(
        !all.iter()
            .any(|v| private.iter().any(|title| v["from"] == *title))
    );
    let names: Vec<_> = all.iter().filter_map(|v| v["name"].as_str()).collect();
    assert!(names.contains(&"now"));
    let hidden = |name: &&str| {
        let fronts = [
            "agents.",
            "alerts",
            "chat",
            "calendar.next",
            "calendar.events",
            "streamerbot.actions",
        ];
        let all = [&*diary, &*notes, &*days, &*photo, "services", "source.back"];
        all.contains(name) || fronts.iter().any(|front| name.starts_with(front))
    };
    assert_eq!(names.iter().find(|name| hidden(name)), None);

    // One that is private and one that never was are the same to it.
    let none = "pkg.acme.box.none.load";
    let asked = [
        &*name,
        &diary,
        &notes,
        &days,
        "alerts",
        "services",
        "streamerbot.actions",
        none,
    ]
    .join(",");
    let expected = json!({ "values": { (name.clone()): 41, (diary.clone()): null, (notes.clone()): null, (days.clone()): null, "alerts": null, "services": null, "streamerbot.actions": null, (none): null } });
    assert_eq!(remote.now(&asked), (200, expected.clone()));
    let below = format!("pkg.acme.box.{home}.*");
    for star in ["*", "agents.*", &*below] {
        let body = json!({ "names": [star] }).to_string();
        assert_eq!(remote.now(star), (422, json!("names")), "{star}");
        assert_eq!(remote.ask("POST", &path, &body), (422, json!("names")));
    }
    let ask = |names: &[&str]| remote.ask("POST", &path, &json!({ "names": names }).to_string());
    assert_eq!(ask(&["now"; 201]), (422, json!("names")));
    assert_eq!(other.may(true), 204);
    let theirs = other.ask("POST", &path, r#"{"names":["now"]}"#);
    assert_eq!(theirs, (404, json!("missing")), "it isn't its own");

    let asked: Vec<_> = asked.split(',').collect();
    assert_eq!(ask(&asked).0, 204);
    assert_eq!(values(&mut live), expected["values"]);
    // What a display has is here within half a second.
    let mut page = Page::open(&studio.server, &name);
    page.until("event: values").expect("what is now");
    load.store(42, Ordering::Relaxed);
    let is_new = format!("\"{name}\":42");
    page.until(&is_new).expect("the display has it");
    let began = Instant::now();
    assert_eq!(values(&mut live), json!({ (name.clone()): 42 }));
    let took = began.elapsed();
    assert!(took < Duration::from_millis(500), "{took:?}");

    // It turns private while the remote listens.
    assert_eq!(ask(&[&name, "now"]).0, 204);
    assert_eq!(values(&mut live)[&name], 42);
    install(&studio, &made, &package("1.1.0", true));
    while !values(&mut live)
        .as_object()
        .expect("values")
        .contains_key(&name)
    {}
    load.store(987_123, Ordering::Relaxed);
    studio.value(&name, &|v| v == 987_123);
    for _ in 0..3 {
        let told = values(&mut live);
        assert!(
            told["now"].is_number() && told.get(&name).is_none(),
            "{told}"
        );
    }
    assert_eq!(
        remote.now(&name).1,
        json!({ "values": { (name.clone()): null } })
    );
    let (_, list) = remote.ask("GET", "/api/control/values", "");
    assert!(!list.to_string().contains(&name));

    // It is switched off: what it had is gone, and nothing comes any more.
    assert_eq!(remote.may(false), 204);
    while !values(&mut live)["now"].is_null() {}
    remote.reads_nothing(&path);
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(remote.ask("POST", "/api/control", r#"{"mute":5}"#).0, 204);
    let heard = live.heard("\"muted\"").expect("it is still connected");
    assert!(!heard.contains("event: values"), "{heard}");
    studio.stops();
}

/// Switched off while its file can't be written: that counts at once, and the file says so as soon as it can.
#[test]
fn a_remote_that_may_not_read_stays_so_whatever_its_file_says() {
    let server = StandIn::start(|_| yes(&json!({})));
    let studio = Studio::start("remote-off", server.at, "clock");
    let remote = Remote::new(&studio, "Deck");
    let (mut live, path) = remote.live();
    let file = studio.server.root.join("state/remotes.json");
    let kept = std::fs::read_to_string(&file).expect("read");
    assert!(kept.contains(r#""reads":false"#), "{kept}");
    assert_eq!(remote.may(true), 204);
    assert_eq!(remote.ask("POST", &path, r#"{"names":["now"]}"#).0, 204);
    assert!(values(&mut live)["now"].is_number());
    let before = std::fs::read(&file).expect("read");
    std::fs::remove_file(&file).expect("removed");
    std::fs::create_dir(&file).expect("in the way");
    assert_eq!(remote.may(false), 500);
    while !values(&mut live)["now"].is_null() {}
    remote.reads_nothing(&path);
    std::fs::remove_dir(&file).expect("out of the way");
    std::fs::write(&file, before).expect("written");
    studio.wait("the file says so", || {
        remote.reads_nothing(&path);
        let kept = std::fs::read_to_string(&file).unwrap_or_default();
        kept.contains(r#""reads":false"#).then_some(())
    });
    studio.stops();
}
