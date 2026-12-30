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
        self.look_with(name, short, version, &json!({}))
    }

    /// `more`: what else is said of it, or in the place of something.
    fn look_with(&self, name: &str, short: &str, version: &str, more: &Value) -> (u16, Value) {
        let mut asked = json!({
            "kind": if name.contains('/') { "widget" } else { "package" }, "name": name, "short": short, "title": "Load",
            "about": "How busy it is.", "license": "MIT", "credits": [], "version": version, "changes": "It is “new”.",
        });
        let more = more.as_object().cloned().unwrap_or_default();
        asked.as_object_mut().expect("asked").extend(more);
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
        self.studio.ask("POST", &path, &json!({}))
    }

    fn sent(&self) -> Value {
        let told = self.studio.get("/api/sent?now=true");
        let _: types::WireSentAll = serde_json::from_value(told.clone()).expect("as the schema");
        told["sent"][0].clone()
    }

    /// What the user is told without Themely being asked.
    fn known(&self) -> Value {
        self.studio.get("/api/sent")["sent"][0].clone()
    }

    fn delete(&self, id: &str) -> String {
        let path = format!("/api/files/widgets/{id}");
        let read = self.studio.server.as_app("GET", &path, &[], b"");
        let version = read.header("etag").expect("a version").to_string();
        let from = [("If-Match", version.as_str())];
        let gone = self.studio.server.as_app("DELETE", &path, &from, b"");
        assert_eq!(gone.status, 204);
        version
    }

    fn becomes(&self, state: &str) -> Value {
        self.studio.wait(state, || {
            Some(self.sent()).filter(|own| own["state"] == state)
        })
    }

    /// What the widget is called in what people have, and that only its publisher is named in it.
    fn name_there(&self, version: &str) -> String {
        let file = self
            .themely
            .get(&format!("/api/v1/packages/acme.load/{version}.zip"));
        let package =
            sidegrid_formats::unpack_in(&file.body, &self.made.folder).expect("a package");
        let manifest = fs::read(package.path().join("sidegrid.json")).expect("its file");
        let manifest: Value = serde_json::from_slice(&manifest).expect("JSON");
        assert_eq!(manifest["author"], "acme", "not what the account is called");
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

    // The first version: here a person looks at it, which nobody was promised, and then its author shows it.
    let look = maker.sees("1.0.0");
    assert_eq!([&look["goes"], &look["because"]], ["unknown", "first"]);
    assert_eq!(look["author"], "acme");
    assert_eq!(look["drawn"]["widgets"][0]["name"], "acme.load/load");
    let list = maker.studio.server.root.join("state/sent.json");
    assert!(!list.exists(), "a look alone claims no name");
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
    // Its page can be published at any time, so nobody is promised a person. When it is, the user has to know before it goes.
    let look = maker.sees("1.0.1");
    assert_eq!(
        [&look["goes"], &look["because"]],
        ["unknown", "unpublished"]
    );
    maker.themely.press("publish", "acme.load");
    let (status, told) = maker.send(&look);
    assert_eq!(
        (status, &told["error"]["code"]),
        (409, &json!("send-look")),
        "{told}"
    );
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
    assert_eq!(maker.known()["state"], "unknown");
    assert_eq!(maker.send(&look).0, 200);
    maker.becomes("live");
    assert_eq!(maker.name_there("1.0.1"), "load");

    // Nobody sends it again: what became of it is found out.
    let look = maker.sees("1.0.2");
    maker.is_cut.store(true, Ordering::Relaxed);
    assert_eq!(maker.send(&look).0, 422);
    assert_eq!(
        [&maker.known()["version"], &maker.known()["state"]],
        ["1.0.2", "unknown"]
    );
    maker.becomes("live");

    // One that may do more can wait for a person. Here one does, who says no.
    maker.has("load", "Load", &json!({ "text": "{calendar.next}" }));
    let look = maker.sees("1.0.3");
    assert_eq!([&look["goes"], &look["because"]], ["unknown", "more"]);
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
    let (status, told) = maker.look("mine/load", "load", "1.0.3");
    assert!(
        status == 422 && say(&told).contains("only once. Choose another, such as 1.0.4"),
        "{told}"
    );

    // Another thing never takes its place, and what was looked at before something else isn't sent.
    maker.has("other", "Load", &load);
    let (status, told) = maker.look("mine/other", "load", "1.0.4");
    assert!(
        status == 422 && say(&told).contains("was sent as acme.load"),
        "{told}"
    );
    assert_eq!(maker.send(&look).0, 409);

    // A new one that is called as one that was deleted is no next version of it, unless its author says so. The same one put back is.
    maker.delete("other");
    let version = maker.delete("load");
    maker.has("load", "Load", &load);
    let (status, told) = maker.look("mine/load", "load", "1.0.4");
    assert_eq!(
        (status, &told["error"]["code"]),
        (409, &json!("send-next")),
        "{told}"
    );
    assert!(
        say(&told).contains("acme.load is already on Themely, as version 1.0.2"),
        "{told}"
    );
    let about = maker
        .studio
        .get("/api/send/about?kind=widget&name=mine/load");
    assert!(about.get("id").is_none(), "{about}");
    maker.delete("load");
    let back = maker.studio.server.as_app(
        "POST",
        "/api/files/widgets/load/back",
        &[("If-Match", version.as_str())],
        b"",
    );
    assert_eq!(back.status, 201);
    maker.sees("1.0.4");

    // Nobody here knows the names any more: they are read from what people have.
    fs::remove_file(maker.studio.server.root.join("state/sent.json")).expect("lost");
    maker.has("load", "Load", &load);
    let mut asked = json!({
        "kind": "widget", "name": "mine/load", "short": "load", "title": "Called something else", "about": "", "license": "MIT",
        "credits": [], "version": "1.0.4", "changes": "",
    });
    let (status, told) = maker.studio.ask("POST", "/api/send/look", &asked);
    assert_eq!(
        (status, &told["error"]["code"]),
        (409, &json!("send-next")),
        "{told}"
    );
    asked["next"] = true.into();
    let (status, look) = maker.studio.ask("POST", "/api/send/look", &asked);
    assert_eq!((status, &look["goes"]), (201, &json!("itself")), "{look}");
    assert_eq!(maker.send(&look).0, 200);
    maker.becomes("live");
    assert_eq!(maker.name_there("1.0.4"), "load");
    let path = "/api/send/about?kind=widget&name=mine/load";
    let about = maker.studio.get(path);
    let _: types::WireSendAbout = serde_json::from_value(about.clone()).expect("as the schema");
    assert_eq!(
        [&about["id"], &about["version"], &about["license"]],
        ["acme.load", "1.0.5", "MIT"]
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
    assert_eq!(maker.look("mine/load", "load", "1.0.6").0, 422);
    maker.signs_in();
    let root = [(ROOT, maker.themely.root.as_str())];
    maker
        .studio
        .restart(maker.between.at, "clock,themely", &root);
    assert_eq!(maker.who("GET", "")["state"], "out");
}

#[test]
fn what_replaces_everything_is_no_next_version_of_what_was_sent() {
    let maker = Maker::open("sending-anew");
    let load = json!({ "number": "cpu.load" });
    let studio = &maker.studio;
    maker.has("load", "Load", &load);
    maker.signs_in();
    let look = maker.sees("1.0.0");
    maker.is_cut.store(true, Ordering::Relaxed);
    assert_eq!(maker.send(&look).0, 422);

    // One of another account isn't told of, and that holds up none of the others.
    let list = studio.server.root.join("state/sent.json");
    let mut known: Value = serde_json::from_slice(&fs::read(&list).expect("read")).expect("JSON");
    let mut other = known["packages"]["acme.load"].clone();
    (other["of"], other["trying"]["at"]) = ("widgets mine/other".into(), 1.into());
    known["packages"]["aaa.other"] = other;
    fs::write(&list, known.to_string()).expect("written");
    maker.becomes("person");
    let told = studio.get("/api/sent?now=true");
    assert_eq!(told["sent"][1]["state"], "unknown", "{told}");
    assert!(told.get("say").is_none(), "{told}");
    maker.themely.press("accept", "");
    maker.themely.press("publish", "acme.load");
    maker.becomes("live");
    maker.sees("1.0.1");

    let asks = |when: &str, version: &str| {
        let (status, told) = maker.look("mine/load", "load", version);
        assert_eq!(
            (status, &told["error"]["code"]),
            (409, &json!("send-next")),
            "{when}: {told}"
        );
    };
    let (status, told) = studio.ask("POST", "/api/reset", &json!({ "accept": true }));
    assert_eq!(status, 200, "{told}");
    maker.has("load", "Load", &load);
    asks("reset", "1.0.1");

    // Said once, it is known again, until a backup is put back.
    let next = json!({ "next": true });
    let (status, look) = maker.look_with("mine/load", "load", "1.0.1", &next);
    assert_eq!(status, 201, "{look}");
    assert_eq!(maker.send(&look).0, 200);
    maker.becomes("live");
    maker.sees("1.0.2");
    let backup = told["backup"].as_str().expect("its name");
    let path = format!("/api/backups/{backup}/restore");
    let (status, told) = studio.ask("POST", &path, &json!({ "accept": true }));
    assert_eq!(status, 200, "{told}");
    asks("restore", "1.0.2");

    // Every version was withdrawn, so a person can look again, and that isn't because it is the first.
    maker.themely.press("pull", "acme.load");
    maker.themely.press("pull", "acme.load");
    let (status, look) = maker.look_with("mine/load", "load", "1.0.2", &next);
    assert_eq!(
        (status, &look["goes"], &look["because"]),
        (201, &json!("unknown"), &json!("pulled")),
        "{look}"
    );
}

#[test]
fn a_package_from_a_folder_is_sent_as_it_is() {
    let maker = Maker::open("sending-folder");
    let folder = create(Kind::Plugin, "acme.box", &maker.made.folder).expect("a package");
    fs::write(folder.join("README.md"), "# Box\n\nMade at nas.home.lan.\n").expect("written");
    let setup = sidegrid_formats::Setup::new(sidegrid_formats::Helper::new("", "", [""; 0]));
    let file = packed(&folder, &setup.answers(false));
    let file = file.unwrap_or_else(|_| panic!("it is right"));
    install(&maker.studio, &maker.made, &file);
    maker.signs_in();
    let (status, look) = maker.look("acme.box", "", "");
    assert_eq!((status, &look["goes"]), (201, &json!("unknown")), "{look}");
    assert_eq!(look["version"], "0.1.0", "what its own file says counts");
    assert_eq!(look["code"], true, "it has a plugin");
    // Nothing is taken out of it, so it is said what is in it, and where.
    let all: Vec<&str> = look["files"]
        .as_array()
        .expect("files")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        all.contains(&"README.md") && all.contains(&"sidegrid.json"),
        "{all:?}"
    );
    let own = look["own"].as_array().expect("what is the user's own");
    assert!(
        own.contains(&json!({ "say": "An address", "more": "README.md, line 3" })),
        "{own:?}"
    );
    let (status, told) = maker.send(&look);
    assert_eq!(status, 200, "{told}");

    // What is typed for it is looked through too, and what isn't clean isn't put before the user.
    maker.has("load", "Load", &json!({ "number": "cpu.load" }));
    let file = maker
        .studio
        .server
        .root
        .join("mine/widgets/load/widget.json");
    let mut doc: Value = serde_json::from_slice(&fs::read(&file).expect("read")).expect("JSON");
    doc["about"] = "Runs on nas.home.lan".into();
    fs::write(&file, doc.to_string()).expect("written");
    let about = maker
        .studio
        .get("/api/send/about?kind=widget&name=mine/load");
    assert_eq!(
        [&about["about"], &about["title"], &about["author"]],
        ["", "Load", "acme"]
    );
    let more = json!({ "about": "Runs on nas.home.lan", "changes": "Faster at 192.168.7.9" });
    let (_, look) = maker.look_with("mine/load", "load", "1.0.0", &more);
    let own = json!([
        { "say": "An address", "more": "What's new" }, { "say": "An address", "more": "Description" },
    ]);
    assert_eq!(look["own"], own, "{look}");

    // Themely itself says why it doesn't take one, also when it says so late.
    maker.themely.press("busy", "");
    let (status, told) = maker.look("acme.box", "", "");
    assert_eq!(
        (status, &told["error"]["code"]),
        (503, &json!("away")),
        "{told}"
    );
}

