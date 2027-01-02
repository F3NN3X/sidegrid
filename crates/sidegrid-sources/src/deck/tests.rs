//! Against a stand-in for the Stream Deck app, on a port of its own.
use super::stand_in::App;
use super::{DECKS, FORGOTTEN, GONE, KEY, StreamDeck};
use crate::{Command, Connection, Recorder, Running, State, start};
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep};

const SECRET: &str = "5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb";

/// The source with a stand-in to talk to.
struct Desk {
    app: Arc<App>,
    at: SocketAddr,
    listens: Option<JoinSet<()>>,
    host: Arc<Recorder>,
    running: Running,
    saves: AtomicU64,
}

fn deck(id: &str, name: &str, columns: u32, rows: u32) -> Value {
    json!({ "id": id, "name": name, "columns": columns, "rows": rows })
}

impl Desk {
    async fn new(decks: Value) -> Self {
        let app = App::new();
        let (at, listens) = app.listen(0).await.expect("a port");
        let host = Arc::new(Recorder::new());
        let port = Some(at.port());
        let desk = Self {
            running: start(Arc::new(StreamDeck { port }), host.clone()),
            app,
            at,
            listens: Some(listens),
            host,
            saves: AtomicU64::new(0),
        };
        desk.save(decks);
        desk
    }

    /// With one deck that is open, with two pages of keys on it.
    async fn open() -> Self {
        let desk = Self::new(json!([deck("sidegrid-1", "Sidegrid 1", 5, 3)])).await;
        desk.app.answer(Some(true));
        desk.until("it is open", || desk.is("deck.connected", &json!(true)))
            .await;
        desk.app.put("Sidegrid 1", &[&["Mute", ""], &["Scene"]]);
        desk.until("its keys", || desk.title(0) == "Mute").await;
        desk
    }

    fn save(&self, decks: Value) {
        self.save_without(&[], decks);
    }

    /// The user forgot these, or gave them another name.
    fn save_without(&self, gone: &[&str], decks: Value) {
        let saves = self.saves.fetch_add(1, Ordering::SeqCst);
        let gone = gone.iter().map(|name| json!({ "name": name, "at": saves }));
        let mut saved = Connection::new("stream-deck", "Stream Deck")
            .with_field(DECKS, decks)
            .with_field(FORGOTTEN, gone.collect::<Value>())
            .with_secret(KEY, SECRET);
        saved.saves = saves;
        self.host.set_connections("deck", vec![saved]);
    }

    async fn until(&self, what: &str, is: impl Fn() -> bool) {
        let began = Instant::now();
        while !is() {
            let late = began.elapsed() > Duration::from_secs(10);
            assert!(!late, "{what}: {:?}, {:?}", self.app.heard(), self.says());
            sleep(Duration::from_millis(5)).await;
        }
    }

    fn is(&self, name: &str, value: &Value) -> bool {
        self.host.values().get(name) == Some(value)
    }

    fn says(&self) -> Option<State> {
        let mut states = self.host.states().into_iter().rev();
        states.next().map(|(_, state)| state)
    }

    fn is_stopped(&self, part: &str) -> bool {
        matches!(self.says(), Some(State::Stopped { say, .. }) if say.contains(part))
    }

    fn key(&self, key: usize) -> Value {
        let values = self.host.values();
        let keys = values.get("deck.sidegrid-1.keys");
        keys.map(|keys| keys[key].clone()).unwrap_or_default()
    }

    fn title(&self, key: usize) -> Value {
        self.key(key)["title"].clone()
    }

    fn ask(&self, name: &str, with: Value) {
        let name = name.to_string();
        assert!(self.running.command(Command { name, with }));
    }

    fn finger(&self, finger: &str, key: &str) {
        let with = json!({ "deck": "sidegrid-1", "key": key, "finger": finger, "by": "page" });
        self.ask("deck.press", with);
    }

    /// What the deck heard of its keys, in order.
    fn presses(&self) -> Vec<String> {
        let heard = self.app.heard().into_iter();
        let own = heard.filter_map(|line| line.strip_prefix("Sidegrid 1: ").map(str::to_string));
        own.filter(|l| l.starts_with("down") || l.starts_with("up"))
            .collect()
    }

