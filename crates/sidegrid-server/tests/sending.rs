//! A package of the user's own goes to Themely, against the made-up one on this PC: what is said before it is sent is what happens, its names
//! stay, and nobody but Themely ever has the sign-in for it.
#[path = "support/plugin_stand_ins.rs"]
mod plugin_stand_ins;
#[path = "support/studio.rs"]
mod studio;
mod support;
#[path = "support/themely.rs"]
mod themely;

use plugin_stand_ins::{Made, StandIn, install, no};
use serde_json::{Value, json};
use sidegrid_formats::{Kind, create, packed, types};
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use studio::{STAND_IN, Studio, which, with};
use themely::{ROOT, Themely, whole};

/// Not a test: see `tests/market.rs`.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    sidegrid_formats::signed::stand_in(&std::env::var(ROOT).expect("a key"));
    let _ = sidegrid_server::serve::run(None);
}

struct Maker {
    themely: Arc<Themely>,
    between: Arc<StandIn>,
    studio: Studio,
    made: Made,
    /// Each token that Themely gave.
    given: Arc<Mutex<Vec<String>>>,
    /// What is sent arrives, and nobody hears of it.
    is_cut: Arc<AtomicBool>,
}

fn say(told: &Value) -> &str {
    told["error"]["say"].as_str().unwrap_or_default()
}

impl Maker {
    fn open(name: &str) -> Self {
        let made = Made::new(name);
        let other = create(Kind::Widget, "other.note", &made.folder).expect("a package");
        let (themely, between) = Themely::start(&[other]);
        let env = [(ROOT, themely.root.as_str())];
        let studio = Studio::with(name, between.at, "clock,themely", &env);
        let given = Arc::new(Mutex::new(Vec::new()));
        let is_cut = Arc::new(AtomicBool::new(false));
        let (kept, cut) = (Arc::clone(&given), Arc::clone(&is_cut));
        themely.spoil(move |path, _, said| {
            let told: Value = serde_json::from_slice(&said.body).unwrap_or_default();
            let own = told["access_token"].as_str().map(str::to_string);
            kept.lock().expect("kept").extend(own);
            if path == "/api/v1/submissions" && cut.swap(false, Ordering::Relaxed) {
                return no("502 Broken");
            }
            whole(&said)
        });
        Self {
            themely,
            between,
            studio,
            made,
            given,
            is_cut,
        }
    }

    fn has(&self, id: &str, title: &str, view: &Value) {
        let folder = self.studio.server.root.join("mine/widgets").join(id);
        fs::create_dir_all(&folder).expect("made");
        let doc = json!({ "format": 1, "title": title, "icon": "cpu", "view": view });
        fs::write(folder.join("widget.json"), doc.to_string()).expect("written");
    }

    fn who(&self, method: &str, more: &str) -> Value {
        let (status, told) = self
            .studio
            .ask(method, &format!("/api/send{more}"), &Value::Null);
        assert_eq!(status, 200, "{told}");
        let _: types::WireSend = serde_json::from_value(told.clone()).expect("as the schema");
        told
    }

    fn signs_in(&self) {
        let told = self.who("POST", "/sign-in");
        let code = told["signIn"]["code"].as_str().expect("a code");
        self.themely.press("approve", code);
        self.studio.wait("it is signed in", || {
            let told = self.who("GET", "");
            (told["state"] == "in" && told["publisher"] == "acme").then_some(())
        });
    }

    fn look(&self, name: &str, short: &str, version: &str) -> (u16, Value) {
        let asked = json!({
            "kind": if name.contains('/') { "widget" } else { "package" }, "name": name, "short": short, "title": "Load",
            "about": "How busy it is.", "license": "MIT", "credits": [], "version": version,
        });
        let (status, told) = self.studio.ask("POST", "/api/send/look", &asked);
        if status == 201 {
            let _: types::WireSendLook =
                serde_json::from_value(told.clone()).expect("as the schema");
        }
        (status, told)
    }

    /// Looks at the widget as this version, and gives that.
    fn sees(&self, version: &str) -> Value {
        let (status, told) = self.look("mine/load", "load", version);
        assert_eq!(status, 201, "{told}");
        told
    }