/// The ids of what the author can say yes to, and whether each goes.
fn choices(look: &Value) -> Vec<(&str, bool)> {
    let all = look["choices"].as_array().map_or(&[][..], Vec::as_slice);
    all.iter()
        .map(|own| (own["id"].as_str().expect("an id"), own["goes"] == true))
        .collect()
}

#[test]
fn a_screen_takes_along_only_what_its_author_says_yes_to() {
    let maker = Maker::open("sending-screen");
    let root = &maker.studio.server.root;
    let write = |file: &str, bytes: &[u8]| {
        let file = root.join(file);
        fs::create_dir_all(file.parent().expect("a folder")).expect("made");
        fs::write(file, bytes).expect("written");
    };
    write(
        "mine/files/holiday.png",
        include_bytes!(
            "../../../crates/sidegrid-formats/tests/fixtures/frozen/f3nn3x.everything/themes/all/images/paper.png"
        ),
    );
    // A shared part goes along as what is in it.
    let piece = json!({ "format": 1, "title": "Load tile", "view": { "number": "cpu.load" } });
    write("mine/pieces/tile/piece.json", piece.to_string().as_bytes());
    maker.has("load", "Load", &json!({ "piece": "tile" }));
    let page =
        |id: &str, title: &str, cards: Value| json!({ "id": id, "title": title, "cards": cards });
    let web = |id: &str, url: &str| json!({ "id": id, "widget": "sidegrid/web-page", "at": [0, 0, 1, 1], "settings": { "url": url } });
    let cards = json!([
        web("a", "https://www.example.com/radar"),
        { "id": "b", "widget": "mine/load", "at": [1, 0, 1, 1], "tap": { "do": "media.play" }, "hold": { "page": "two" } },
        { "id": "c", "widget": "sidegrid/picture", "at": [2, 0, 1, 1],
          "settings": { "picture": "mine/holiday.png", "caption": "Emma's room" } },
    ]);
    let screen = json!({
        "format": 1, "title": "Desk", "size": { "width": 1920, "height": 480 },
        "grid": { "columns": 4, "rows": 2, "gap": 8, "pad": 8 }, "theme": "sidegrid/classic",
        "pages": [page("one", "Main", cards), page("two", "Home", json!([web("d", "http://nas.lan/x")]))],
    });
    write(
        "mine/screens/desk/screen.json",
        screen.to_string().as_bytes(),
    );
    let alerts = json!({ "format": 1, "alerts": [
        { "id": "hot", "title": "Too hot", "severity": "warning", "when": { "value": "cpu.temp", "above": 90 }, "go": { "page": "two" } },
        { "id": "full", "title": "Not of this screen", "severity": "warning", "when": { "value": "memory.load", "above": 90 } },
    ] });
    write("state/alerts.json", alerts.to_string().as_bytes());
    maker.signs_in();

    let about = maker
        .studio
        .get("/api/send/about?kind=screen&name=mine/desk");
    assert_eq!([&about["title"], &about["short"]], ["Desk", "desk"]);
    let look = |chosen: Value| {
        let more = json!({ "kind": "screen", "title": "Desk", "chosen": chosen });
        let (status, told) = maker.look_with("mine/desk", "desk", "1.0.0", &more);
        assert_eq!(status, 201, "{told}");
        told
    };
    let ids = [
        "alert hot",
        "picture mine/holiday.png",
        "touch media.play",
        "web https://www.example.com/radar",
    ];
    let none = look(json!([]));
    assert_eq!(choices(&none), ids.map(|id| (id, false)));
    let seen = none["drawn"]["screens"][0]["doc"].to_string();
    for gone in [
        "example.com",
        "nas.lan",
        "media.play",
        "files/",
        "holiday",
        "Too hot",
    ] {
        assert!(!seen.contains(gone), "{gone} in {seen}");
    }
    let left = none["left"].to_string();
    assert!(
        left.contains("Addresses") && !left.contains("example.com"),
        "{left}"
    );
    // Everything that somebody typed is there to be read, and nothing else is.
    let texts: Vec<&str> = none["texts"]
        .as_array()
        .expect("texts")
        .iter()
        .filter_map(|own| own["say"].as_str())
        .collect();
    assert_eq!(
        texts,
        ["Desk", "Emma's room", "Home", "Load", "Main", "two"]
    );
    assert_eq!(none["others"], false);
    let drawn = none["drawn"].to_string();
    assert!(drawn.contains("cpu.load") && !drawn.contains("piece") && !drawn.contains("tile"));

    // Each goes by its own yes, and who made the picture is said in the package.
    let mut all: Vec<Value> = ids.iter().map(|id| json!({ "id": id })).collect();
    all[1]["by"] = "Anna Example, CC BY 4.0".into();
    let whole = look(all.into());
    assert_eq!(choices(&whole), ids.map(|id| (id, true)));
    let seen = whole["drawn"]["screens"][0]["doc"].to_string();
    for there in [
        "https://www.example.com/radar",
        "media.play",
        "files/picture-1.png",
        "Too hot",
    ] {
        assert!(seen.contains(there), "{there} not in {seen}");
    }
    assert!(
        !seen.contains("nas.lan") && !seen.contains("holiday"),
        "{seen}"
    );
    assert_eq!(whole["others"], true);
    let only = look(json!([{ "id": ids[2] }]));
    assert_eq!(choices(&only), ids.map(|id| (id, id == ids[2])));
    let (status, told) = maker.send(&only);
    assert_eq!(
        (status, &told["state"]),
        (200, &json!("checking")),
        "{told}"
    );

    // Nothing but a screen is enough too.
    let alone = json!([{ "id": "c", "widget": "sidegrid/clock", "at": [0, 0, 1, 1] }]);
    let mut plain = screen.clone();
    plain["pages"] = json!([page("one", "Main", alone)]);
    write(
        "mine/screens/plain/screen.json",
        plain.to_string().as_bytes(),
    );
    let more = json!({ "kind": "screen", "title": "Plain", "chosen": [] });
    let (status, look) = maker.look_with("mine/plain", "plain", "1.0.0", &more);
    assert_eq!((status, look["choices"].is_null()), (201, true), "{look}");
    let (status, told) = maker.send(&look);
    assert_eq!(
        (status, &told["state"]),
        (200, &json!("checking")),
        "{told}"
    );

    // A widget from somebody else's file is theirs to send.
    let wanted = json!({ "kind": "widget", "name": "mine/load", "title": "Theirs" });
    let (status, made) = maker.studio.ask("POST", "/api/export", &wanted);
    assert_eq!(status, 201, "{made}");
    let path = format!("/api/export/{}", made["export"].as_str().expect("a name"));
    let file = maker.studio.server.as_app("GET", &path, &[], b"").body;
    install(&maker.studio, &maker.made, &file);
    let id = made["id"].as_str().expect("its id");
    let mut other = screen;
    other["pages"][0]["cards"][1]["widget"] = format!("{id}/widget-1").into();
    write(
        "mine/screens/desk/screen.json",
        other.to_string().as_bytes(),
    );
    let more = json!({ "kind": "screen", "title": "Desk", "chosen": [] });
    let (status, told) = maker.look_with("mine/desk", "table", "1.0.0", &more);
    assert!(
        status == 422 && say(&told).contains("“Theirs” that somebody else gave you"),
        "{told}"
    );
}

