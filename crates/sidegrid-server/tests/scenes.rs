//! Scenes: all steps of one are done by the server, in their order, and each is held to what it is held to without a scene.
use crate::support;

use serde_json::{Value, json};
use std::time::{Duration, Instant};
use support::{PATIENCE, Page, Server, code, told};

fn put(server: &Server, path: &str, doc: &Value) {
    let read = server.as_app("GET", path, &[], b"");
    let version = read.header("etag").map(str::to_string);
    let from = match (&version, read.status) {
        (Some(version), 200) => ("If-Match", version.as_str()),
        _ => ("If-None-Match", "*"),
    };
    let done = server.as_app("PUT", path, &[from], doc.to_string().as_bytes());
    assert!(done.status < 300, "{}", String::from_utf8_lossy(&done.body));
}

/// A screen with a key for each of these, and a card with all of them.
fn screen(title: &str, scenes: &[&str]) -> Value {
    let key = |(at, id): (usize, &&str)| {
        json!({
            "id": format!("k{at}"), "widget": "sidegrid/value", "at": [at, 0, 1, 1], "settings": { "value": "clock.day" },
            "tap": { "do": "scenes.run", "with": { "scene": id } }
        })
    };
    let cards: Vec<Value> = scenes.iter().enumerate().map(key).collect();
    json!({
        "format": 1, "title": title, "size": { "width": 800, "height": 480 }, "grid": { "columns": 8, "rows": 2 },
        "theme": "sidegrid/classic",
        "pages": [{ "id": "one", "title": "One", "cards": cards }, { "id": "two", "title": "Two", "cards": [] }]
    })
}

/// A display that shows `mine/desk`: what it says who it is with.
fn paired(server: &Server, title: &str) -> String {
    let (typed, secret) = server.wait();
    let more = json!({ "title": title, "screen": "mine/desk" });
    assert_eq!(server.let_in("displays", &typed, &more).status, 201);
    let paired = told(&server.fetch(&secret));
    format!("Bearer {}", paired["key"].as_str().expect("a key"))
}

/// What a display is answered on a command.
fn desk(server: &Server) -> impl Fn(&Value) -> (u16, String) + '_ {
    presses(server, paired(server, "Desk"))
}

fn presses(server: &Server, key: String) -> impl Fn(&Value) -> (u16, String) + '_ {
    move |body| {
        let headers = [("Authorization", key.as_str())];
        let done = server.ask("POST", "/api/do", &headers, body.to_string().as_bytes());
        let why = if done.status < 400 {
            String::new()
        } else {
            code(&done)
        };
        (done.status, why)
    }
}

/// How each scene stands: its state and what is said of it.
fn stands(server: &Server, id: &str) -> (String, String) {
    let now = told(&server.as_app("GET", "/api/values/now?names=scenes.list", &[], b""));
    let rows = now["set"]["scenes.list"].as_array().expect("a list");
    let own = rows.iter().find(|row| row["id"] == id).expect("the scene");
    let text = |key: &str| own[key].as_str().unwrap_or_default().to_string();
    (text("state"), text("text"))
}

fn shown(server: &Server) -> (Value, Value) {
    let all = told(&server.as_app("GET", "/api/displays", &[], b""));
    let own = &all["displays"][0];
    (own["screen"].clone(), own["page"].clone())
}

fn run(scene: &str) -> Value {
    json!({ "do": "scenes.run", "with": { "scene": scene } })
}

/// As the page sends it, with the card of it.
fn from(card: usize, scene: &str) -> Value {
    let mut sent = run(scene);
    sent["card"] = format!("k{card}").into();
    sent
}

