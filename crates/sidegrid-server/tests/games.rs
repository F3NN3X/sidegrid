//! A game from a display: only one that is on this PC, by what its shop wrote down here, and only once the user has allowed games. All
//! shops here are made up, and what opens their addresses is the small program of these tests.
use crate::support;

use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use serde_json::{Value, json};
use sidegrid_formats::{Kind, create};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use support::{PATIENCE, Page, Server, code, command, told};

fn made_up(root: &Path) -> PathBuf {
    let shops = root.join("made-up shops");
    let write = |name: &str, bytes: &[u8]| {
        let path = shops.join(name);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("made");
        std::fs::write(path, bytes).expect("written");
    };
    let game = "\"AppState\" { \"appid\" \"10\" \"name\" \"Harbour Lights\" \"StateFlags\" \"4\" \"installdir\" \"a\" }";
    write("steam/steamapps/appmanifest_10.acf", game.as_bytes());
    let mut cover = Cursor::new(Vec::new());
    let image = DynamicImage::from(RgbImage::from_pixel(600, 900, Rgb([90, 120, 160])));
    image
        .write_to(&mut cover, ImageFormat::Jpeg)
        .expect("written");
    write(
        "steam/appcache/librarycache/10/library_600x900.jpg",
        &cover.into_inner(),
    );
    let item = json!({
        "DisplayName": "Tin Rockets", "AppName": "Wren", "CatalogNamespace": "ab12", "CatalogItemId": "cd34",
        "InstallLocation": "D:\\Made up\\Rockets", "AppCategories": ["games"],
    });
    write("epic/one.item", item.to_string().as_bytes());
    let server = Path::new(env!("CARGO_BIN_EXE_sidegrid-server"));
    let opener = server.with_file_name("examples").join("started.exe");
    let why = "build it first: cargo build -p sidegrid-build --example started";
    std::fs::copy(opener, shops.join("opener.exe")).expect(why);
    shops
}

fn screen(server: &Server, name: &str, widget: &str) -> String {
    let card = json!({ "id": "a", "widget": widget, "at": [0, 0, 4, 2] });
    screen_with(server, name, &json!([card]))
}

fn screen_with(server: &Server, name: &str, cards: &Value) -> String {
    let doc = json!({
        "format": 1, "title": name, "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic",
        "pages": [{ "id": "one", "title": "One", "cards": cards }]
    });
    let (path, new) = (
        format!("/api/files/screens/{name}"),
        [("If-None-Match", "*")],
    );
    let done = server.as_app("PUT", &path, &new, doc.to_string().as_bytes());
    assert_eq!(done.status, 201, "{}", String::from_utf8_lossy(&done.body));
    let (typed, secret) = server.wait();
    let more = json!({ "title": name, "screen": format!("mine/{name}") });
    assert_eq!(server.let_in("displays", &typed, &more).status, 201);
    let paired = told(&server.fetch(&secret));
    format!("Bearer {}", paired["key"].as_str().expect("a key"))
}

fn allow(server: &Server, safety: Value) {
    let doc = json!({
        "format": 1, "safety": safety, "games": { "own": [{ "id": "mine", "title": "My game", "program": "gone" }] }
    });
    let read = server.as_app("GET", "/api/files/settings", &[], b"");
    let version = read.header("etag").map(str::to_string);
    let from = match &version {
        Some(version) => ("If-Match", version.as_str()),
        None => ("If-None-Match", "*"),
    };
    let body = doc.to_string();
    let done = server.as_app("PUT", "/api/files/settings", &[from], body.as_bytes());
    assert!(done.status < 300, "{}", String::from_utf8_lossy(&done.body));
}