fn put(maker: &Maker, file: &str, bytes: &[u8]) {
    let file = maker.studio.server.root.join(file);
    fs::create_dir_all(file.parent().expect("a folder")).expect("made");
    fs::write(file, bytes).expect("written");
}

fn says<'a>(look: &'a Value, list: &str, key: &str) -> Vec<&'a str> {
    let all = look[list].as_array().map_or(&[][..], Vec::as_slice);
    all.iter().filter_map(|own| own[key].as_str()).collect()
}

impl Maker {
    /// Sends what was looked at, and gives what everybody has then: the names of the files, and all that is written in them.
    fn published(&self, look: &Value, id: &str) -> (Vec<String>, String) {
        let path = format!("/api/send/{}", look["look"].as_str().expect("a name"));
        let (status, told) = self.studio.ask("POST", &path, &json!({ "mine": true }));
        assert_eq!(status, 200, "{told}");
        self.becomes("person");
        self.themely.press("accept", "");
        self.becomes("accepted");
        self.themely.press("publish", id);
        self.becomes("live");
        let file = format!("/api/v1/packages/{id}/1.0.0.zip");
        let file = self.themely.get(&file).body;
        let package = sidegrid_formats::unpack_in(&file, &self.made.folder).expect("a package");
        let (mut names, mut all) = (Vec::new(), String::new());
        let mut folders = vec![package.path().to_path_buf()];
        while let Some(folder) = folders.pop() {
            for one in fs::read_dir(folder).expect("a folder") {
                let path = one.expect("one").path();
                let name = path.strip_prefix(package.path()).expect("in it");
                let name = name.to_string_lossy().replace('\\', "/");
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                all.push_str(&String::from_utf8_lossy(&fs::read(&path).expect("read")));
                names.push(name);
            }
        }
        names.sort();
        (names, all)
    }
}