#[test]
fn a_scene_does_its_steps_in_order_and_stops_or_goes_on_where_one_fails() {
    let server = Server::start("scenes");
    // One that isn't on the list of programs, so it fails.
    let fails = json!({ "do": "programs.start", "with": { "program": "stranger" } });
    let scenes = json!({ "format": 1, "scenes": [
        // The page is one of the other screen, and the command comes after it.
        { "id": "evening", "title": "Evening", "steps": [
            { "do": { "screen": "mine/other" } }, { "do": { "page": "two" }, "wait": 0.1 },
            { "do": { "do": "screen.brightness", "with": { "value": 40 } } }
        ] },
        { "id": "stops", "title": "Stops", "steps": [{ "do": fails }, { "do": { "page": "two" } }] },
        { "id": "goes-on", "title": "Goes on", "steps": [{ "do": fails, "else": "go-on" }, { "do": { "page": "two" } }] },
        { "id": "live", "title": "Live", "steps": [{ "do": { "page": "two" } }, { "do": { "do": "obs.stream", "with": { "on": true } } }] },
        { "id": "hidden", "title": "On no screen", "steps": [{ "do": { "page": "two" } }] }
    ] });
    put(&server, "/api/files/scenes", &scenes);
    let on_it = ["evening", "stops", "goes-on", "live", "gone"];
    put(&server, "/api/files/screens/other", &screen("Other", &[]));
    let mut own = screen("Desk", &on_it);
    let dim = json!({ "do": "screen.brightness", "with": { "value": 41 } });
    own["pages"][0]["cards"][0]["tap"] = json!([run("evening"), dim]);
    put(&server, "/api/files/screens/desk", &own);
    let mut third = screen("Third", &[]);
    let three = json!({ "id": "three", "title": "Three", "cards": [] });
    third["pages"].as_array_mut().expect("pages").push(three);
    put(&server, "/api/files/screens/third", &third);
    let press = desk(&server);

    let failed = (502, "failed".to_string());
    let not_on_it = (403, "not-on-it".to_string());
    assert_eq!(
        press(&from(0, "hidden")),
        not_on_it,
        "its screen doesn't name it"
    );
    assert_eq!(press(&from(1, "evening")), not_on_it, "of another card");
    assert_eq!(press(&from(4, "gone")), (404, "missing".into()));
    assert_eq!(
        press(&fails),
        not_on_it,
        "a scene is no way to what is in it"
    );
    let live = (428, "hold".to_string());
    assert_eq!(
        press(&from(3, "live")),
        live,
        "all of it, before the first step"
    );
    assert_eq!(shown(&server).1, "one");

    assert_eq!(press(&from(1, "stops")), failed);
    assert_eq!(
        shown(&server).1,
        "one",
        "nothing after the step that failed"
    );
    let (state, text) = stands(&server, "stops");
    assert_eq!(state, "failed");
    assert!(text.starts_with("Step 1 of 2: "), "{text}");

    assert_eq!(press(&from(2, "goes-on")).0, 202);
    assert_eq!(shown(&server).1, "two");
    let (state, text) = stands(&server, "goes-on");
    assert_eq!(state, "partly");
    assert!(
        text.starts_with("Done, but 1 of 2 failed. Step 1 of 2: "),
        "{text}"
    );

    assert_eq!(press(&from(0, "evening")).0, 202);
    assert_eq!(shown(&server), ("mine/other".into(), "two".into()));
    // What follows the scene on that key, though another screen is there.
    assert_eq!(press(&dim).0, 202);
    assert_eq!(press(&dim), not_on_it);
}

