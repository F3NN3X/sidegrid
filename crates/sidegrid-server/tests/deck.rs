//! The Stream Deck from pairing to a finger on a display, with a stand-in for the app: nothing here reaches the one on this PC.
#[path = "support/studio.rs"]
mod studio;
mod support;

use serde_json::{Value, json};
use sidegrid_server::connections::Saved;
use sidegrid_server::store::Store;
use sidegrid_sources::deck::stand_in::App;
use sidegrid_sources::deck::{DECKS, KEY};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use studio::{STAND_IN, Studio, which, with};
use support::{Page, told};

/// Not a test: the server itself, in a process that asks nobody on the internet. The tests start it.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    let _ = sidegrid_server::serve::run(None);
}

/// The app, on a thread of its own.
fn app() -> (Arc<App>, SocketAddr) {
    let app = App::new();
    let (own, (say, said)) = (Arc::clone(&app), std::sync::mpsc::channel());
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        runtime.block_on(async move {
            let (at, mut listens) = own.listen(0).await.expect("a port");
            say.send(at).expect("told");
            listens.join_next().await;
        });
    });
    (app, said.recv().expect("its address"))
}

/// The key a connection has, opened as the server does it, from a copy of its files.
fn key_in(root: &Path) -> String {
    let copy = root.with_extension("copy");
    std::fs::create_dir_all(copy.join("state")).expect("a folder");
    for file in ["state/connections.json", "state/secrets.json"] {
        std::fs::copy(root.join(file), copy.join(file)).expect("copied");
    }
    let saved = Saved::new(Arc::new(Store::open(&copy, "test")));
    let key = saved.of("deck")[0].secrets[KEY].expose().to_string();
    let _ = std::fs::remove_dir_all(&copy);
    key
}

const LINE: &str = "Sidegrid 1: ";

struct Desk {
    app: Arc<App>,
    studio: Studio,
    /// The connection.
    id: String,
}

impl Desk {
    /// With two decks that the app trusts, and two keys on the first one.
    fn start(name: &str) -> Self {
        let (app, at) = app();
        let port = at.port().to_string();
        let more = [("SIDEGRID_STREAM_DECK_PORT", port.as_str())];
        let studio = Studio::with(name, at, "deck", &more);
        let none = studio.ask("POST", "/api/decks", &json!({}));
        assert_eq!(none.0, 404, "nothing is connected");
        let id = studio.add(&json!({ "for": "deck" }));
        assert!(studio.until(&id, "ok").contains("Add a deck"));
        for deck in [
            json!({}),
            json!({ "name": "Desk", "columns": 2, "rows": 1 }),
        ] {
            assert_eq!(studio.ask("POST", "/api/decks", &deck).0, 201);
        }
        let desk = Self { app, studio, id };
        assert!(desk.studio.until(&desk.id, "wrong").contains("the code"));
        desk.app.answer(Some(true));
        desk.studio.until(&desk.id, "ok");
        desk.studio
            .wait("both decks", || (desk.app.names().len() == 4).then_some(()));
        desk.app.put("Sidegrid 1", &[&["Mute", "Scene"]]);
        desk.app.put("Desk", &[&["Private"]]);
        for (deck, title) in [("sidegrid-1", "Mute"), ("sidegrid-2", "Private")] {
            let name = format!("deck.{deck}.keys");
            desk.studio.value(&name, &|keys| keys[0]["title"] == title);
        }
        desk
    }

    fn picture(&self, deck: &str) -> String {
        let name = format!("deck.{deck}.keys");
        self.studio.wait("its picture", || {
            let now = self.studio.get(&format!("/api/values/now?names={name}"));
            let picture = &now["set"][&name][0]["picture"];
            picture.as_str().map(str::to_string)
        })
    }

    /// What was pressed on the first deck.
    fn pressed(&self, all: &[&str]) {
        self.studio.wait(&format!("{all:?}"), || {
            let heard = self.app.heard();
            let own = heard.iter().filter_map(|line| line.strip_prefix(LINE));
            let own: Vec<_> = own.collect();
            assert!(all.starts_with(&own), "{own:?}");
            (own == all).then_some(())
        });
    }
}