    fn send(&self, look: &Value) -> (u16, Value) {
        let path = format!("/api/send/{}", look["look"].as_str().expect("a name"));
        self.studio
            .ask("POST", &path, &json!({ "changes": "It is “new”." }))
    }

    fn sent(&self) -> Value {
        let told = self.studio.get("/api/sent?now=true");
        let _: types::WireSentAll = serde_json::from_value(told.clone()).expect("as the schema");
        told["sent"][0].clone()
    }

    fn becomes(&self, state: &str) -> Value {
        self.studio.wait(state, || {
            Some(self.sent()).filter(|own| own["state"] == state)
        })
    }

    /// What the widget is called in what people have.
    fn name_there(&self, version: &str) -> String {
        let file = self
            .themely
            .get(&format!("/api/v1/packages/acme.load/{version}.zip"));
        let package =
            sidegrid_formats::unpack_in(&file.body, &self.made.folder).expect("a package");
        let mut all = fs::read_dir(package.path().join("widgets")).expect("widgets");
        let own = all.next().expect("one").expect("read").file_name();
        own.to_string_lossy().into_owned()
    }
}

#[test]
fn what_is_said_before_it_is_sent_is_what_happens() {
    let mut maker = Maker::open("sending");
    let load = json!({ "number": "cpu.load" });
    maker.has("load", "Load", &load);
    let (status, told) = maker.look("mine/load", "load", "1.0.0");
    assert_eq!(
        (status, &told["error"]["code"]),
        (422, &json!("send-sign-in"))
    );

    // Its author has no name yet that a package can begin with.
    maker.themely.press("publisher", "");
    let told = maker.who("POST", "/sign-in");
    maker
        .themely
        .press("approve", told["signIn"]["code"].as_str().expect("a code"));
    maker.studio.wait("it is known what is missing", || {
        (maker.who("GET", "")["missing"] == "publisher").then_some(())
    });
    assert_eq!(maker.look("mine/load", "load", "1.0.0").0, 422);
    maker.themely.press("publisher", "");
    assert_eq!(maker.who("GET", "?now=true")["publisher"], "acme");

    // The first version: a person looks at it, and then its author shows it.
    let look = maker.sees("1.0.0");
    assert_eq!([&look["goes"], &look["because"]], ["person", "first"]);
    let (status, told) = maker.send(&look);
    assert_eq!(
        (status, &told["state"]),
        (200, &json!("checking")),
        "{told}"
    );
    let _: types::WireSent = serde_json::from_value(told).expect("as the schema");
    maker.becomes("person");
    let (status, told) = maker.look("mine/load", "load", "1.0.1");
    assert!(
        status == 422 && say(&told).contains("still waits"),
        "{told}"
    );
    maker.themely.press("accept", "");
    maker.becomes("accepted");
    maker.themely.press("publish", "acme.load");
    maker.becomes("live");
    assert_eq!(maker.name_there("1.0.0"), "load");
    let (status, told) = maker.look("mine/load", "load", "1.0.0");
    assert!(
        status == 422 && say(&told).contains("such as 1.0.1"),
        "{told}"
    );

    // The next one goes live by itself. It arrives, nobody hears of it, and sent again it is still one.
    maker.has("load", "Processor", &load);
    let look = maker.sees("1.0.1");
    assert_eq!([&look["goes"], &look["before"]], ["itself", "1.0.0"]);
    maker.is_cut.store(true, Ordering::Relaxed);
    let (status, told) = maker.send(&look);
    assert!(
        status == 422 && say(&told).contains("isn't known whether"),
        "{told}"
    );
    assert_eq!(maker.send(&look).0, 200);
    maker.becomes("live");
    assert_eq!(maker.name_there("1.0.1"), "load");

    // One that may do more waits for a person, who says no.
    maker.has("load", "Load", &json!({ "text": "{calendar.next}" }));
    let look = maker.sees("1.0.2");
    assert_eq!([&look["goes"], &look["because"]], ["person", "more"]);
    assert!(
        look["more"]
            .to_string()
            .to_lowercase()
            .contains("appointment"),
        "{look}"
    );
    assert_eq!(maker.send(&look).0, 200);
    maker.themely.press("refuse", "");
    let told = maker.becomes("refused");
    assert_eq!(told["why"], "The title is somebody else's name.");
    let (status, told) = maker.look("mine/load", "load", "1.0.2");
    assert!(
        status == 422 && say(&told).contains("only once. Choose another, such as 1.0.3"),
        "{told}"
    );

    // Another thing never takes its place, and what was looked at before something else isn't sent.
    maker.has("other", "Load", &load);
    let (status, told) = maker.look("mine/other", "load", "1.0.3");
    assert!(
        status == 422 && say(&told).contains("was sent as acme.load"),
        "{told}"
    );
    assert_eq!(maker.send(&look).0, 404);

    // Nobody here knows the names any more: they are read from what people have.
    fs::remove_file(maker.studio.server.root.join("state/sent.json")).expect("lost");
    maker.has("load", "Load", &load);
    let asked = json!({
        "kind": "widget", "name": "mine/load", "short": "load", "title": "Called something else", "about": "", "license": "MIT",
        "credits": [], "version": "1.0.3",
    });
    let (status, look) = maker.studio.ask("POST", "/api/send/look", &asked);
    assert_eq!((status, &look["goes"]), (201, &json!("itself")), "{look}");
    assert_eq!(maker.send(&look).0, 200);
    maker.becomes("live");
    assert_eq!(maker.name_there("1.0.3"), "load");
    let path = "/api/send/about?kind=widget&name=mine/load";
    let about = maker.studio.get(path);
    let _: types::WireSendAbout = serde_json::from_value(about.clone()).expect("as the schema");
    assert_eq!(
        [&about["id"], &about["version"], &about["license"]],
        ["acme.load", "1.0.4", "MIT"]
    );

    // Only Themely ever had the sign-in, and it is gone when the user is done.
    let given = maker.given.lock().expect("kept").clone();
    let keys: Vec<&str> = given.iter().map(String::as_str).collect();
    assert!(!keys.is_empty() && keys.iter().all(|key| key.starts_with("thm_pub_")));
    for asked in maker.between.asked() {
        if which(asked.all.as_bytes(), &keys).next().is_some() {
            assert_eq!(
                asked.header("x-meant"),
                Some("themely.dev"),
                "{}",
                asked.path
            );
            assert!(
                !asked.path.contains("/packages/acme.load/"),
                "{}",
                asked.path
            );
        }
    }
    let heard = maker.studio.heard.lock().expect("kept").clone();
    assert_eq!(which(&heard, &keys).next(), None);
    let mut found = Vec::new();
    assert!(with(&maker.studio.server.root, &keys, &mut found) > 5);
    assert_eq!(found, Vec::<String>::new());
    assert_eq!(maker.who("DELETE", "")["state"], "out");
    assert_eq!(maker.look("mine/load", "load", "1.0.4").0, 422);
    maker.signs_in();
    let root = [(ROOT, maker.themely.root.as_str())];
    maker
        .studio
        .restart(maker.between.at, "clock,themely", &root);
    assert_eq!(maker.who("GET", "")["state"], "out");
}

#[test]
fn a_package_from_a_folder_is_sent_as_it_is() {
    let maker = Maker::open("sending-folder");
    let folder = create(Kind::Plugin, "acme.box", &maker.made.folder).expect("a package");
    let setup = sidegrid_formats::Setup::new(sidegrid_formats::Helper::new("", "", [""; 0]));
    let file = packed(&folder, &setup.answers(false));
    let file = file.unwrap_or_else(|_| panic!("it is right"));
    install(&maker.studio, &maker.made, &file);
    maker.signs_in();
    let (status, look) = maker.look("acme.box", "", "");
    assert_eq!((status, &look["goes"]), (201, &json!("person")), "{look}");
    assert_eq!(look["version"], "0.1.0", "what its own file says counts");
    let (status, told) = maker.send(&look);
    assert_eq!(status, 200, "{told}");

    // Themely itself says why it doesn't take one, also when it says so late.
    maker.themely.press("busy", "");
    let (status, told) = maker.look("acme.box", "", "");
    assert_eq!(
        (status, &told["error"]["code"]),
        (503, &json!("away")),
        "{told}"
    );
}
