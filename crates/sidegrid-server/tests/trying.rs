//! Packages of the made-up Themely that are tried before they are installed: whatever happens, nothing of one stays, and no display has it.
#[path = "support/plugin_stand_ins.rs"]
mod plugin_stand_ins;
#[path = "support/studio.rs"]
mod studio;
mod support;
#[path = "support/themely.rs"]
mod themely;

use plugin_stand_ins::{Made, StandIn};
use serde_json::{Value, json};
use sidegrid_formats::{Kind, create, types};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use studio::{STAND_IN, Studio};
use themely::{ROOT, Themely, whole};

const SOURCES: &str = "clock,themely";
const WIDGET: &str = "acme.note";
const PAGE: &str = "acme.page";
const BOX: &str = "acme.box";
const THEMES: usize = 10;

/// Not a test: the server itself, as in market.rs.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    sidegrid_formats::signed::stand_in(&std::env::var(ROOT).expect("a key"));
    let _ = sidegrid_server::serve::run(None);
}

fn theme(n: usize) -> String {
    format!("acme.theme-{n}")
}

struct Shop {
    themely: Arc<Themely>,
    between: Arc<StandIn>,
    studio: Studio,
    _made: Made,
}

impl Shop {
    /// With so many themes, and beside them a widget, one with a web page and a plugin.
    fn open(name: &str, themes: usize) -> Self {
        let made = Made::new(name);
        let new = |kind, id: &str| create(kind, id, &made.folder).expect("a package");
        let mut all: Vec<_> = (0..themes).map(|n| new(Kind::Theme, &theme(n))).collect();
        let widget = new(Kind::Widget, WIDGET);
        let file = widget.join("widgets/note/widget.json");
        let mut doc: Value = serde_json::from_slice(&fs::read(&file).expect("read")).expect("JSON");
        doc.as_object_mut().expect("a widget").remove("view");
        doc["script"] = "view.js".into();
        doc["reads"] = json!(["clock.day"]);
        fs::write(&file, doc.to_string()).expect("written");
        let script = "export const view = () => ({ text: \"Hello\" });";
        fs::write(file.with_file_name("view.js"), script).expect("written");
        let page = new(Kind::Widget, PAGE);
        let doc = json!({ "format": 1, "title": "Page", "icon": "globe", "view": { "web": "https://acme.example/" } });
        fs::write(page.join("widgets/page/widget.json"), doc.to_string()).expect("written");
        all.extend([widget, page, new(Kind::Plugin, BOX)]);
        let (themely, between) = Themely::start(&all);
        let root = [(ROOT, themely.root.as_str())];
        let studio = Studio::with(name, between.at, SOURCES, &root);
        Self {
            themely,
            between,
            studio,
            _made: made,
        }
    }

    fn tries(&self, id: &str) -> (u16, Value) {
        let path = format!("/api/market/{id}/try");
        let (status, told) = self.studio.ask("POST", &path, &Value::Null);
        if status == 201 {
            let _: types::WireMarketTry =
                serde_json::from_value(told.clone()).expect("as the schema");
        }
        (status, told)
    }

    fn ends(&self, id: &str) {
        let path = format!("/api/market/{id}/try");
        assert_eq!(self.studio.ask("DELETE", &path, &Value::Null).0, 204);
    }

    fn status(&self, path: &str) -> u16 {
        self.studio.server.as_app("GET", path, &[], b"").status
    }

    /// The code is typed in at Themely, and the user says yes.
    fn signs_in(&self) {
        let path = "/api/market-account/sign-in";
        let (_, told) = self.studio.ask("POST", path, &Value::Null);
        let code = told["signIn"]["code"].as_str().expect("a code");
        self.themely.press("approve", code);
        // What is in the library is asked for last, and with the sign-in too.
        self.studio.wait("it is signed in", || {
            let told = self.studio.get("/api/market-account");
            (told["state"] == "in" && told["library"].is_object()).then_some(())
        });
    }

    /// Changes a file of what is tried now, behind the back of the server.
    fn changes(&self, file: &str) {
        let mut all = BTreeMap::new();
        files(&self.studio.server.root.join("packages"), &mut all);
        let own = all.keys().find(|own| Path::new(own).ends_with(file));
        let own = own.expect("it is tried");
        let was = fs::read_to_string(own).expect("read");
        fs::write(own, was + "\n").expect("written");
    }