fn until<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let began = Instant::now();
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(began.elapsed() < PATIENCE, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_display_starts_a_game_that_is_here_and_nothing_else() {
    let root = std::env::temp_dir().join(format!("sidegrid-games-server-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let shops = made_up(&root);
    let mut own = command(&root);
    own.env("SIDEGRID_GAMES", &shops)
        .env("SIDEGRID_SOURCES", "games");
    let server = Server::by(root, own);
    let (wall, other) = (
        screen(&server, "wall", "sidegrid/games"),
        screen(&server, "other", "sidegrid/clock"),
    );
    let send = |key: &str, body: Value| {
        let headers = [("Authorization", key)];
        let done = server.ask("POST", "/api/do", &headers, body.to_string().as_bytes());
        let why = if done.status < 400 {
            String::new()
        } else {
            code(&done)
        };
        (done.status, why)
    };
    let press = |key: &str, id: &str| {
        send(
            key,
            json!({ "do": "games.start", "with": { "game": id }, "card": "a" }),
        )
    };
    let failed = (502, "failed".to_string());
    let opened = shops.join("opened.txt");

    // The one switch isn't enough, nor is the other.
    for safety in [
        json!({}),
        json!({ "commands": true }),
        json!({ "games": true }),
    ] {
        allow(&server, safety);
        assert_eq!(press(&wall, "steam-10"), failed);
    }
    allow(
        &server,
        json!({ "commands": true, "games": true, "try": true }),
    );
    assert_eq!(press(&wall, "steam-10"), failed, "only written down");
    allow(&server, json!({ "commands": true, "games": true }));
    let odd = [
        "steam-11",
        "steam://rungameid/10",
        "C:\\Windows\\notepad.exe",
        "own-mine",
        "epic-wren&x",
    ];
    for id in odd {
        assert_eq!(press(&wall, id), failed, "{id}");
    }
    assert_eq!(press(&other, "steam-10"), (403, "not-on-it".into()));
    let more =
        json!({ "do": "games.start", "with": { "game": "steam-10", "address": "x" }, "card": "a" });
    assert_eq!(send(&wall, more), (403, "not-on-it".into()));
    assert!(!opened.exists(), "nothing was started");

    for (at, (id, address)) in [
        ("steam-10", "steam://rungameid/10"),
        (
            "epic-wren",
            "com.epicgames.launcher://apps/ab12%3Acd34%3AWren?action=launch&silent=true",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        // One start every few seconds, whichever game it is. The same one again is the same press.
        if at > 0 {
            assert_eq!(press(&wall, id), failed, "one was started just now");
            assert!(!opened.exists());
            until("it can start again", || {
                (press(&wall, id).0 == 202).then_some(())
            });
        } else {
            assert_eq!(press(&wall, id).0, 202);
            assert_eq!(press(&wall, id).0, 202);
        }
        let text = until("it is opened", || std::fs::read_to_string(&opened).ok());
        assert_eq!(text, address);
        std::fs::remove_file(&opened).expect("read");
    }
    let all = told(&server.as_app("GET", "/api/starts", &[], b""));
    let came = |at: usize| {
        (
            all["starts"][at]["title"].clone(),
            all["starts"][at]["came"].clone(),
        )
    };
    assert_eq!(came(0), (json!("Tin Rockets"), json!("handed")));
    let tried = all["starts"]
        .as_array()
        .expect("a list")
        .iter()
        .any(|one| one["came"] == "tried");
    assert!(tried);

    // A card for one game starts that one alone.
    let card = json!({ "id": "a", "widget": "sidegrid/one-game", "at": [0, 0, 4, 2], "settings": { "game": "steam-10" } });
    let one = screen_with(&server, "one", &json!([card]));
    assert_eq!(press(&one, "epic-wren"), (403, "not-on-it".into()));
    assert_ne!(press(&one, "steam-10").0, 403);

    // One that is gone has the name it had, and made-up ones push nothing out: they are one line.
    let _listening = Page::with(&server, &wall, "names=games");
    until("the games are known", || {
        let now = told(&server.as_app("GET", "/api/values/now?names=games", &[], b""));
        now["set"]["games"].is_array().then_some(())
    });
    std::fs::remove_file(shops.join("epic/one.item")).expect("there");
    until("it is looked for", || {
        press(&wall, "epic-wren");
        let all = told(&server.as_app("GET", "/api/starts", &[], b""));
        (all["starts"][0]["came"] == "gone" && all["starts"][0]["title"] == "Tin Rockets")
            .then_some(())
    });
    let lines = || {
        let all = told(&server.as_app("GET", "/api/starts", &[], b""));
        all["starts"].as_array().expect("a list").len()
    };
    let before = lines();
    for n in 0..20 {
        assert_eq!(press(&wall, &format!("steam-9{n}")), failed);
    }
    assert_eq!(lines(), before);

    // A cover comes in the size it is drawn in, and only to a screen with games on it. They are read while somebody listens.
    let headers = [("Authorization", wall.as_str())];
    let mut page = Page::with(&server, &wall, "names=games");
    page.until("Harbour Lights").expect("the games");
    let cover = until("the games are read", || {
        let now = told(&server.ask("GET", "/api/values/now?names=games", &headers, b""));
        let mut rows = now["set"]["games"].as_array()?.iter();
        // Where they are on this PC is nobody's business.
        let said = now.to_string();
        assert!(
            !said.contains("Rockets\\") && !said.contains("librarycache"),
            "{said}"
        );
        let own = rows.find(|row| row["id"] == "steam-10")?;
        own["cover"].as_str().map(str::to_string)
    });
    let (address, _) = cover.split_once('?').expect("a size");
    let wide = |wide: u32| {
        let got = server.ask("GET", &format!("{address}?wide={wide}"), &headers, b"");
        let image = image::load_from_memory(&got.body).expect("a picture");
        (image.width(), image.height())
    };
    assert_eq!(
        (wide(150), wide(300), wide(5000)),
        ((160, 240), (320, 480), (600, 900))
    );
    let not = server.ask("GET", &cover, &[("Authorization", other.as_str())], b"");
    assert_eq!(not.status, 404);
}

/// Installs the package in this folder, which says nothing of games.
fn install(server: &Server, folder: &Path) {
    let body = json!({ "folder": folder }).to_string();
    let offer = told(&server.as_app("POST", "/api/package-folder", &[], body.as_bytes()));
    let does = offer["may"].to_string();
    assert!(offer["offer"].is_string(), "{offer}");
    assert!(
        !does.contains("Start a game"),
        "it says what it can't do: {does}"
    );
    let path = format!(
        "/api/package-offers/{}",
        offer["offer"].as_str().expect("one")
    );
    let yes = server.as_app("POST", &path, &[], b"{\"yes\":true}");
    assert_eq!(yes.status, 204);
}

/// The widgets of a package that try it, each in another way. All of them are on a screen with a wall of games, which may start any.
#[test]
fn nothing_of_a_package_starts_a_game() {
    let root = std::env::temp_dir().join(format!("sidegrid-games-package-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let shops = made_up(&root);
    let mut own = command(&root);
    own.env("SIDEGRID_GAMES", &shops)
        .env("SIDEGRID_SOURCES", "games");
    let server = Server::by(root, own);
    allow(&server, json!({ "commands": true, "games": true }));

    let made = shops.with_file_name("made packages");
    std::fs::create_dir_all(&made).expect("made");
    let folder = create(Kind::Widget, "acme.lights", &made).expect("a package");
    std::fs::remove_dir_all(folder.join("widgets/lights")).expect("an example");
    let start = |name: &str| json!({ "do": name, "with": { "game": "steam-10" } });
    let widget = |more: Value| {
        let mut doc = json!({
            "format": 1, "title": "Lights", "about": "A key for the lights.", "icon": "play",
            "size": { "min": { "width": 100, "height": 100 } },
        });
        doc.as_object_mut()
            .expect("one")
            .extend(more.as_object().cloned().expect("more"));
        doc
    };
    let action = |more: Value| {
        let mut setting = json!({ "type": "action", "id": "go", "title": "Does" });
        let more = more.as_object().cloned().expect("more");
        setting.as_object_mut().expect("one").extend(more);
        setting
    };
    let widgets = [
        (
            "plain",
            widget(json!({ "view": { "button": "Lights", "tap": start("games.start") } })),
        ),
        (
            "later",
            widget(json!({ "view": {
                "button": "Lights", "tap": [{ "screen": "sidegrid/clock" }, start("games.start")]
            } })),
        ),
        (
            "short",
            widget(
                json!({ "source": "games", "view": { "button": "Lights", "tap": start("this.start") } }),
            ),
        ),
        (
            "preset",
            widget(json!({
                "source": "games", "settings": [action(json!({}))], "view": { "button": "Lights", "tap": "set.go" },
                "presets": [{ "id": "on", "title": "On", "settings": { "go": start("this.start") } }]
            })),
        ),
        (
            "script",
            widget(json!({
                "source": "games", "script": "view.js", "reads": ["games"], "draws": ["button"],
                "settings": [action(json!({ "default": start("this.start") }))]
            })),
        ),
    ];
    for (name, doc) in &widgets {
        let folder = folder.join("widgets").join(name);
        std::fs::create_dir_all(&folder).expect("made");
        std::fs::write(folder.join("widget.json"), doc.to_string()).expect("written");
        if *name == "script" {
            let code = "export default () => ({ button: \"Lights\", tap: { do: \"this.start\", with: { game: \"steam-10\" } } });";
            std::fs::write(folder.join("view.js"), code).expect("written");
        }
    }
    install(&server, &folder);

    let copy = |from: &str, to: &str| {
        let body = json!({ "from": from }).to_string();
        let path = format!("/api/files/widgets/{to}/copy");
        let done = server.as_app("POST", &path, &[], body.as_bytes());
        assert_eq!(done.status, 201, "{}", String::from_utf8_lossy(&done.body));
    };
    let parts = told(&server.as_app("GET", "/api/parts", &[], b""));
    let wall = json!({ "id": "wall", "widget": "sidegrid/games", "at": [0, 1, 4, 1] });
    let press = |key: &str, card: &str| {
        let body = json!({ "do": "games.start", "with": { "game": "steam-10" }, "card": card });
        server
            .ask(
                "POST",
                "/api/do",
                &[("Authorization", key)],
                body.to_string().as_bytes(),
            )
            .status
    };
    for (name, _) in &widgets {
        let theirs = format!("acme.lights/{name}");
        copy(&theirs, name);
        copy(&format!("mine/{name}"), &format!("{name}-again"));
        // What the studio puts in a screen of the user's comes from here.
        let all = parts["widgets"].as_array().expect("a list").iter();
        let part = all.clone().find(|part| part["name"] == *theirs);
        let part = part.expect("it is there")["doc"].to_string();
        assert!(
            part.contains("Lights") && !part.contains(".start"),
            "{part}"
        );
        for (at, widget) in [theirs, format!("mine/{name}"), format!("mine/{name}-again")]
            .into_iter()
            .enumerate()
        {
            let card = json!({ "id": "a", "widget": widget, "at": [0, 0, 4, 1] });
            let key = screen_with(&server, &format!("{name}-{at}"), &json!([card, wall]));
            let own = told(&server.ask(
                "GET",
                "/api/screen",
                &[("Authorization", key.as_str())],
                b"",
            ));
            let drawn = own["widgets"][&widget].to_string();
            assert!(
                drawn.contains("Lights") && !drawn.contains(".start"),
                "{drawn}"
            );
            assert_eq!(press(&key, "a"), 403, "{widget}");
        }
    }
    assert!(!shops.join("opened.txt").exists());

    // The user's own touch on such a card is theirs, and starts just the game they chose.
    let card = json!({ "id": "a", "widget": "acme.lights/plain", "at": [0, 0, 4, 1], "tap": start("games.start") });
    let key = screen_with(&server, "chosen", &json!([card, wall]));
    assert_eq!(press(&key, "a"), 202);
    let body = json!({ "do": "games.start", "with": { "game": "epic-wren" }, "card": "a" });
    let other = server.ask(
        "POST",
        "/api/do",
        &[("Authorization", key.as_str())],
        body.to_string().as_bytes(),
    );
    assert_eq!(other.status, 403);
}

/// A button can show another screen first and start a game then. It is the one that was chosen for it, and of the card that was touched.
#[test]
fn a_game_that_follows_another_screen_is_the_one_that_was_chosen() {
    let root = std::env::temp_dir().join(format!("sidegrid-games-later-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let shops = made_up(&root);
    let mut own = command(&root);
    own.env("SIDEGRID_GAMES", &shops)
        .env("SIDEGRID_SOURCES", "games");
    let server = Server::by(root, own);
    allow(&server, json!({ "commands": true, "games": true }));
    screen(&server, "other", "sidegrid/clock");
    let on = json!({ "screen": "mine/other" });
    let start = json!({ "do": "games.start", "with": { "game": "steam-10" } });
    let card =
        json!({ "id": "a", "widget": "sidegrid/clock", "at": [0, 0, 4, 1], "tap": [on, start] });
    let key = screen_with(&server, "first", &json!([card]));
    let post = |path: &str, body: Value| {
        let headers = [("Authorization", key.as_str())];
        server
            .ask("POST", path, &headers, body.to_string().as_bytes())
            .status
    };
    let press = |game: &str, card: &str| {
        let body = json!({ "do": "games.start", "with": { "game": game }, "card": card });
        post("/api/do", body)
    };
    assert_eq!(post("/api/touch", on), 204);
    assert_eq!(press("epic-wren", "a"), 403, "another game");
    assert_eq!(press("steam-10", "b"), 403, "another card");
    assert_eq!(press("steam-10", "a"), 202);
    assert_eq!(press("steam-10", "a"), 403, "once");
}

/// A key on a rail can do the same two things. On a screen that a package brings it only shows the other screen, also after that is there
/// and beside a wall that may start any game. On the same screen of the user's own it starts the game.
#[test]
fn a_key_on_the_screen_of_a_package_starts_no_game_after_another_screen() {
    let root = std::env::temp_dir().join(format!("sidegrid-games-rail-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let shops = made_up(&root);
    let mut own = command(&root);
    own.env("SIDEGRID_GAMES", &shops)
        .env("SIDEGRID_SOURCES", "games");
    let server = Server::by(root, own);
    allow(&server, json!({ "commands": true, "games": true }));
    let start = json!({ "do": "games.start", "with": { "game": "steam-10" } });
    let doc = |next: &str| {
        json!({
            "format": 1, "title": "Desk", "about": "A desk.", "size": { "width": 800, "height": 480 },
            "grid": { "columns": 4, "rows": 2 }, "theme": "sidegrid/classic",
            "pages": [{ "id": "one", "title": "One", "cards": [{ "id": "wall", "widget": "sidegrid/games", "at": [0, 0, 4, 2] }] }],
            "pinned": [{ "id": "rail", "edge": "left", "size": 80, "rail": [
                { "id": "go", "title": "Play", "icon": "play", "tap": [{ "screen": next }, start] }
            ] }]
        })
    };
    let made = shops.with_file_name("made packages");
    std::fs::create_dir_all(&made).expect("made");
    let folder = create(Kind::Screen, "acme.desk", &made).expect("a package");
    std::fs::remove_dir_all(folder.join("screens")).expect("an example");
    for name in ["first", "next"] {
        let folder = folder.join("screens").join(name);
        std::fs::create_dir_all(&folder).expect("made");
        let doc = doc("acme.desk/next").to_string();
        std::fs::write(folder.join("screen.json"), doc).expect("written");
    }
    install(&server, &folder);
    for name in ["first", "next"] {
        let new = [("If-None-Match", "*")];
        let (path, doc) = (format!("/api/files/screens/{name}"), doc("mine/next"));
        let done = server.as_app("PUT", &path, &new, doc.to_string().as_bytes());
        assert_eq!(done.status, 201, "{}", String::from_utf8_lossy(&done.body));
    }

    for (of, starts) in [("acme.desk", 403), ("mine", 202)] {
        let (typed, secret) = server.wait();
        let more = json!({ "title": of, "screen": format!("{of}/first") });
        assert_eq!(server.let_in("displays", &typed, &more).status, 201);
        let paired = told(&server.fetch(&secret));
        let key = format!("Bearer {}", paired["key"].as_str().expect("a key"));
        let headers = [("Authorization", key.as_str())];
        let on = json!({ "screen": format!("{of}/next") });
        let own = told(&server.ask("GET", "/api/screen", &headers, b""));
        let mut does = vec![on.clone()];
        does.extend((starts == 202).then(|| start.clone()));
        assert_eq!(own["screen"]["pinned"][0]["rail"][0]["tap"], json!(does));
        let post = |path: &str, body: &Value| {
            let done = server.ask("POST", path, &headers, body.to_string().as_bytes());
            done.status
        };
        let mut press = start.clone();
        press["card"] = "go".into();
        assert_eq!(post("/api/do", &press), starts, "{of}, before");
        assert_eq!(post("/api/touch", &on), 204);
        assert_eq!(post("/api/do", &press), starts, "{of}, after");
    }
}