/// A theme with a picture that it uses, one that an option can choose, and one that nothing uses.
fn wears_pictures(maker: &Maker, title: &str) {
    let picture = include_bytes!(
        "../../../crates/sidegrid-formats/tests/fixtures/frozen/f3nn3x.everything/themes/all/images/paper.png"
    );
    let colors =
        json!({ "screen": "#101214", "card": "#1a1d21", "text": "#f0f2f5", "accent": "#5aa9ff" });
    let theme = json!({
        "format": 1, "title": title, "about": "From cradle 47", "colors": colors,
        "background": { "fill": [{ "image": "emma-holiday.png", "size": "cover" }, "screen"] },
        "styles": { "card": { "box": { "fill": [{ "image": "wall-{wall}.png", "size": "cover" }, "card"] } } },
        "options": [{ "id": "wall", "title": "Wall", "default": "brick", "choices": [
            { "value": "brick", "title": "Brick" }, { "value": "stone", "title": "Stone" }] }],
    });
    put(
        maker,
        "mine/themes/night/theme.json",
        theme.to_string().as_bytes(),
    );
    for name in ["emma-holiday", "wall-brick", "wall-stone", "secret-party"] {
        let file = format!("mine/themes/night/images/{name}.png");
        put(maker, &file, picture);
    }
}