    async fn pressed(&self, all: &[&str]) {
        self.until(&format!("{all:?}"), || self.presses().len() >= all.len())
            .await;
        assert_eq!(self.presses(), all);
    }
}

#[tokio::test]
async fn it_asks_once_and_after_a_no_only_when_pair_is_pressed() {
    let decks = json!([
        deck("sidegrid-1", "Sidegrid 1", 5, 3),
        deck("sidegrid-2", "Sidegrid 2", 5, 3)
    ]);
    let mut desk = Desk::new(decks.clone()).await;
    // The code is made from the public key, as the app does it.
    desk.until("the code", || desk.is_stopped("Confirm the code e95918"))
        .await;
    let asks = || desk.app.heard().iter().filter(|l| *l == "asks").count();
    desk.app.answer(Some(false));
    desk.until("the no", || desk.is_stopped("Select Pair"))
        .await;
    sleep(Duration::from_millis(200)).await;
    assert_eq!(asks(), 1, "it didn't ask by itself");

    // Pair saves the connection as it is.
    desk.app.answer(None);
    desk.save(decks.clone());
    desk.until("asked again", || asks() == 2).await;
    desk.until("the code again", || desk.is_stopped("Confirm the code"))
        .await;
    desk.app.answer(Some(true));
    let both = ["Phone", "IPStudio", "Sidegrid 1", "Sidegrid 2"];
    desk.until("both are there", || desk.app.names().len() == 4)
        .await;
    let mut names = desk.app.names();
    names[2..].sort();
    assert_eq!(names, both);
    desk.until("it is ok", || desk.says() == Some(State::Ok { note: None }))
        .await;

    // Started again, the app knows it. What it wanted to ask is over with that.
    desk.running.stop().await;
    let told = desk.host.states().len();
    let port = Some(desk.at.port());
    desk.running = start(Arc::new(StreamDeck { port }), desk.host.clone());
    desk.until("it is ok again", || {
        let states = desk.host.states();
        states[told..]
            .iter()
            .any(|(_, s)| matches!(s, State::Ok { .. }))
    })
    .await;

    desk.app.answer(None);
    let before = asks();
    desk.app.distrust();
    desk.until("taken back", || desk.is_stopped("Select Pair"))
        .await;
    sleep(Duration::from_millis(200)).await;
    assert_eq!(asks(), before, "it didn't ask by itself");
    let told = format!(
        "{:?} {:?} {:?}",
        desk.host.states(),
        desk.host.log(),
        desk.host.values()
    );
    assert!(!told.contains(SECRET), "the key is told to nobody");
    desk.running.stop().await;
}

#[tokio::test]
async fn keys_come_page_by_page_and_a_press_goes_down_and_up() {
    let desk = Desk::open().await;
    desk.until("the picture", || desk.key(0)["picture"].is_string())
        .await;
    let first = desk.key(0);
    let name = "deck.sidegrid-1.keys.0.picture";
    let (kind, bytes) = desk.host.picture_of(name).expect("a picture");
    assert_eq!((kind.as_str(), &bytes[1..4]), ("image/png", &b"PNG"[..]));
    let keys = &desk.host.values()["deck.sidegrid-1.keys"];
    assert_eq!(keys.as_array().map(Vec::len), Some(15));
    assert_eq!(
        keys[14],
        json!({ "id": "14", "title": null, "picture": null })
    );

    desk.ask("deck.page", json!({ "deck": "sidegrid-1", "to": "2" }));
    desk.until("page 2", || desk.title(0) == "Scene").await;
    assert!(desk.is("deck.sidegrid-1.page", &json!(2)));
    assert!(desk.is("deck.sidegrid-1.pages", &json!(2)));
    assert_ne!(desk.key(0)["picture"], first["picture"]);
    desk.ask(
        "deck.page",
        json!({ "deck": "sidegrid-1", "to": "previous" }),
    );
    desk.until("page 1", || desk.title(0) == "Mute").await;

    desk.ask("deck.press", json!({ "deck": "sidegrid-1", "key": "4" }));
    desk.ask("deck.press", json!({ "deck": "sidegrid-1", "key": "15" }));
    desk.ask("deck.press", json!({ "deck": "other", "key": "1" }));
    desk.finger("down", "2");
    desk.finger("up", "2");
    desk.pressed(&["down 4", "up 4", "down 2", "up 2"]).await;
    desk.running.stop().await;
}

