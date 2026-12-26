//! A game from a display: only one that is on this PC, by what its shop wrote down here, and only once the user has allowed games. All
//! shops here are made up, and what opens their addresses is the small program of these tests.
mod support;

use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use serde_json::{Value, json};
use sidegrid_formats::{Helper, Kind, Setup, create, packed};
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
    let doc = json!({
        "format": 1, "title": name, "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic",
        "pages": [{ "id": "one", "title": "One", "cards": [{ "id": "a", "widget": widget, "at": [0, 0, 4, 2] }] }]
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
    let press =
        |key: &str, id: &str| send(key, json!({ "do": "games.start", "with": { "game": id } }));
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
    let more = json!({ "do": "games.start", "with": { "game": "steam-10", "address": "x" } });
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

    // A button of a package brings no game along, and neither does the copy of it.
    let made = shops.with_file_name("made packages");
    std::fs::create_dir_all(&made).expect("made");
    let folder = create(Kind::Widget, "acme.lights", &made).expect("a package");
    let file = folder.join("widgets/lights/widget.json");
    let widget = json!({
        "format": 1, "title": "Lights", "about": "A key for the lights.", "icon": "play", "size": { "min": { "width": 100, "height": 100 } },
        "view": { "button": "Lights", "tap": { "do": "games.start", "with": { "game": "steam-10" } } }
    });
    std::fs::write(&file, widget.to_string()).expect("written");
    let setup = Setup::new(Helper::new("", "", [""; 0])).answers(false);
    let bytes = packed(&folder, &setup).expect("packed");
    let offer = told(&server.as_app("POST", "/api/packages", &[], &bytes));
    let offer = offer["offer"].as_str().expect("an offer").to_string();
    let yes = server.as_app(
        "POST",
        &format!("/api/package-offers/{offer}"),
        &[],
        b"{\"yes\":true}",
    );
    assert_eq!(yes.status, 204);
    let copy = json!({ "from": "acme.lights/lights" }).to_string();
    let copy = server.as_app(
        "POST",
        "/api/files/widgets/lights/copy",
        &[],
        copy.as_bytes(),
    );
    assert_eq!(copy.status, 201, "{}", String::from_utf8_lossy(&copy.body));
    for (name, widget) in [("theirs", "acme.lights/lights"), ("copied", "mine/lights")] {
        let key = screen(&server, name, widget);
        let own = told(&server.ask(
            "GET",
            "/api/screen",
            &[("Authorization", key.as_str())],
            b"",
        ));
        let drawn = own["widgets"][widget].to_string();
        assert!(
            drawn.contains("Lights") && !drawn.contains("games.start"),
            "{drawn}"
        );
        assert_eq!(press(&key, "steam-10"), (403, "not-on-it".into()));
    }

    // A cover comes in the size it is drawn in, and only to a screen with games on it. They are read while somebody listens.
    let headers = [("Authorization", wall.as_str())];
    let mut page = Page::with(&server, &wall, "names=games");
    page.until("Harbour Lights").expect("the games");
    let cover = until("the games are read", || {
        let now = told(&server.ask("GET", "/api/values/now?names=games", &headers, b""));
        let mut rows = now["set"]["games"].as_array()?.iter();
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