const WORN: [&str; 3] = [
    "picture themes mine/night images/emma-holiday.png",
    "picture themes mine/night images/wall-brick.png",
    "picture themes mine/night images/wall-stone.png",
];

#[test]
fn what_goes_with_a_screen_is_asked_about_and_told_too() {
    let maker = Maker::open("sending-private");
    let names = json!({ "format": 1, "names": { "cpu.temp": "Anna" } });
    put(&maker, "state/settings.json", names.to_string().as_bytes());
    let play = |to: &str| json!({ "button": to, "tap": { "do": "openrgb.brightness", "with": { "value": 47 } } });
    let widget = json!({
        "format": 1, "title": "Anna NAS", "icon": "cpu",
        "settings": [{ "type": "text", "id": "code", "title": "Code", "hint": "Under the cradle", "default": "#4711" }, { "type": "number", "id": "door", "title": "Door", "default": 4711 }],
        "presets": [{ "id": "cradle-look", "title": "Night", "settings": { "door": 815 } }],
        "pick": [{ "below": { "width": 90 }, "use": "emma-s-room" }],
        "layouts": { "emma-s-room": { "text": "Hush" }, "small": { "text": "home/emma-bedroom" } },
        "view": { "col": [{ "number": "cpu.load" }, { "text": "+47 900 00 000" }, play("Louder"),
            { "button": "Play", "tap": { "do": "media.play" } }] },
    });
    put(
        &maker,
        "mine/widgets/nas/widget.json",
        widget.to_string().as_bytes(),
    );
    wears_pictures(&maker, "Anna by night");
    let web = |id: &str, x: u32, url: &str| json!({ "id": id, "widget": "sidegrid/web-page", "at": [x, 0, 1, 1], "settings": { "url": url } });
    let screen = json!({
        "format": 1, "title": "Desk", "size": { "width": 1920, "height": 480 },
        "grid": { "columns": 4, "rows": 2, "gap": 8, "pad": 8 }, "theme": "mine/night",
        "pages": [{ "id": "one", "title": "Main", "cards": [
            { "id": "a", "widget": "mine/nas", "at": [0, 0, 1, 1], "settings": { "door": 12 } },
            { "id": "b", "widget": "sidegrid/clock", "at": [1, 0, 1, 1], "settings": { "zone": "Europe/Oslo" },
              "tap": { "do": "openrgb.brightness", "with": { "value": 30 } } },
            web("c", 2, "https://example.com/?host=192.168.1.20"),
            web("d", 3, "https://example.com/?to=http%3A%2F%2Fnas.lan"),
        ] }],
    });
    put(
        &maker,
        "mine/screens/desk/screen.json",
        screen.to_string().as_bytes(),
    );
    maker.signs_in();
    let look = |chosen: Value| {
        let more = json!({ "kind": "screen", "title": "Desk", "chosen": chosen });
        let (status, told) = maker.look_with("mine/desk", "desk", "1.0.0", &more);
        assert_eq!(status, 201, "{told}");
        told
    };
    let mut ids = WORN.to_vec();
    ids.extend([
        "touch media.play",
        "touch openrgb.brightness {\"value\":30}",
        "touch openrgb.brightness {\"value\":47}",
    ]);
    let none = look(json!([]));
    assert_eq!(
        choices(&none),
        ids.iter().map(|id| (*id, false)).collect::<Vec<_>>()
    );
    let told = says(&none, "choices", "say");
    assert!(
        told[4].ends_with(": value 30") && told[5].ends_with(": value 47"),
        "{told:?}"
    );
    let drawn = none["drawn"].to_string();
    for gone in [
        "openrgb.",
        "media.play",
        "192.168",
        "nas.lan",
        "Anna",
        "anna",
        "holiday",
        "secret",
    ] {
        assert!(!drawn.contains(gone), "{gone} in {drawn}");
    }
    let from = none["choices"][0]["from"]
        .as_str()
        .expect("where it is seen");
    assert_eq!(
        maker.studio.server.as_app("GET", from, &[], b"").status,
        200
    );

    let mut all: Vec<Value> = ids.iter().map(|id| json!({ "id": id })).collect();
    all[0]["by"] = "Anna".into();
    let whole = look(all.into());
    assert_eq!(
        choices(&whole),
        ids.iter().map(|id| (*id, true)).collect::<Vec<_>>()
    );
    // Every text is there to be read, whatever it is made of and wherever it is.
    let texts = says(&whole, "texts", "say");
    for text in [
        "#4711",
        "+47 900 00 000",
        "Europe/Oslo",
        "From cradle 47",
        "Under the cradle",
        "home/emma-bedroom",
        "emma-s-room",
        "cradle-look",
        "Door: 4711",
        "Door: 815",
        "Door: 12",
    ] {
        assert!(texts.contains(&text), "{text} not in {texts:?}");
    }
    assert!(
        says(&whole, "own", "more").contains(&"Who made a picture"),
        "{}",
        whole["own"]
    );
    let inside = whole["inside"].to_string();
    assert!(
        inside.contains("called widget in") && inside.contains("called theme in"),
        "{inside}"
    );

    let look = look(Value::Array(
        ids.iter().map(|id| json!({ "id": id })).collect(),
    ));
    let (files, all) = maker.published(&look, "acme.desk");
    for file in [
        "screens/desk/screen.json",
        "themes/theme/images/wall-brick.png",
        "themes/theme/images/picture-1.png",
        "themes/theme/images/wall-stone.png",
        "widgets/widget/widget.json",
    ] {
        assert!(
            files.iter().any(|own| own == file),
            "{file} not in {files:?}"
        );
    }
    for gone in ["anna", "holiday", "secret", "192.168", "nas.lan"] {
        let is_there = files.iter().any(|file| file.contains(gone));
        assert!(
            !is_there && !all.to_lowercase().contains(gone),
            "{gone} in {files:?}"
        );
    }
}