#[test]
fn a_scene_goes_back_to_the_page_and_the_screen_there_were_unless_somebody_went_on() {
    let server = Server::start("scenes-back");
    let fails = json!({ "do": "programs.start", "with": { "program": "stranger" } });
    let scenes = json!({ "format": 1, "scenes": [
        { "id": "film", "title": "Film", "steps": [
            { "do": { "page": "two" } }, { "do": { "screen": "mine/other" } }, { "do": { "page": "two" } }, { "do": fails }
        ] },
        { "id": "hidden", "title": "On no screen", "steps": [{ "do": { "page": "two" } }] }
    ] });
    put(&server, "/api/files/scenes", &scenes);
    let mut own = screen("Desk", &["film"]);
    let back = |scene: &str| json!({ "do": "scenes.back", "with": { "scene": scene } });
    let dim = json!({ "do": "screen.brightness", "with": { "value": 41 } });
    own["pages"][0]["cards"][0]["hold"] = json!([back("film"), dim]);
    put(&server, "/api/files/screens/other", &own);
    own["pages"][0]["cards"][0]["hold"] = back("film");
    put(&server, "/api/files/screens/desk", &own);
    let mut third = screen("Third", &[]);
    let three = json!({ "id": "three", "title": "Three", "cards": [] });
    third["pages"].as_array_mut().expect("pages").push(three);
    put(&server, "/api/files/screens/third", &third);
    let press = desk(&server);
    let from = |scene: &str| {
        let mut sent = back(scene);
        sent["card"] = "k0".into();
        sent
    };
    let can = || {
        let now = told(&server.as_app("GET", "/api/values/now?names=scenes.list", &[], b""));
        now["set"]["scenes.list"][0]["back"].clone()
    };

    assert_eq!(
        press(&from("film")),
        (409, "nothing".into()),
        "it never ran"
    );
    assert_eq!(press(&from("hidden")), (403, "not-on-it".into()));
    assert_eq!(can(), false);
    let run = json!({ "do": "scenes.run", "with": { "scene": "film" }, "card": "k0" });
    assert_eq!(press(&run).0, 502, "its last step fails");
    assert_eq!(shown(&server), ("mine/other".into(), "two".into()));
    assert_eq!(
        can(),
        true,
        "what it did before that goes back all the same"
    );
    assert_eq!(press(&from("film")).0, 202);
    assert_eq!(shown(&server), ("mine/desk".into(), "one".into()));
    assert_eq!(stands(&server, "film").1, "Back.");
    // What follows it on that key, though another screen is there.
    assert_eq!(press(&dim).0, 202);
    assert_eq!(press(&dim), (403, "not-on-it".into()));
    assert_eq!(can(), false);

    assert_eq!(press(&run).0, 502);
    let studio = |action: Value| {
        let body = action.to_string();
        let done = server.as_app("POST", "/api/do?display=desk", &[], body.as_bytes());
        done.status
    };
    assert_eq!(studio(json!({ "do": "screen.next" })), 202);
    // A swipe on the scene's screen doesn't leave it.
    assert_eq!(press(&from("film")).0, 202);
    assert_eq!(shown(&server), ("mine/desk".into(), "one".into()));

    assert_eq!(press(&run).0, 502);
    for screen in ["mine/desk", "mine/third"] {
        let body = json!({ "screen": screen }).to_string();
        let turned = server.as_app("POST", "/api/touch?display=desk", &[], body.as_bytes());
        assert_eq!(turned.status, 204);
    }
    let before = shown(&server);
    assert_eq!(studio(back("film")), 502);
    assert_eq!(shown(&server), before, "somebody chose that screen");
    let (_, text) = stands(&server, "film");
    assert_eq!(text, "Not put back: Screen (changed since).");

    let page = json!({ "do": "scenes.run", "with": { "scene": "hidden" } });
    assert_eq!(studio(page.clone()), 202);
    assert_eq!(studio(json!({ "do": "screen.next" })), 202);
    assert_eq!(studio(back("hidden")), 502);
    let (_, text) = stands(&server, "hidden");
    assert_eq!(text, "Not put back: Page (changed since).");
}

#[test]
fn a_display_puts_back_its_own_page_and_studio_that_of_all() {
    let server = Server::start("scenes-back-two");
    let scenes = json!({ "format": 1, "scenes": [
        { "id": "film", "title": "Film", "steps": [{ "do": { "page": "two" } }] }
    ] });
    put(&server, "/api/files/scenes", &scenes);
    let mut own = screen("Desk", &["film"]);
    let back = json!({ "do": "scenes.back", "with": { "scene": "film" } });
    own["pages"][0]["cards"][0]["hold"] = back.clone();
    put(&server, "/api/files/screens/desk", &own);
    let first = desk(&server);
    let second = presses(&server, paired(&server, "Shelf"));
    let run = json!({ "do": "scenes.run", "with": { "scene": "film" }, "card": "k0" });
    let mut pressed = back.clone();
    pressed["card"] = "k0".into();

    assert_eq!(first(&run).0, 202);
    assert_eq!(shown(&server).1, "two");
    assert_eq!(second(&pressed), (409, "nothing".into()));
    assert_eq!(shown(&server).1, "two", "it is the other one's page");
    let studio = server.as_app("POST", "/api/do", &[], back.to_string().as_bytes());
    assert_eq!(studio.status, 202);
    assert_eq!(shown(&server).1, "one");
}