/// The page is gone, says nothing any more, or the source stops.
#[tokio::test]
async fn a_key_goes_up_when_its_finger_is_gone() {
    let desk = Desk::open().await;
    desk.finger("down", "1");
    desk.pressed(&["down 1"]).await;
    desk.ask(GONE, json!({ "by": "other" }));
    desk.ask(GONE, json!({ "by": "page" }));
    desk.pressed(&["down 1", "up 1"]).await;

    let began = Instant::now();
    desk.finger("down", "2");
    sleep(Duration::from_millis(700)).await;
    desk.finger("still", "2");
    desk.pressed(&["down 1", "up 1", "down 2", "up 2"]).await;
    assert!(
        began.elapsed() > Duration::from_millis(1600),
        "it was still there"
    );

    desk.finger("down", "3");
    desk.until("down 3", || desk.presses().len() == 5).await;
    let app = Arc::clone(&desk.app);
    desk.running.stop().await;
    let began = Instant::now();
    while app.heard().last().is_none_or(|l| l != "Sidegrid 1: up 3") {
        assert!(
            began.elapsed() < Duration::from_secs(5),
            "{:?}",
            app.heard()
        );
        sleep(Duration::from_millis(5)).await;
    }
}

#[tokio::test]
async fn a_key_that_is_held_goes_up_before_the_pc_sleeps() {
    let desk = Desk::open().await;
    desk.finger("down", "1");
    desk.pressed(&["down 1"]).await;
    let began = Instant::now();
    crate::asleep::falls().await;
    desk.pressed(&["down 1", "up 1"]).await;
    assert!(
        began.elapsed() < Duration::from_millis(900),
        "not by its age"
    );
    crate::asleep::ends();
    desk.finger("still", "1");
    desk.finger("down", "2");
    desk.pressed(&["down 1", "up 1", "down 2"]).await;
    desk.running.stop().await;
}

#[tokio::test]
async fn a_link_that_is_cut_leaves_no_key_down_and_comes_back() {
    let mut desk = Desk::open().await;
    desk.finger("down", "1");
    desk.pressed(&["down 1"]).await;
    desk.app.cut();
    desk.pressed(&["down 1", "up 1"]).await;
    // The finger is still there, and doesn't press it once more.
    desk.finger("still", "1");
    desk.until("it is back", || desk.title(0) == "Mute").await;
    sleep(Duration::from_millis(100)).await;
    assert_eq!(desk.presses().len(), 2);
    assert_eq!(desk.app.names().len(), 3, "it is the same deck");

    // The app ends, and is started again later.
    desk.listens = None;
    desk.app.cut();
    desk.until("not running", || desk.is_stopped("isn't running"))
        .await;
    assert!(desk.key(0).is_null());
    assert!(desk.is("deck.connected", &json!(false)));
    let (_, listens) = desk.app.listen(desk.at.port()).await.expect("the port");
    desk.listens = Some(listens);
    desk.until("it is back", || desk.title(0) == "Mute").await;
    desk.running.stop().await;
}