#[test]
fn a_theme_alone_goes_with_the_pictures_its_author_says_yes_to() {
    let maker = Maker::open("sending-theme");
    wears_pictures(&maker, "Night");
    maker.signs_in();
    let look = |chosen: &[&str]| {
        let chosen: Vec<Value> = chosen.iter().map(|id| json!({ "id": id })).collect();
        let more = json!({ "kind": "theme", "title": "Night", "chosen": chosen });
        let (status, told) = maker.look_with("mine/night", "night", "1.0.0", &more);
        assert_eq!(status, 201, "{told}");
        told
    };
    let none = look(&[]);
    assert_eq!(choices(&none), WORN.map(|id| (id, false)));
    assert!(
        !none["drawn"].to_string().contains(".png"),
        "{}",
        none["drawn"]
    );
    assert!(
        none["left"].to_string().contains("1 picture in the folder"),
        "{}",
        none["left"]
    );
    let one = look(&WORN[..1]);
    assert_eq!(one["findings"], json!([]));
    let (files, all) = maker.published(&one, "acme.night");
    let pictures: Vec<_> = files
        .iter()
        .filter(|file| file.contains("images/"))
        .collect();
    assert_eq!(pictures, ["themes/night/images/picture-1.png"]);
    assert!(
        all.contains("picture-1.png") && !all.contains("emma"),
        "{files:?}"
    );
}