#[test]
fn a_scene_that_runs_is_not_run_twice_at_once() {
    let server = Server::start("scenes-twice");
    let turn = json!({ "do": { "do": "screen.next" }, "wait": 1 });
    let scenes =
        json!({ "format": 1, "scenes": [{ "id": "slow", "title": "Slow", "steps": [turn] }] });
    put(&server, "/api/files/scenes", &scenes);
    put(
        &server,
        "/api/files/screens/desk",
        &screen("Desk", &["slow"]),
    );
    let press = desk(&server);
    let began = Instant::now();
    std::thread::scope(|scope| {
        let first = scope.spawn(|| server_press(&server));
        while stands(&server, "slow").0 != "running" {
            assert!(began.elapsed() < PATIENCE, "it runs");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(press(&from(0, "slow")).0, 202, "the same press");
        assert_eq!(first.join().expect("pressed"), 202);
    });
    // Twice would be the first page again.
    assert_eq!(shown(&server).1, "two");
}

/// The studio tries it on the display.
fn server_press(server: &Server) -> u16 {
    let body = run("slow").to_string();
    server
        .as_app("POST", "/api/do?display=desk", &[], body.as_bytes())
        .status
}

/// Waits until a scene stands like this.
fn until(server: &Server, id: &str, wanted: &str) {
    let began = Instant::now();
    while stands(server, id).0 != wanted {
        assert!(began.elapsed() < PATIENCE, "{id} is never {wanted}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Goes to the second page, and much later to the first.
fn slow() -> Value {
    json!({ "id": "slow", "title": "Slow", "steps": [{ "do": { "page": "two" } }, { "do": { "page": "one" }, "wait": 5 }] })
}

#[test]
fn a_scene_that_runs_ends_when_it_is_deleted_or_stopped() {
    let server = Server::start("scenes-ends");
    let scenes = json!({ "format": 1, "scenes": [slow()] });
    put(&server, "/api/files/scenes", &scenes);
    let mut own = screen("Desk", &["slow"]);
    own["pages"][0]["cards"].as_array_mut().expect("cards").push(json!({
        "id": "all", "widget": "sidegrid/scenes", "at": [0, 1, 4, 1], "settings": { "scenes": ["slow"] }
    }));
    put(&server, "/api/files/screens/desk", &own);
    let mut third = screen("Third", &[]);
    let three = json!({ "id": "three", "title": "Three", "cards": [] });
    third["pages"].as_array_mut().expect("pages").push(three);
    put(&server, "/api/files/screens/third", &third);
    let press = desk(&server);
    let ended = (502, "failed".to_string());
    std::thread::scope(|scope| {
        let first = scope.spawn(|| press(&from(0, "slow")));
        until(&server, "slow", "running");
        put(
            &server,
            "/api/files/scenes",
            &json!({ "format": 1, "scenes": [] }),
        );
        // Undone and pressed at once: the first can still be ending, and then this isn't begun beside it.
        put(&server, "/api/files/scenes", &scenes);
        let again = scope.spawn(|| press(&from(0, "slow")));
        assert_eq!(first.join().expect("pressed"), ended, "the deleted one");
        let stop = json!({ "do": "scenes.stop", "with": { "scene": "slow" }, "card": "all" });
        let began = Instant::now();
        while !again.is_finished() {
            assert!(began.elapsed() < PATIENCE, "it ends");
            press(&stop);
            std::thread::sleep(Duration::from_millis(20));
        }
        let again = again.join().expect("pressed");
        assert!(
            [ended.clone(), (409, "running".into())].contains(&again),
            "{again:?}"
        );
    });
    assert_eq!(shown(&server).1, "two");

    let of_all =
        |command: &str| json!({ "do": command, "with": { "scene": "slow" }, "card": "all" });
    std::thread::scope(|scope| {
        let first = scope.spawn(|| press(&of_all("scenes.run")));
        until(&server, "slow", "running");
        let mut other = of_all("scenes.stop");
        other["with"]["scene"] = "other".into();
        assert_eq!(press(&other), (403, "not-on-it".into()));
        assert_eq!(press(&of_all("scenes.stop")).0, 202);
        assert_eq!(first.join().expect("pressed"), ended, "the stopped one");
    });
    let (state, text) = stands(&server, "slow");
    assert_eq!(state, "ready");
    assert_eq!(text, "Stopped. Step 2 of 2 wasn't done.");
}

#[test]
fn a_scene_ends_when_the_display_that_ran_it_is_sent_away() {
    let server = Server::start("scenes-away");
    let scenes = json!({ "format": 1, "scenes": [slow()] });
    put(&server, "/api/files/scenes", &scenes);
    put(
        &server,
        "/api/files/screens/desk",
        &screen("Desk", &["slow"]),
    );
    let press = desk(&server);
    std::thread::scope(|scope| {
        scope.spawn(|| press(&from(0, "slow")));
        until(&server, "slow", "running");
        let away = server.as_app("DELETE", "/api/displays/desk/key", &[], b"");
        assert_eq!(away.status, 204);
        until(&server, "slow", "failed");
    });
    let (_, text) = stands(&server, "slow");
    assert_eq!(
        text,
        "Step 2 of 2: The display that ran it is no longer paired."
    );
}

#[test]
fn a_display_is_told_of_its_own_scenes_and_another_one_does_not_join_in() {
    let server = Server::start("scenes-rows");
    let secret = json!({ "id": "backstage", "title": "On no screen", "steps": [{ "do": { "page": "two" } }] });
    let scenes = json!({ "format": 1, "scenes": [secret, slow()] });
    put(&server, "/api/files/scenes", &scenes);
    let mut own = screen("Desk", &["slow"]);
    own["pages"][0]["cards"][0]["widget"] = "sidegrid/scenes".into();
    own["pages"][0]["cards"][0]["settings"] = json!({ "scenes": ["slow"] });
    put(&server, "/api/files/screens/desk", &own);
    let key = paired(&server, "Desk");
    let mut page = Page::with(&server, &key, "names=scenes.list");
    let first = page.heard("scenes.list").expect("the list");
    assert!(
        first.contains("slow") && !first.contains("backstage"),
        "{first}"
    );
    let hidden = run("backstage").to_string();
    let done = server.as_app("POST", "/api/do?display=desk", &[], hidden.as_bytes());
    assert_eq!(done.status, 202);

    let other = presses(&server, paired(&server, "Other"));
    let press = presses(&server, key);
    std::thread::scope(|scope| {
        let first = scope.spawn(|| press(&from(0, "slow")));
        let more = page.heard("running").expect("how it goes");
        assert!(
            more.contains("slow") && !more.contains("backstage"),
            "{more}"
        );
        let sent = from(0, "slow");
        assert_eq!(
            other(&sent),
            (409, "running".into()),
            "it isn't for that one"
        );
        let mut stop = sent.clone();
        stop["do"] = "scenes.stop".into();
        assert_eq!(other(&stop).0, 202);
        assert_eq!(first.join().expect("pressed").0, 502);
    });
}

#[test]
fn a_file_that_was_changed_by_hand_runs_nothing_it_may_not() {
    let server = Server::start("scenes-by-hand");
    let start = json!({ "do": "programs.start", "with": { "program": "{clock.day}" } });
    let scenes = json!({ "format": 1, "scenes": [{ "id": "own", "title": "Own", "steps": [{ "do": start }] }] });
    let by_app = server.as_app(
        "PUT",
        "/api/files/scenes",
        &[("If-None-Match", "*")],
        scenes.to_string().as_bytes(),
    );
    assert_eq!(by_app.status, 422, "a value names no program");
    let file = server.root.join("state/scenes.json");
    let press = || {
        let mut body = run("own");
        body["confirmed"] = true.into();
        let done = server.as_app("POST", "/api/do", &[], body.to_string().as_bytes());
        (
            done.status,
            told(&done)["error"]["say"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
        )
    };
    std::fs::write(&file, scenes.to_string()).expect("written");
    let (_, say) = press();
    assert!(
        say.contains("A value can't choose what is started"),
        "{say}"
    );
    let title = json!({ "do": "twitch.info", "with": { "title": "{media.title}" } });
    let scenes = json!({ "format": 1, "scenes": [{ "id": "own", "title": "Own", "steps": [{ "do": title }] }] });
    std::fs::write(&file, scenes.to_string()).expect("written");
    let (_, say) = press();
    assert!(say.contains("what your viewers get"), "{say}");
    // Before the second tap it says all that goes out.
    let shout = json!({ "do": "twitch.shoutout", "with": { "channel": "friend" } });
    let ad = json!({ "do": "twitch.ad", "with": { "seconds": 180 } });
    let title = json!({ "do": "twitch.info", "with": { "title": "Boats {category}" } });
    let steps = json!([{ "do": shout }, { "do": ad }, { "do": title }]);
    let scenes =
        json!({ "format": 1, "scenes": [{ "id": "own", "title": "Own", "steps": steps }] });
    std::fs::write(&file, scenes.to_string()).expect("written");
    let asked = server.as_app("POST", "/api/do", &[], run("own").to_string().as_bytes());
    let all = "Shout out friend?\nRun a 180 s ad?\nSet on Twitch? · Boats {category}";
    assert_eq!(
        (asked.status, told(&asked)["error"]["say"].as_str()),
        (428, Some(all))
    );
    std::fs::write(&file, "{ \"format\": 1, \"scen").expect("written");
    assert_eq!(
        press(),
        (409, "Can't read the scenes. Open Rules in Studio.".into())
    );
    std::fs::remove_file(&file).expect("gone");
    assert_eq!(press().0, 404);
}

#[test]
fn a_long_scene_that_fails_says_so_on_the_display() {
    let server = Server::start("scenes-late");
    let nowhere = json!({ "do": { "page": "nowhere" }, "wait": 9 });
    let on = json!({ "do": { "page": "nowhere" }, "wait": 9, "else": "go-on" });
    let scenes = json!({ "format": 1, "scenes": [{ "id": "slow", "title": "Slow", "steps": [nowhere] },
            { "id": "partly", "title": "Rest", "steps": [on, { "do": { "page": "two" } }] }] });
    put(&server, "/api/files/scenes", &scenes);
    put(
        &server,
        "/api/files/screens/desk",
        &screen("Desk", &["slow", "partly"]),
    );
    let key = paired(&server, "Desk");
    let mut page = Page::with(&server, &key, "names=clock.day");
    let press = presses(&server, key);
    std::thread::scope(|scope| {
        scope.spawn(|| assert_eq!(press(&from(0, "slow")).0, 202));
        scope.spawn(|| assert_eq!(press(&from(1, "partly")).0, 202));
    });
    let mut said = String::new();
    for text in ["Slow: Step 1 of 1", "Rest: Done, but 1 of 2 failed"] {
        if !said.contains(text) {
            said += &page.heard(text).expect("it is told");
        }
    }
    assert!(said.contains("event: failed"), "{said}");
}

/// Nothing of this PC is touched: the server has no source for lights. So the step fails, and that it was tried is what counts.
#[test]
fn a_scene_begins_by_itself_and_then_does_only_what_needs_nobody() {
    let server = Server::start("scenes-itself");
    let wait = json!({ "id": "long", "title": "Long", "steps": [{ "do": { "page": "two" }, "wait": 60 }] });
    let lights = json!({ "do": "openrgb.color", "with": { "color": "#ff0000" } });
    let runs = json!({ "value": "scenes.list.long.state", "is": "running" });
    let itself = json!({ "id": "itself", "title": "Itself", "when": runs, "for": 0, "steps": [{ "do": lights }] });
    let mut bad = itself.clone();
    bad["steps"][0]["do"] = json!({ "do": "programs.start", "with": { "program": "stranger" } });
    let file = |own: &Value| json!({ "format": 1, "scenes": [wait, own] });
    let refused = file(&bad).to_string();
    let to = [("If-None-Match", "*")];
    let refused = server.as_app("PUT", "/api/files/scenes", &to, refused.as_bytes());
    assert_eq!(refused.status, 422);
    put(&server, "/api/files/scenes", &file(&itself));
    assert_eq!(stands(&server, "itself").0, "ready");
    // One that is just saved doesn't begin before its condition was seen to be over, and nothing says when that was. One that was there at
    // the start begins in any case.
    let (root, saved) = (server.root.clone(), "state/scenes.json");
    let scenes = std::fs::read(root.join(saved)).expect("saved");
    drop(server);
    std::fs::create_dir_all(root.join("state")).expect("made");
    std::fs::write(root.join(saved), scenes).expect("written");
    let server = Server::on(root);

    let own = json!({ "do": "scenes.run", "with": { "scene": "long" }, "confirmed": true });
    let stop = json!({ "do": "scenes.stop", "with": { "scene": "long" } });
    let app = |body: &Value| server.as_app("POST", "/api/do", &[], body.to_string().as_bytes());
    let press = std::thread::scope(|all| {
        let press = all.spawn(|| app(&own).status);
        let until = Instant::now() + PATIENCE;
        while stands(&server, "itself").0 != "failed" {
            assert!(Instant::now() < until, "it never began");
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(app(&stop).status, 202);
        press.join().expect("an answer")
    });
    assert_eq!(press, 502, "it was stopped");
    let (_, text) = stands(&server, "itself");
    assert!(text.starts_with("Step 1 of 1: "), "{text}");
}

/// 2026.1230.3 had steps for the wallpaper and the monitors, and a switch for them. Neither an update nor an old backup says anything of it.
#[test]
fn steps_that_are_gone_are_left_out_at_an_update_a_restore_and_an_import() {
    let root = std::env::temp_dir().join(format!("sidegrid-scenes-gone-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("state")).expect("made");
    let paper = json!({ "do": { "do": "wallpaper.set", "with": { "picture": "mine/none.jpg" } } });
    let monitors = json!({ "do": { "do": "monitors.arrange", "with": { "arrangement": "m1" } }, "wait": 5, "else": "go-on" });
    let next = json!({ "do": { "do": "screen.next" }, "wait": 2 });
    let when = json!({ "value": "clock.day", "is": "never" });
    let scenes = |all: [Value; 2]| {
        let [first, second] = all;
        json!([{ "id": "film", "title": "Film", "steps": first },
            { "id": "work", "title": "Work", "when": when, "back": true, "steps": second }])
    };
    let old = scenes([json!([paper, next, monitors]), json!([monitors, paper])]);
    let now = scenes([json!([next]), json!([])]);
    let write = |name: &str, doc: Value| {
        std::fs::write(root.join("state").join(name), doc.to_string()).expect("written");
    };
    write(
        "scenes.json",
        json!({ "format": 1, "savedBy": "2026.1230.3", "scenes": old }),
    );
    write(
        "settings.json",
        json!({ "format": 1, "savedBy": "2026.1230.3", "safety": { "desktop": true, "stream": true } }),
    );
    write(
        "monitors.json",
        json!({ "format": 1, "kept": [{ "id": "m1", "title": "Desk", "monitors": [] }] }),
    );
    write("program.json", json!({ "version": "2026.1230.3" }));

    let server = Server::on(root);
    let read = |path: &str| told(&server.as_app("GET", path, &[], b""));
    let is_now = |when: &str| {
        assert_eq!(read("/api/files/scenes")["scenes"], now, "{when}");
        let safety = &read("/api/files/settings")["safety"];
        assert_eq!(*safety, json!({ "stream": true }), "{when}");
        assert_eq!(stands(&server, "work").0, "ready", "{when}");
    };
    is_now("after the update");
    // A page that still has it from before the update.
    put(
        &server,
        "/api/files/scenes",
        &json!({ "format": 1, "scenes": old }),
    );
    is_now("saved again");

    // The backup from before the update has them as they were.
    let backups = read("/api/backups");
    let name = backups["backups"][0]["name"]
        .as_str()
        .expect("one")
        .to_string();
    let empty = json!({ "format": 1, "scenes": [] });
    let restore = |name: &str| {
        put(&server, "/api/files/scenes", &empty);
        // Without `accept`, so anything it had to say would stop it.
        let done = server.as_app("POST", &format!("/api/backups/{name}/restore"), &[], b"");
        assert_eq!(done.status, 200, "{}", told(&done));
    };
    restore(&name);
    is_now("restored");
    let file = server
        .as_app("GET", &format!("/api/backups/{name}"), &[], b"")
        .body;
    let taken = server.as_app("POST", "/api/backup-file", &[], &file);
    assert_eq!(taken.status, 201, "{}", told(&taken));
    restore(told(&taken)["name"].as_str().expect("a name"));
    is_now("imported");
}