/// A display with the first deck on its screen, and what it asks with.
struct Display<'a>(&'a Studio, String);

impl<'a> Display<'a> {
    fn pair(studio: &'a Studio) -> Self {
        let screen = json!({
            "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
            "theme": "sidegrid/classic",
            "pages": [{ "id": "one", "title": "One", "cards": [
                { "id": "a", "widget": "sidegrid/deck", "at": [0, 0, 2, 2], "settings": { "deck": "sidegrid-1" } }
            ] }]
        });
        let new = [("If-None-Match", "*")];
        let body = screen.to_string();
        let path = "/api/files/screens/desk";
        let put = studio.server.as_app("PUT", path, &new, body.as_bytes());
        assert_eq!(put.status, 201, "{}", String::from_utf8_lossy(&put.body));
        let key = studio.server.pair("displays");
        let display = Self(studio, format!("Bearer {key}"));
        let show = json!({ "display": "desk", "screen": "mine/desk" });
        assert_eq!(studio.ask("POST", "/api/control", &show).0, 204);
        display
    }

    fn ask(&self, method: &str, path: &str, body: &Value) -> u16 {
        let body = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        let key = [("Authorization", self.1.as_str())];
        let done = self.0.server.ask(method, path, &key, body.as_bytes());
        done.status
    }

    fn press(&self, deck: &str, more: &Value) -> u16 {
        let mut body = json!({ "do": "deck.press", "with": { "deck": deck, "key": "1" } });
        for (key, value) in more.as_object().into_iter().flatten() {
            body[key] = value.clone();
        }
        self.ask("POST", "/api/do", &body)
    }

    /// Whether it may press keys.
    fn may_press(&self, may: bool) {
        let path = "/api/files/displays";
        let now = self.0.server.as_app("GET", path, &[], b"");
        let version = now.header("etag").expect("a version").to_string();
        let mut doc = told(&now);
        doc["displays"][0]["press"] = may.into();
        let from = [("If-Match", version.as_str())];
        let body = doc.to_string();
        let done = self.0.server.as_app("PUT", path, &from, body.as_bytes());
        assert_eq!(done.status, 200, "{}", String::from_utf8_lossy(&done.body));
    }

    /// A live connection, and its id.
    fn open(&self) -> (Page, String) {
        let mut page = Page::with(&self.0.server, &self.1, "names=");
        let line = page.until("\"connection\":").expect("who it is");
        let line = line.trim_start_matches("data: ");
        let open: Value = serde_json::from_str(line).expect("JSON");
        let id = open["connection"].as_str().expect("an id").to_string();
        (page, id)
    }
}