#[test]
fn a_widget_alone_is_asked_about_as_one_on_a_screen_is() {
    let maker = Maker::open("sending-widget");
    let widget = json!({
        "format": 1, "title": "Load", "icon": "cpu",
        "settings": [{ "type": "text", "id": "code", "title": "Code", "default": "#4711" }],
        "presets": [{ "id": "cam-192-168-1-20", "title": "Cam 192.168.1.20", "settings": { "code": "a" } }],
        "layouts": { "emma-s-room": { "text": "Hush" } },
        "view": { "button": "Play", "tap": { "do": "media.play" } },
    });
    put(
        &maker,
        "mine/widgets/load/widget.json",
        widget.to_string().as_bytes(),
    );
    maker.signs_in();
    // Without its only touch there is nothing left of it. It is asked about all the same, and isn't sent.
    let none = maker.sees("1.0.0");
    assert_eq!(
        (choices(&none), &none["waits"]),
        (vec![("touch media.play", false)], &json!(true))
    );
    let texts = says(&none, "texts", "say");
    for text in ["#4711", "Hush", "emma-s-room", "cam-192-168-1-20"] {
        assert!(texts.contains(&text), "{text} not in {texts:?}");
    }
    let (status, told) = maker.send(&none);
    assert_eq!(
        (status, &told["error"]["code"]),
        (409, &json!("send-look")),
        "{told}"
    );
    let more = json!({ "chosen": [{ "id": "touch media.play" }] });
    let (_, one) = maker.look_with("mine/load", "load", "1.0.0", &more);
    assert!(
        choices(&one) == [("touch media.play", true)] && one.get("waits").is_none(),
        "{one}"
    );
    assert_eq!(maker.send(&one).0, 200);
}