    /// Waits until so many folders of packages that aren't installed are there.
    fn has_left(&self, count: usize) {
        self.studio.wait(&format!("{count} are left"), || {
            (unpacked(&self.studio.server.root) == count).then_some(())
        });
    }
}

fn unpacked(root: &Path) -> usize {
    let names = fs::read_dir(root.join("packages")).into_iter().flatten();
    let names = names.flatten().map(|own| own.file_name());
    names
        .filter(|name| name.to_string_lossy().starts_with("sidegrid-"))
        .count()
}

/// Every file of the user's and of how this PC is set up. What is written by itself while the server runs isn't in it.
fn files(folder: &Path, found: &mut BTreeMap<String, Vec<u8>>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = path.display().to_string();
        if path.is_dir() {
            files(&path, found);
        } else if !name.contains("history.db") {
            found.insert(name, fs::read(&path).unwrap_or_default());
        }
    }
}

fn kept(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    for folder in ["mine", "state", "drafts", "backups", "packages"] {
        files(&root.join(folder), &mut found);
    }
    found
}

#[test]
fn ten_are_tried_and_nothing_of_them_stays() {
    let shop = Shop::open("trying", THEMES);
    let root = shop.studio.server.root.clone();
    let displays = json!({ "format": 1, "displays": [{ "id": "desk", "title": "Desk", "kind": "window", "monitor": "Example 27", "screen": "sidegrid/starter" }] });
    let (body, new) = (displays.to_string(), [("If-None-Match", "*")]);
    let app = &shop.studio.server;
    let saved = app.as_app("PUT", "/api/files/displays", &new, body.as_bytes());
    assert!(saved.status < 300, "{}", saved.status);

    // Somebody is signed in, so there is a token that could go along.
    shop.signs_in();
    let before = shop.between.asked().len();

    let market = shop.studio.get("/api/market?now=true");
    let all = market["packages"].as_array().expect("a list").iter();
    let tried: Vec<_> = all
        .filter(|own| own["tries"] == true)
        .map(|own| own["id"].as_str().expect("an id"))
        .collect();
    assert_eq!(tried.len(), THEMES + 1, "{tried:?}");
    assert!(!tried.contains(&PAGE) && !tried.contains(&BOX));
    for id in [PAGE, BOX] {
        assert_eq!(shop.tries(id).0, 422, "{id}");
    }

    let screen = || shop.studio.get("/api/screen?display=desk");
    let parts = || shop.studio.get("/api/parts");
    let (files_before, screen_before, parts_before) = (kept(&root), screen(), parts());
    let (mut last, mut version) = (String::new(), Value::Null);
    for n in 0..THEMES {
        let id = theme(n);
        let (status, told) = shop.tries(&id);
        assert_eq!(status, 201, "{told}");
        let at = format!("/api/market-try/{}", told["key"].as_str().expect("a key"));
        let name = told["themes"][0]["name"].as_str().expect("a name");
        let theme = shop.studio.get(&format!("{at}/themes/{name}"));
        // What an effect of one did isn't held against the next.
        assert!(theme["version"] != "" && theme["version"] != version);
        version = theme["version"].clone();
        let _: types::WireTheme = serde_json::from_value(theme).expect("as the schema");
        // It is there under its key alone, and the one before is gone.
        assert_eq!(shop.status(&format!("/api/themes/{name}")), 404);
        assert_eq!(shop.status(&format!("{at}/themes/acme.other/{name}")), 404);
        assert_eq!(shop.status(&format!("{at}/themes/{id}/..%2F..")), 404);
        assert!(last.is_empty() || shop.status(&last) == 404);
        shop.has_left(1);
        assert_eq!(
            (screen(), parts()),
            (screen_before.clone(), parts_before.clone())
        );
        last = at;
    }
    // Only who tries it ends it.
    shop.ends(&theme(0));
    assert_eq!(shop.status(&last), 200);
    shop.ends(&theme(THEMES - 1));
    assert_eq!(shop.status(&last), 404);
    shop.has_left(0);
    assert_eq!(kept(&root), files_before);

    // The script of a widget is there as long as scripts may run.
    let script_of = |told: &Value| {
        let key = told["key"].as_str().expect("a key");
        format!("/api/market-try/{key}/widgets/acme.note/note/view.js")
    };
    let script = script_of(&shop.tries(WIDGET).1);
    assert_eq!(shop.status(&script), 200);

    // With files that are others now than those that were checked it is over, and so with a theme.
    shop.changes("widgets/note/view.js");
    assert_eq!(shop.status(&script), 404);
    shop.has_left(0);
    let (_, told) = shop.tries(&theme(0));
    let key = told["key"].as_str().expect("a key");
    let name = told["themes"][0]["name"].as_str().expect("a name");
    let own = name.split('/').next_back().expect("a name");
    let of_it = format!("/api/market-try/{key}/themes/{name}");
    assert_eq!(shop.status(&of_it), 200);
    shop.changes(&format!("themes/{own}/theme.json"));
    assert_eq!(shop.status(&of_it), 404);
    shop.has_left(0);
    let script = script_of(&shop.tries(WIDGET).1);
    assert_eq!(shop.status(&script), 200);
    // Themely takes it back meanwhile.
    shop.themely.press("pull", WIDGET);
    shop.studio.get("/api/market?now=true");
    assert_eq!(shop.status(&script), 404);
    shop.has_left(0);

    // One that costs something isn't tried, whatever is said of its price, and nobody is sent to sign in or to buy.
    let costs = || {
        let (status, told) = shop.tries(&theme(1));
        let say = told["error"]["say"].as_str().unwrap_or_default();
        assert_eq!((status, &told["error"]["code"]), (422, &json!("package")));
        assert!(say.contains("costs something"), "{told}");
        shop.has_left(0);
    };
    shop.themely.press("price", &theme(1));
    costs();
    shop.themely
        .spoil(|path, _, said| match path.ends_with(".zip") {
            true => {
                let body = json!({ "error": { "code": "not_purchased" } });
                Some(("403 No".into(), body.to_string().into_bytes()))
            }
            false => whole(&said),
        });
    costs();
    // Themely has a newer catalog since, and which one was seen is kept. Nothing else is.
    let but_catalog = |mut all: BTreeMap<String, Vec<u8>>| {
        all.retain(|name, _| !name.ends_with("market.json"));
        all
    };
    assert_eq!(but_catalog(kept(&root)), but_catalog(files_before));
    let asked = shop.between.asked().split_off(before);
    assert!(asked.iter().any(|own| own.path.ends_with(".zip")));
    assert!(
        asked
            .iter()
            .all(|own| own.header("authorization").is_none())
    );
    assert!(asked.iter().all(|own| !own.path.contains("purchases")));
}