#[tokio::test]
async fn a_deck_is_renamed_gets_another_grid_and_is_forgotten() {
    let mut desk = Desk::open().await;
    desk.finger("down", "14");
    desk.pressed(&["down 14"]).await;
    desk.save(json!([deck("sidegrid-1", "Sidegrid 1", 2, 1)]));
    desk.pressed(&["down 14", "up 14"]).await;
    let grid = |name: &str| {
        let mut decks = desk.app.decks().into_iter();
        decks.find(|d| d.name == name).map(|d| d.grid)
    };
    desk.until("the grid", || grid("Sidegrid 1") == Some((2, 1)))
        .await;

    // The same deck here, and another one in the app.
    let renamed = json!([deck("sidegrid-1", "Desk", 2, 1)]);
    desk.save_without(&["Sidegrid 1"], renamed);
    desk.until("the name", || {
        desk.app.names() == ["Phone", "IPStudio", "Desk"] && desk.key(0).is_object()
    })
    .await;
    assert!(desk.is("deck.sidegrid-1.name", &json!("Desk")));

    // Forgotten while the app is away: it goes when the app is back. What isn't ours stays.
    desk.listens = None;
    desk.app.cut();
    desk.until("not running", || desk.is_stopped("isn't running"))
        .await;
    desk.save_without(&["Desk"], json!([]));
    desk.until("it is empty", || desk.is("deck.decks", &json!([])))
        .await;
    let (_, listens) = desk.app.listen(desk.at.port()).await.expect("the port");
    desk.listens = Some(listens);
    desk.until("it went", || desk.app.names() == ["Phone", "IPStudio"])
        .await;
    assert!(desk.is("deck.sidegrid-1.name", &Value::Null));
    desk.running.stop().await;
}

/// An older backup was put back, or the file was lost.
#[tokio::test]
async fn only_a_deck_that_the_user_forgot_or_renamed_goes_from_the_app() {
    let mut desk = Desk::open().await;
    let first = |name: &str| deck("sidegrid-1", name, 5, 3);
    let second = deck("sidegrid-2", "Desk", 5, 3);
    desk.save(json!([first("Sidegrid 1"), second]));
    desk.until("both", || desk.app.names().len() == 4).await;
    desk.save(json!([first("Sidegrid 1")]));
    desk.until("one", || desk.is("deck.sidegrid-2.name", &Value::Null))
        .await;
    desk.listens = None;
    desk.app.cut();
    desk.until("not running", || desk.is_stopped("isn't running"))
        .await;
    desk.save(json!([deck("sidegrid-3", "Sidegrid 3", 5, 3)]));
    let (_, listens) = desk.app.listen(desk.at.port()).await.expect("the port");
    desk.listens = Some(listens);
    let all = ["Phone", "IPStudio", "Sidegrid 1", "Desk", "Sidegrid 3"];
    desk.until("another one", || desk.app.names() == all).await;

    // Wanted again, each is the one it was.
    desk.save(json!([first("Sidegrid 1"), second]));
    desk.until("its keys", || desk.title(0) == "Mute").await;
    desk.until("the other", || {
        let decks = &desk.host.values()["deck.decks"];
        decks[1]["state"] == "ready"
    })
    .await;
    assert_eq!(desk.app.names(), all);

    // The user made one with this name. Neither that one nor the old one is touched.
    desk.save_without(&["Sidegrid 1"], json!([first("phone"), second]));
    let say = "Deck phone already exists in the Stream Deck app. Choose another name.";
    desk.until(
        "it is refused",
        || matches!(desk.says(), Some(State::Ok { note: Some(note) }) if note.contains(say)),
    )
    .await;
    assert_eq!(desk.app.names(), all);
    desk.save_without(&["phone"], json!([first("Left"), second]));
    let left = ["Phone", "IPStudio", "Desk", "Sidegrid 3", "Left"];
    desk.until("renamed", || desk.app.names() == left).await;
    desk.running.stop().await;
}

/// Each deck waited for the disk with something in its hand that a command needed too, and then neither went on.
#[tokio::test]
async fn a_disk_that_is_slow_holds_nothing_up() {
    let desk = Desk::new(json!([])).await;
    desk.host.set_writing(Duration::from_millis(150));
    desk.app.answer(Some(true));
    desk.save(json!([deck("sidegrid-1", "Sidegrid 1", 5, 3)]));
    desk.until("it is there", || desk.app.names().len() == 3)
        .await;
    for _ in 0..10 {
        desk.ask("deck.press", json!({ "deck": "sidegrid-1", "key": "1" }));
        sleep(Duration::from_millis(10)).await;
    }
    desk.until("it is open", || desk.is("deck.connected", &json!(true)))
        .await;
    desk.running.stop().await;
}