#[test]
fn a_display_presses_the_deck_on_its_screen_when_it_may_and_leaves_no_key_down() {
    let desk = Desk::start("deck-press");
    let (own, other) = (desk.picture("sidegrid-1"), desk.picture("sidegrid-2"));
    let display = Display::pair(&desk.studio);
    assert_eq!(display.ask("GET", &own, &Value::Null), 200);
    assert_eq!(display.ask("GET", &other, &Value::Null), 404);
    let keys = |deck: &str| format!("/api/values/now?names=deck.{deck}.keys");
    assert_eq!(display.ask("GET", &keys("sidegrid-1"), &Value::Null), 200);
    assert_eq!(display.ask("GET", &keys("sidegrid-2"), &Value::Null), 403);

    let whole = json!({});
    assert_eq!(display.press("sidegrid-1", &whole), 403, "it is off");
    display.may_press(true);
    assert_eq!(display.press("sidegrid-2", &whole), 403, "not on it");
    assert_eq!(display.press("sidegrid-1", &whole), 202);
    desk.pressed(&["down 1", "up 1"]);

    let (page, id) = display.open();
    let finger = |finger: &str| json!({ "finger": finger, "connection": id });
    let (_studio, theirs) = {
        let mut page = Page::open(&desk.studio.server, "");
        let line = page.until("\"connection\":").expect("who it is");
        let open: Value = serde_json::from_str(line.trim_start_matches("data: ")).expect("JSON");
        (page, open["connection"].clone())
    };
    let wrong = json!({ "finger": "down", "connection": theirs });
    assert_eq!(display.press("sidegrid-1", &wrong), 409, "not its own");
    assert_eq!(
        display.press("sidegrid-1", &json!({ "finger": "down" })),
        409
    );
    assert_eq!(display.press("sidegrid-1", &finger("down")), 202);
    // It isn't allowed any more, and the key goes up all the same.
    display.may_press(false);
    assert_eq!(display.press("sidegrid-1", &finger("still")), 403);
    assert_eq!(display.press("sidegrid-1", &finger("up")), 202);
    desk.pressed(&["down 1", "up 1", "down 1", "up 1"]);

    display.may_press(true);
    assert_eq!(display.press("sidegrid-1", &finger("down")), 202);
    let all = ["down 1", "up 1", "down 1", "up 1", "down 1", "up 1"];
    desk.pressed(&all[..5]);
    let began = std::time::Instant::now();
    drop(page);
    desk.pressed(&all);
    assert!(began.elapsed().as_secs() < 5, "at once, and not by silence");
}

#[test]
fn decks_are_changed_and_forgotten_and_the_key_is_never_seen() {
    let desk = Desk::start("deck-key");
    let studio = &desk.studio;
    let refused = [
        (json!({ "name": "desk" }), 422),
        (json!({ "name": "IPStudio 2" }), 422),
        (json!({ "name": " " }), 422),
        (json!({ "columns": 9 }), 422),
    ];
    for (deck, status) in refused {
        assert_eq!(studio.ask("POST", "/api/decks", &deck).0, status, "{deck}");
    }
    let path = "/api/decks/sidegrid-1";
    let change = json!({ "name": "Left", "columns": 4 });
    assert_eq!(studio.ask("PUT", path, &change).0, 204);
    let gone = studio.ask("DELETE", "/api/decks/sidegrid-2", &Value::Null);
    assert_eq!(gone.0, 204);
    studio.wait("the app has them", || {
        let mut decks = desk.app.decks().into_iter();
        let left = decks.find(|d| d.name == "Left")?;
        (left.grid == (4, 3) && desk.app.names() == ["Phone", "IPStudio", "Left"]).then_some(())
    });
    let asks = || desk.app.heard().iter().filter(|l| *l == "asks").count();
    let before = asks();

    let root = &studio.server.root;
    let key = key_in(root);
    assert_eq!(key.len(), 64);
    assert_eq!(studio.ask("POST", "/api/backups", &Value::Null).0, 201);
    studio.get("/api/files/connections");
    let mut found = Vec::new();
    let looked = with(root, &[&key], &mut found);
    assert!(looked > 5 && found.is_empty(), "{looked}: {found:?}");
    let heard = studio.heard.lock().expect("kept").clone();
    assert_eq!(which(&heard, &[&key]).count(), 0);

    // On another PC it doesn't open. Pair makes a new one, and the decks stay.
    assert_eq!(asks(), before, "nothing asks because of a deck");
    std::fs::remove_file(root.join("state/secrets.json")).expect("gone");
    assert!(studio.until(&desk.id, "key").contains("Select Pair"));
    let own = format!("/api/connections/{}", desk.id);
    assert_eq!(studio.ask("PUT", &own, &json!({ "for": "deck" })).0, 204);
    studio.until(&desk.id, "ok");
    assert_ne!(key_in(root), key);
    let all = studio.get("/api/connections");
    let decks = &all["connections"][0]["fields"][DECKS];
    assert_eq!(decks[0]["name"], "Left");
    assert_eq!(desk.app.names(), ["Phone", "IPStudio", "Left"]);
}