/// Lets go of what is held back, also when the test fails: a thread that waits for ever keeps the made-up Themely running.
struct LetsGo(Arc<AtomicBool>);

impl Drop for LetsGo {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[test]
fn a_stop_in_the_middle_leaves_nothing() {
    let mut shop = Shop::open("trying-stop", 2);
    shop.studio.get("/api/market?now=true");
    let (one, other) = (theme(0), theme(1));
    // Its file doesn't come before that is let go.
    let is_held = Arc::new(AtomicBool::new(true));
    let held = Arc::clone(&is_held);
    let lets_go = LetsGo(is_held);
    let slow = format!("{one}/0.1.0.zip");
    shop.themely.spoil(move |path, _, said| {
        while path.ends_with(&slow) && held.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(5));
        }
        whole(&said)
    });
    let while_it_comes = |then: &dyn Fn()| {
        std::thread::scope(|all| {
            let asked = shop.between.count(".zip");
            let first = all.spawn(|| shop.tries(&one));
            shop.studio.wait("its file is asked for", || {
                (shop.between.count(".zip") > asked).then_some(())
            });
            then();
            // Whoever waited for it hears of it at once, and not when the file is there.
            let (status, told) = first.join().expect("an answer");
            assert_eq!(status, 422, "{told}");
        });
    };
    while_it_comes(&|| shop.ends(&one));
    shop.has_left(0);
    while_it_comes(&|| assert_eq!(shop.tries(&other).0, 201));
    drop(lets_go);
    shop.has_left(1);

    // The server is ended while one is tried: what is left is gone after the next start.
    let (status, told) = shop.tries(&other);
    assert_eq!(status, 201, "{told}");
    shop.studio.server.child.kill().expect("ended");
    let root = [(ROOT, shop.themely.root.as_str())];
    shop.studio.starts(shop.between.at, SOURCES, &root);
    shop.has_left(0);
    let at = format!("/api/market-try/{}", told["key"].as_str().expect("a key"));
    assert_eq!(shop.status(&at), 404);
}
