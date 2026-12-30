//! A display from its code to being sent away, as it asks over the network, and what it is refused.
use crate::support;

use serde_json::{Value, json};
use sidegrid_formats::types;
use std::fs;
use std::io::Read;
use support::{Page, Server, code, told};

fn put(server: &Server, path: &str, doc: &Value) {
    let new = [("If-None-Match", "*")];
    let done = server.as_app("PUT", path, &new, doc.to_string().as_bytes());
    assert_eq!(done.status, 201, "{}", String::from_utf8_lossy(&done.body));
}

fn card(id: &str, at: i32, value: &str) -> Value {
    json!({ "id": id, "widget": "sidegrid/value", "at": [at, 0, 1, 1], "settings": { "value": value } })
}

/// A screen with two pages, a rule that is always so on the second page's page, and one value.
fn screen(value: &str) -> Value {
    json!({
        "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic", "background": { "picture": "{media.cover}" },
        "pages": [
            { "id": "one", "title": "One", "cards": [card("a", 0, value)] },
            { "id": "two", "title": "Two", "cards": [] }
        ],
        "rules": [{ "id": "always", "when": { "value": "clock.day", "above": -1 }, "page": "two", "for": 0 }]
    })
}

fn ask(server: &Server, key: &str, method: &str, path: &str, body: &Value) -> (u16, String) {
    let key = format!("Bearer {key}");
    let body = if body.is_null() {
        String::new()
    } else {
        body.to_string()
    };
    let done = server.ask(method, path, &[("Authorization", &key)], body.as_bytes());
    let why = if done.status < 400 {
        String::new()
    } else {
        code(&done)
    };
    (done.status, why)
}

#[test]
fn a_code_lets_in_once_and_a_display_that_is_sent_away_is_gone_at_once() {
    let server = Server::start("pairing");
    let (typed, secret) = server.wait();
    assert_eq!(server.fetch(&secret).status, 202);
    let wrong = server.let_in("displays", "BBBBBB", &json!({}));
    assert_eq!((wrong.status, code(&wrong).as_str()), (404, "code"));
    let missing = server.let_in("displays", &typed, &json!({ "display": "none" }));
    assert_eq!(missing.status, 404, "and the code is still good");
    assert_eq!(
        server
            .let_in("displays", &typed, &json!({ "title": "Tab let" }))
            .status,
        201
    );
    assert_eq!(server.let_in("displays", &typed, &json!({})).status, 404);
    let paired = told(&server.fetch(&secret));
    let _: types::WirePaired =
        serde_json::from_value(paired.clone()).expect("as the schema has it");
    assert_eq!(
        (&paired["as"], &paired["id"]),
        (&json!("display"), &json!("tab-let"))
    );
    assert_eq!(server.fetch(&secret).status, 404, "the key is given once");
    let key = paired["key"].as_str().expect("a key");

    // Only what is worked out from it is kept.
    let file = fs::read_to_string(server.root.join("state/displays.json")).expect("the file");
    assert!(file.contains("sha256:") && !file.contains(key));
    let settings: Value = serde_json::from_str(&file).expect("JSON");
    let dots = &settings["displays"][0]["dots"];
    assert_eq!(dots, true, "a new one has a way to a second page");

    let token = format!("Bearer {key}");
    let mut pages: Vec<_> = (0..4)
        .map(|_| {
            let mut page = Page::with(&server, &token, "names=");
            assert!(page.until("event: page").is_some());
            page
        })
        .collect();
    let mut first = pages.remove(0);
    assert!(
        first.until("nothing says this").is_none(),
        "only three stay"
    );

    // A name alone is nobody.
    let nobody = server.ask("GET", "/api/screen?display=tab-let", &[], b"");
    assert_eq!((nobody.status, code(&nobody).as_str()), (401, "paired"));
    let away = server.as_app("DELETE", "/api/displays/tab-let/key", &[], b"");
    assert_eq!(away.status, 204);
    assert_eq!(
        ask(&server, key, "GET", "/api/screen", &Value::Null),
        (401, "paired".into())
    );
    for mut page in pages {
        assert!(page.until("event: pair").is_some());
        assert!(page.until("nothing says this").is_none(), "it ended");
    }
    let all = told(&server.as_app("GET", "/api/displays", &[], b""));
    let _: types::WireDisplays = serde_json::from_value(all.clone()).expect("as the schema has it");
    assert_eq!(
        (&all["displays"][0]["id"], &all["displays"][0]["paired"]),
        (&json!("tab-let"), &json!(false))
    );
}

#[test]
fn a_display_is_given_only_what_its_screen_names() {
    let server = Server::start("may");
    put(&server, "/api/files/screens/open", &screen("clock.day"));
    let mut both = screen("calendar.next");
    let gpu = json!({ "id": "gpu", "widget": "sidegrid/gpu", "at": [1, 0, 1, 1] });
    let cards = both["pages"][0]["cards"].as_array_mut();
    cards.expect("cards").push(gpu);
    put(&server, "/api/files/screens/secret", &both);
    let pair = |title: &str, screen: &str| {
        let (typed, secret) = server.wait();
        let done = server.let_in(
            "displays",
            &typed,
            &json!({ "title": title, "screen": screen }),
        );
        assert_eq!(done.status, 201);
        let paired = told(&server.fetch(&secret));
        paired["key"].as_str().expect("a key").to_string()
    };
    let (open, secret) = (pair("open", "mine/open"), pair("secret", "mine/secret"));

    let token = format!("Bearer {open}");
    let own = told(&server.ask("GET", "/api/screen", &[("Authorization", &token)], b""));
    let _: types::WireOwnScreen =
        serde_json::from_value(own.clone()).expect("as the schema has it");
    assert_eq!(own["name"], "mine/open");
    assert_eq!(own["values"], json!(["clock.day", "media.cover"]));
    assert!(own["display"].get("key").is_none());

    let get = |key: &str, path: &str| ask(&server, key, "GET", path, &Value::Null);
    let no = (403, "not-on-it".to_string());
    for path in [
        "/api/values/now?names=",
        "/api/live?names=",
        "/api/live?display=secret&names=",
    ] {
        for name in [
            "calendar.next",
            "*",
            "clock.*",
            "alerts",
            "alerts.history",
            "clock.week",
        ] {
            assert_eq!(get(&open, &format!("{path}{name}")), no, "{path}{name}");
        }
    }
    assert_eq!(get(&open, "/api/values/now?names=clock.day").0, 200);
    assert_eq!(get(&secret, "/api/values/now?names=calendar.next").0, 200);
    assert_eq!(get(&secret, "/api/values/now?names=clock.day"), no);
    assert_eq!(get(&open, "/api/history?name=cpu.load&span=15"), no);
    // The readings of a row are for who may see its list.
    let row = "/api/history?name=gpus.one.load&span=15";
    assert_eq!((get(&secret, row).0, get(&open, row)), (200, no.clone()));
    assert_eq!(get(&open, "/api/screen/files/other.webp"), no);
    assert_eq!(get(&open, "/api/library/other.webp"), no);
    assert_eq!(get(&open, "/api/themes/mine/blue/x.svg"), no);
    assert_eq!(
        get(&open, "/api/themes/sidegrid/classic/drawings/gauge.svg").0,
        200
    );
    assert_eq!(get(&open, "/api/themes/sidegrid/classic/theme.json").0, 404);
    // Without names it is what it may see, and no more.
    let now = told(&server.ask("GET", "/api/values/now", &[("Authorization", &token)], b""));
    let names: Vec<_> = now["set"].as_object().expect("values").keys().collect();
    assert_eq!(names, ["clock.day"]);

    let post = |path: &str, body: Value| ask(&server, &open, "POST", path, &body);
    assert_eq!(post("/api/do", json!({ "do": "media.next" })), no);
    assert_eq!(post("/api/do", json!({ "do": "screen.mute" })), no);
    // No key on its screen locks the page. One that is locked is unlocked from the display all the same, and never locked by that.
    let lock = json!({ "do": "screen.lock" });
    assert_eq!(post("/api/do", lock.clone()), no);
    let locked = server.as_app(
        "POST",
        "/api/do?display=open",
        &[],
        lock.to_string().as_bytes(),
    );
    assert_eq!(locked.status, 202);
    assert_eq!(post("/api/do", json!({ "do": "screen.next" })), no);
    assert_eq!(post("/api/do", lock), no);
    let turn = || post("/api/touch", json!({ "page": "one" })).0;
    assert_eq!(turn(), 409);
    for _ in 0..2 {
        let unlock = json!({ "do": "screen.lock", "with": { "on": false } });
        assert_eq!(post("/api/do", unlock).0, 202);
        assert_eq!(turn(), 204);
    }
    assert_eq!(post("/api/touch", json!({ "screen": "mine/secret" })), no);
    assert_eq!(post("/api/touch", json!({ "page": "none" })).0, 404);
    assert_eq!(post("/api/touch", json!({ "page": "one" })).0, 204);
    assert_eq!(post("/api/seen", json!({ "id": "none-1" })).0, 404);

    // Nobody else's connection, and nothing of the old screen once it shows another.
    let mut page = Page::with(&server, &token, "names=clock.day");
    let line = page.until("\"connection\":").expect("who it is");
    let line: Value = serde_json::from_str(line.trim_start_matches("data: ")).expect("JSON");
    let names = format!(
        "/api/live/{}/names",
        line["connection"].as_str().expect("an id")
    );
    let asked = json!({ "seq": 1, "names": ["calendar.next"] });
    assert_eq!(
        ask(&server, &secret, "POST", &names, &asked),
        (404, "missing".into())
    );
    assert_eq!(ask(&server, &open, "POST", &names, &asked), no);
    assert!(page.until("clock.day").is_some());
    let control = json!({ "display": "open", "screen": "mine/secret" });
    assert_eq!(
        server
            .as_app("POST", "/api/control", &[], control.to_string().as_bytes())
            .status,
        204
    );
    assert!(page.until("mine/secret").is_some());
    assert_eq!(get(&open, "/api/values/now?names=clock.day"), no);
}

#[test]
fn a_name_of_the_users_own_reaches_a_display_and_goes_away_again() {
    let server = Server::start("names");
    put(&server, "/api/files/screens/desk", &screen("clock.day"));
    let token = format!("Bearer {}", server.pair("displays"));
    let mut page = Page::with(&server, &token, "names=");
    assert!(page.until("event: screen").is_some());
    let value = || {
        let list = told(&server.ask("GET", "/api/values", &[("Authorization", &token)], b""));
        let _: types::WireValueList =
            serde_json::from_value(list.clone()).expect("as the schema has it");
        let all = list["values"].as_array().expect("values");
        all.iter()
            .find(|v| v["id"] == "clock.day")
            .expect("it")
            .clone()
    };
    let before = value();
    let path = "/api/files/settings";
    let names =
        json!({ "format": 1, "names": { "clock.day": "How far today is", "cpu.load": "Mine" } });
    put(&server, path, &names);
    assert!(page.until("event: screen").is_some(), "it is told at once");
    let named = value();
    assert_eq!(named["label"], "How far today is");
    assert_eq!(named["given"], before["label"]);

    // One that isn't on the screen is nothing to it, and without the name all is as before.
    let version = server.as_app("GET", path, &[], b"");
    let version = version.header("etag").expect("a version").to_string();
    let none = json!({ "format": 1 }).to_string();
    let from = [("If-Match", version.as_str())];
    let saved = server.as_app("PUT", path, &from, none.as_bytes());
    assert_eq!(
        saved.status,
        200,
        "{}",
        String::from_utf8_lossy(&saved.body)
    );
    assert!(page.until("event: screen").is_some());
    assert_eq!(value(), before);

    let uses = told(&server.as_app("GET", "/api/value-uses?name=clock.day", &[], b""));
    let _: types::WireUses = serde_json::from_value(uses.clone()).expect("as the schema has it");
    let on = json!({ "kind": "screens", "id": "desk", "title": "Desk", "pages": ["One"],
        "everywhere": false, "template": false, "rules": true });
    assert_eq!(uses, json!({ "uses": [on], "unsure": [] }));
}

/// Wherever they are: a rule and an alert count as a card does, and one name counts once.
#[test]
fn the_values_of_a_sensor_program_that_are_in_use_are_counted() {
    let server = Server::start("used");
    let name = |id: &str| format!("sensors-infopanel.libre.{id}");
    let mut desk = screen(&name("a"));
    desk["rules"][0]["when"] = json!({ "value": name("b"), "above": 1 });
    put(&server, "/api/files/screens/desk", &desk);
    let when = |id: &str| json!({ "value": name(id), "above": 1 });
    let alerts = json!([
        { "id": "one", "title": "One", "severity": "warning", "when": when("a") },
        { "id": "two", "title": "Two", "severity": "warning", "when": when("c") },
    ]);
    let alerts = json!({ "format": 1, "alerts": alerts });
    put(&server, "/api/files/alerts", &alerts);
    let says = json!({ "do": "obs.scene", "with": { "scene": format!("{{{}}}", name("d")) } });
    let scenes = json!({ "format": 1, "scenes": [
        { "id": "evening", "title": "Evening", "steps": [{ "do": says }] },
        { "id": "other", "title": "Other", "steps": [{ "do": { "do": "media.next" } }] },
    ] });
    put(&server, "/api/files/scenes", &scenes);
    let own = json!({ "id": "ip", "title": "InfoPanel 2", "for": "infopanel" });
    let own = json!({ "format": 1, "connections": [own] });
    std::fs::write(server.root.join("state/connections.json"), own.to_string()).expect("written");
    let gone = "/api/connections/ip/uses";
    let began = std::time::Instant::now();
    while server.as_app("GET", gone, &[], b"").status != 200 {
        assert!(began.elapsed().as_secs() < 20, "the connection is known");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let uses = told(&server.as_app("GET", gone, &[], b""));
    let uses = uses["uses"].as_array().expect("a list").iter();
    let uses: Vec<_> = uses.filter_map(|one| one["id"].as_str()).collect();
    assert_eq!(uses, ["desk", "one", "two", "evening"]);
    let told = told(&server.as_app("GET", "/api/sensor-programs", &[], b""));
    let _: types::WireSensorPrograms =
        serde_json::from_value(told.clone()).expect("as the schema has it");
    assert_eq!(told["used"], json!({ "rust-panel": 0, "infopanel": 4 }));
}

#[test]
fn the_rules_say_which_one_decides_and_a_page_is_tried_on_one_display() {
    let server = Server::start("rules");
    let mut desk = screen("clock.day");
    let always = desk["rules"][0].clone();
    let rule = |id: &str, more: Value| {
        let mut rule = always.clone();
        rule["id"] = id.into();
        for (key, value) in more.as_object().into_iter().flatten() {
            rule[key] = value.clone();
        }
        rule
    };
    let never = json!({ "value": "clock.day", "above": 9000 });
    let rules = json!([
        rule("off", json!({ "off": true, "page": "one" })),
        rule("no", json!({ "when": never, "page": "one" })),
        rule("soon", json!({ "for": 3600, "page": "one" })),
        always,
        rule("late", json!({ "page": "one" })),
        rule("counts", json!({ "when": "countdown.next", "off": true })),
        rule("over", json!({ "when": "countdown.over" })),
    ]);
    let count = json!({ "id": "count", "widget": "sidegrid/countdown", "at": [2, 0, 2, 2], "settings": { "at": "2999-12-31T20:00" } });
    let cards = desk["pages"][0]["cards"].as_array_mut().expect("cards");
    cards.push(count);
    desk["rules"] = rules.clone();
    let day = json!({ "id": "day", "title": "Day", "when": { "value": "clock.day", "above": -1 }, "show": "A day" });
    desk["island"] = json!({ "rules": [day] });
    put(&server, "/api/files/screens/desk", &desk);
    let keys = ["left", "right"].map(|title| {
        let (typed, secret) = server.wait();
        let with = json!({ "title": title, "screen": "mine/desk" });
        assert_eq!(server.let_in("displays", &typed, &with).status, 201);
        let paired = told(&server.fetch(&secret));
        paired["key"].as_str().expect("a key").to_string()
    });
    let mut page = Page::with(&server, &format!("Bearer {}", keys[0]), "names=");
    assert!(page.until("\"page\":\"two\"").is_some(), "the rule holds");
    let now = || told(&server.as_app("GET", "/api/rules?screen=mine/desk", &[], b""));
    let said = now();
    let _: types::WireRules = serde_json::from_value(said.clone()).expect("as the schema has it");
    assert_eq!(said["island"][0]["rule"], day, "as the file has it");
    let island = &said["displays"][0]["island"];
    let shows = json!({ "from": "rule", "id": "day" });
    assert_eq!((&island["on"], &island["shows"]), (&json!(true), &shows));
    assert!(island["rules"][0]["last"].is_number() && island["rules"][0]["since"].is_number());
    let each = said["rules"].as_array().expect("rules");
    let as_written: Vec<_> = each.iter().map(|one| one["rule"].clone()).collect();
    assert_eq!(json!(as_written), rules, "as the file has them");
    let holds: Vec<_> = each.iter().map(|one| one["holds"] == true).collect();
    assert_eq!(holds, [true, false, true, true, true, true, false]);
    let lacks = |i: usize| each[i]["lacks"].clone();
    assert_eq!((lacks(5), lacks(6)), (json!([]), json!([])));
    let left = &said["displays"][0];
    assert_eq!(
        (&left["rule"], &left["page"]),
        (&json!("always"), &json!("two"))
    );
    let holding = left["holding"].as_array().expect("those that hold");
    let holding: Vec<_> = holding.iter().map(|one| &one["id"]).collect();
    assert_eq!(holding, ["soon", "always", "late"]);

    let files = || {
        let read = |file: &str| fs::read(server.root.join(file)).expect("the file");
        [
            read("state/displays.json"),
            read("mine/screens/desk/screen.json"),
        ]
    };
    let before = files();
    let tries = |body: Value| {
        let body = body.to_string();
        server
            .as_app("POST", "/api/rules/try", &[], body.as_bytes())
            .status
    };
    let show =
        |screen: &str| json!({ "display": "left", "show": { "screen": screen, "page": "one" } });
    assert_eq!(tries(show("mine/other")), 404);
    assert_eq!(tries(show("mine/desk")), 204);
    assert!(page.until("\"page\":\"one\"").is_some());
    assert!(page.until("One is only tried out").is_some(), "it says so");
    let pages = || {
        let said = now();
        [0, 1].map(|i| said["displays"][i]["page"].clone())
    };
    assert_eq!(pages(), ["one", "two"]);
    assert_eq!(now()["displays"][0]["rule"], "always", "under it");
    assert_eq!(tries(json!({ "display": "left" })), 204);
    assert_eq!(pages(), ["two", "two"]);
    assert_eq!(files(), before);
}

#[test]
fn a_remote_changes_the_displays_and_reads_nothing() {
    let server = Server::start("remote");
    put(&server, "/api/files/screens/desk", &screen("clock.day"));
    let (display, remote) = (server.pair("displays"), server.pair("remotes"));
    let mut page = Page::with(&server, &format!("Bearer {display}"), "names=");
    assert!(page.until("\"page\":\"two\"").is_some(), "the rule holds");
    let change = |body: Value| ask(&server, &remote, "POST", "/api/control", &body).0;
    assert_eq!(
        change(json!({ "display": "desk", "page": "one", "dim": 40 })),
        204
    );
    assert!(page.until("\"page\":\"one\"").is_some());
    assert!(page.until("\"brightness\":40").is_some(), "by its old name");
    assert_eq!(change(json!({ "display": "desk", "brightness": 30 })), 204);
    assert!(page.until("\"brightness\":30").is_some());
    assert_eq!(change(json!({ "page": "none" })), 404);
    assert_eq!(change(json!({ "display": "other", "dim": 1 })), 404);
    assert_eq!(change(json!({})), 400);
    assert_eq!(change(json!({ "mute": 5 })), 204);
    // One thing that can't be, and none of it is done.
    for (wrong, status) in [
        (json!({ "brightness": 10, "page": "none" }), 404),
        (json!({ "brightness": 101 }), 422),
        (json!({ "brightness": 10, "mute": 10081 }), 422),
        (json!({ "brightness": 10, "mute": 1e300 }), 422),
        (json!({ "dim": -1 }), 422),
    ] {
        assert_eq!(change(wrong.clone()), status, "{wrong}");
    }
    let key = format!("Bearer {remote}");
    let now = told(&server.ask("GET", "/api/control", &[("Authorization", &key)], b""));
    assert_eq!(now["displays"][0]["brightness"], 30.0);
    let token = format!("Bearer {remote}");
    let all = told(&server.ask("GET", "/api/control", &[("Authorization", &token)], b""));
    assert_eq!(all["displays"][0]["page"], "one");
    assert!(all["muted"].is_number());
    assert_eq!(
        server
            .as_app("DELETE", "/api/remotes/desk", &[], b"")
            .status,
        204
    );
    assert_eq!(change(json!({ "dim": 1 })), 401);
}

/// Whoever was sent away stays away: also when the file can't be written, and when a backup of before that is put back.
#[test]
fn nothing_brings_back_who_was_sent_away() {
    let server = Server::start("stays-away");
    let first = server.pair("displays");
    let get = |key: &str| ask(&server, key, "GET", "/api/screen", &Value::Null).0;
    let away = || server.as_app("DELETE", "/api/displays/desk/key", &[], b"");
    let backup = told(&server.as_app("POST", "/api/backups", &[], b""));
    let restore = format!(
        "/api/backups/{}/restore",
        backup["name"].as_str().expect("a name")
    );
    let restore = || {
        server
            .as_app("POST", &restore, &[], b"{ \"accept\": true }")
            .status
    };

    // The file can't be read: it is gone all the same, and the studio is told.
    let file = server.root.join("state/displays.json");
    let before = fs::read(&file).expect("the file");
    fs::write(&file, "{ not JSON").expect("written");
    let done = away();
    assert_eq!((done.status, code(&done).as_str()), (500, "not-written"));
    assert_eq!(get(&first), 401);
    // Put back by hand, with the key still in it.
    fs::write(&file, before).expect("written");
    assert_eq!(server.as_app("GET", "/api/displays", &[], b"").status, 200);
    let gone = || !fs::read_to_string(&file).is_ok_and(|text| text.contains("sha256:"));
    let began = std::time::Instant::now();
    while !gone() && began.elapsed() < support::PATIENCE {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(gone() && get(&first) == 401);

    assert_eq!(restore(), 200);
    assert_eq!(get(&first), 401, "it has no key now, so it gets none");
    // It has another one now, and keeps that.
    let (typed, secret) = server.wait();
    let again = server.let_in("displays", &typed, &json!({ "display": "desk" }));
    assert_eq!(again.status, 201);
    let paired = told(&server.fetch(&secret));
    let second = paired["key"].as_str().expect("a key");
    assert_eq!(restore(), 200);
    assert_eq!((get(&first), get(second)), (401, 200));
}

/// Ends it, and starts another one on its folder, at its port. Its folder is there until the first one is dropped.
fn again(server: &mut Server, before: &mut Vec<Server>) {
    let stop = server.as_app("POST", "/api/stop", &[], b"");
    assert_eq!(stop.status, 202);
    server.child.wait().expect("ended");
    let next = Server::at(server.root.clone(), server.port);
    before.push(std::mem::replace(server, next));
}

/// The studio can undo what ended a key, and then saves it once more. The server that ended it can be gone by then.
#[test]
fn a_save_brings_no_key_back() {
    let mut before = Vec::new();
    let mut server = Server::start("undone");
    let key = server.pair("displays");
    let is_in = |server: &Server| ask(server, &key, "GET", "/api/screen", &Value::Null).0;
    let read = |server: &Server| {
        let found = server.as_app("GET", "/api/files/displays", &[], b"");
        let version = found.header("etag").expect("a version").to_string();
        (told(&found), version)
    };
    let save = |server: &Server, doc: &Value| {
        let version = read(server).1;
        let from = [("If-Match", version.as_str())];
        let body = doc.to_string();
        let done = server.as_app("PUT", "/api/files/displays", &from, body.as_bytes());
        assert_eq!(done.status, 200);
    };
    let with_key = read(&server).0;
    let mut titled = with_key.clone();
    titled["displays"][0]["title"] = "Another".into();
    save(&server, &titled);
    assert_eq!(is_in(&server), 200, "a save that has it keeps it");

    let mut window = with_key.clone();
    let desk = window["displays"][0].as_object_mut().expect("a display");
    desk.remove("key");
    desk.insert("kind".into(), "window".into());
    desk.insert("monitor".into(), "Example 27".into());
    for ended in [window, json!({ "format": 1, "displays": [] })] {
        save(&server, &ended);
        again(&mut server, &mut before);
        save(&server, &with_key);
        assert_eq!(is_in(&server), 401);
        again(&mut server, &mut before);
        assert_eq!(is_in(&server), 401);
        assert!(read(&server).0["displays"][0]["key"].is_null());
    }
}

/// Everything is reset, and that is undone with the backup it made: the windows are back too.
#[test]
fn undoing_a_reset_brings_the_windows_back() {
    let server = Server::start("unreset");
    let desk = json!({ "id": "desk", "title": "Desk", "kind": "window", "monitor": "Example 27", "path": "a" });
    let doc = json!({ "format": 1, "displays": [desk] });
    put(&server, "/api/files/displays", &doc);
    let accept = b"{ \"accept\": true }";
    let displays =
        || told(&server.as_app("GET", "/api/files/displays", &[], b""))["displays"].clone();
    let reset = server.as_app("POST", "/api/reset", &[], accept);
    assert_eq!((reset.status, displays()), (200, json!([])));
    let backup = told(&reset);
    let restore = format!(
        "/api/backups/{}/restore",
        backup["backup"].as_str().expect("a name")
    );
    assert_eq!(server.as_app("POST", &restore, &[], accept).status, 200);
    assert_eq!(displays(), json!([desk]));
}

/// The file of the remotes is broken: sending one away keeps the others.
#[test]
fn a_broken_file_loses_no_remote() {
    let server = Server::start("remotes");
    let keys = ["one", "two", "three"].map(|title| {
        let (typed, secret) = server.wait();
        let done = server.let_in("remotes", &typed, &json!({ "title": title }));
        assert_eq!(done.status, 201);
        let paired = told(&server.fetch(&secret));
        paired["key"].as_str().expect("a key").to_string()
    });
    let file = server.root.join("state/remotes.json");
    fs::write(&file, "{ not JSON").expect("written");
    let away = server.as_app("DELETE", "/api/remotes/two", &[], b"");
    assert_eq!(away.status, 204);
    let get = |key: &str| ask(&server, key, "GET", "/api/control", &Value::Null).0;
    assert_eq!(keys.each_ref().map(|key| get(key)), [200, 401, 200]);
    let kept: Value = serde_json::from_slice(&fs::read(&file).expect("the file")).expect("JSON");
    let kept = kept["remotes"].as_array().expect("a list").iter();
    assert_eq!(kept.map(|r| &r["id"]).collect::<Vec<_>>(), ["one", "three"]);
}

#[test]
fn wrong_keys_cost_a_wait_and_lock_nobody_out() {
    let server = Server::start("wrong");
    let key = server.pair("displays");
    let get = |key: &str| ask(&server, key, "GET", "/api/screen", &Value::Null);
    for n in 0..10 {
        assert_eq!(get(&format!("{n}")), (401, "paired".into()));
    }
    assert_eq!(get("0"), (429, "wait".into()));
    assert_eq!(get(&key).0, 200);
}

/// The displays that were let in are still there after a restart, and what the alerts said too: in its own file and in no other.
#[test]
fn a_restart_keeps_the_displays_and_what_the_alerts_said() {
    let mut server = Server::start("again");
    put(&server, "/api/files/screens/desk", &screen("clock.day"));
    let key = server.pair("displays");
    let alerts = json!({ "format": 1, "alerts": [{
        "id": "late", "title": "It is a secret", "severity": "danger", "when": { "value": "clock.day", "above": -1 }, "look": { "seconds": 0 }
    }] });
    put(&server, "/api/files/alerts", &alerts);
    let token = format!("Bearer {key}");
    let mut page = Page::with(&server, &token, "names=");
    let alert = page.until("It is a secret").expect("it comes");
    let alert: Value = serde_json::from_str(alert.trim_start_matches("data: ")).expect("JSON");
    let _: types::WireLiveAlert =
        serde_json::from_value(alert.clone()).expect("as the schema has it");
    let id = json!({ "id": alert["show"]["id"] });
    assert_eq!(ask(&server, &key, "POST", "/api/seen", &id).0, 204);
    let now = told(&server.as_app("GET", "/api/alerts", &[], b""));
    let _: types::WireAlertsNow =
        serde_json::from_value(now.clone()).expect("as the schema has it");
    assert_eq!(now["open"], json!([]));
    assert!(now["history"][0]["seen"].is_number());
    // A card has of it what it shows, and no more.
    let shown = server.as_app("GET", "/api/values/now?names=alerts.history", &[], b"");
    let shown = &told(&shown)["set"]["alerts.history"][0];
    let fields: Vec<_> = shown.as_object().expect("a row").keys().collect();
    assert_eq!(fields, ["ended", "id", "name", "since", "state"]);
    assert_eq!(shown["name"], "It is a secret");

    let backup = server.as_app("POST", "/api/backups", &[], b"");
    assert_eq!(told(&backup)["left"], json!([]));
    assert_eq!(server.as_app("POST", "/api/stop", &[], b"").status, 202);
    assert_eq!(server.child.wait().expect("ended").code(), Some(0));
    let history =
        fs::read_to_string(server.root.join("state/alert-history.json")).expect("the file");
    assert!(history.contains("It is a secret"));
    let log = fs::read_to_string(server.root.join("logs/server.log")).expect("the log");
    assert!(!log.contains("secret") && !log.contains(&key));

    let again = Server::at(server.root.clone(), server.port);
    let mut page = Page::with(&again, &token, "names=");
    assert!(page.until("\"rule\":\"always\"").is_some());
    assert!(
        page.until("It is a secret").is_some(),
        "it still holds, so it comes again"
    );
    let now = told(&again.as_app("GET", "/api/alerts", &[], b""));
    assert_eq!(now["history"].as_array().map(Vec::len), Some(2));
}

/// Where the sensors come from is the user's own business, and a password in that address goes nowhere at all.
#[test]
fn no_display_hears_the_address_of_the_sensors() {
    // Something that wants a key, and then nobody.
    let program = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = program.local_addr().expect("an address").to_string();
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        for stream in program.incoming() {
            let mut stream = stream.expect("a connection");
            let _ = stream.read(&mut [0; 2048]);
            let no = "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = stream.write_all(no.as_bytes());
        }
    });
    let nobody = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let gone = nobody.local_addr().expect("an address").to_string();
    drop(nobody);

    let root = std::env::temp_dir().join(format!("sidegrid-address-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("state")).expect("a folder");
    let by_hand = |address: &str| {
        let doc = json!({ "format": 1, "names": { "cpu.load": "Mine" }, "network": { "data": { "address": address } } });
        fs::write(root.join("state/settings.json"), doc.to_string()).expect("written");
    };
    by_hand(&format!("http://name:key-7719@{at}"));
    let mut command = support::command(&root);
    command.env("SIDEGRID_SOURCES", "clock,sensor-api");
    let server = Server::by(root.clone(), command);
    let mut desk = screen("cpu.load");
    let cards = desk["pages"][0]["cards"].as_array_mut();
    cards.expect("cards").push(card("b", 1, "services"));
    put(&server, "/api/files/screens/desk", &desk);
    let token = format!("Bearer {}", server.pair("displays"));
    let mut page = Page::with(&server, &token, "names=cpu.load,services");
    let mut heard = page.heard("No sensor source").expect("it says so");

    // The other settings are as they were written.
    let list = told(&server.as_app("GET", "/api/values", &[], b""));
    let all = list["values"].as_array().expect("values");
    let load = all.iter().find(|v| v["id"] == "cpu.load").expect("it");
    assert_eq!(load["label"], "Mine");
    let programs = server.as_app("GET", "/api/sensor-programs", &[], b"");
    assert_eq!(told(&programs), json!({ "programs": [] }));

    for (address, says) in [(&at, "Access denied"), (&gone, "No response")] {
        by_hand(&format!("http://{address}"));
        server.as_app("GET", "/api/values", &[], b"");
        // In the list of the services, and as how the source is doing.
        for _ in 0..2 {
            heard += &page.heard(says).expect("it says so");
        }
    }
    assert!(heard.contains("event: sources") && heard.contains("\"services\""));
    // Also when it was written there just now, and nobody has looked at it yet.
    by_hand(&format!("http://name:key-7719@{at}"));
    let backup = told(&server.as_app("POST", "/api/backups", &[], b""));
    let name = backup["name"].as_str().expect("its name");
    let file = root.join("backups").join(format!("{name}.zip"));
    let mut zip = zip::ZipArchive::new(fs::File::open(file).expect("it opens")).expect("a zip");
    let mut kept = String::new();
    let mut settings = zip
        .by_name("sidegrid-backup/state/settings.json")
        .expect("the settings");
    std::io::Read::read_to_string(&mut settings, &mut kept).expect("text");
    assert!(
        kept.contains("Mine") && !kept.contains("key-7719"),
        "{kept}"
    );
    let log = fs::read_to_string(root.join("logs/server.log")).expect("the log");
    for secret in ["key-7719", &at, &gone] {
        assert!(!heard.contains(secret), "{secret}: {heard}");
        assert!(!log.contains(secret), "{secret}: {log}");
    }
}

/// What the studio asks about alerts, saved or not, and that a page stays locked when the server is ended at once.
#[test]
fn a_lock_outlives_the_server_and_each_alert_says_how_it_stands() {
    let mut server = Server::start("stands");
    put(&server, "/api/files/screens/desk", &screen("clock.day"));
    let key = server.pair("displays");
    let one = |id: &str, more: Value| {
        let mut alert = json!({ "id": id, "title": id, "severity": "danger", "when": { "value": "clock.day", "above": -1 }, "look": { "style": "card", "seconds": 0 } });
        for (key, value) in more.as_object().into_iter().flatten() {
            alert[key] = value.clone();
        }
        alert
    };
    let all = json!([
        one("first", json!({})),
        one("second", json!({})),
        one("soon", json!({ "for": 3600 })),
        one("off", json!({ "off": true })),
    ]);
    put(
        &server,
        "/api/files/alerts",
        &json!({ "format": 1, "alerts": all }),
    );
    let token = format!("Bearer {key}");
    let mut page = Page::with(&server, &token, "names=");
    assert!(page.until("\"waiting\":1").is_some(), "one waits behind");
    let now = told(&server.as_app("GET", "/api/alerts", &[], b""));
    let _: types::WireAlertsNow =
        serde_json::from_value(now.clone()).expect("as the schema has it");
    let each = now["alerts"].as_array().expect("alerts");
    let of = |key: &str| each.iter().map(|one| one[key].clone()).collect::<Vec<_>>();
    assert_eq!(json!(of("holds")), json!([true, true, true, true]));
    assert_eq!(json!(of("on")), json!([true, true, false, false]));
    let has = |key: &str| of(key).iter().map(|v| !v.is_null()).collect::<Vec<_>>();
    assert_eq!(has("last"), [true, true, false, false]);
    assert_eq!(has("waits"), [false, false, true, false]);

    let past = |alert: Value| {
        let body = json!({ "alert": alert }).to_string();
        let said = server.as_app("POST", "/api/alerts/past", &[], body.as_bytes());
        let said = told(&said);
        let _: types::WireAlertPast =
            serde_json::from_value(said.clone()).expect("as the schema has it");
        said
    };
    assert_eq!(past(one("new", json!({})))["holds"], true);
    let locked = one("page", json!({ "when": "screen.locked" }));
    assert_eq!(past(locked)["never"], "page");
    let counted = past(one("counted", json!({ "when": "countdown.over" })));
    assert_eq!(counted["never"], "countdown");
    assert!(counted["times"].is_null() && counted["without"].is_null());
    let note = json!({ "id": "note", "title": "Note", "severity": "info", "notice": {} });
    assert!(past(note)["times"].is_null());

    let lock = json!({ "do": "screen.lock" });
    let displays = told(&server.as_app("GET", "/api/displays", &[], b""));
    let id = displays["displays"][0]["id"].as_str().expect("an id");
    let path = format!("/api/do?display={id}");
    let done = server.as_app("POST", &path, &[], lock.to_string().as_bytes());
    assert_eq!(done.status, 202);
    assert!(page.until("\"locked\":true").is_some());
    let file = server.root.join("state/locks.json");
    let began = std::time::Instant::now();
    while !fs::read_to_string(&file).is_ok_and(|text| text.contains("mine/desk")) {
        assert!(began.elapsed() < support::PATIENCE, "it is written at once");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    server.child.kill().expect("ended");
    server.child.wait().expect("ended");
    let again = Server::at(server.root.clone(), server.port);
    let mut page = Page::with(&again, &token, "names=");
    let said = page.until("\"locked\":").expect("a page");
    assert!(said.contains("\"locked\":true"), "{said}");
}

/// Every file below this folder that has this text in it.
fn having(folder: &std::path::Path, text: &str) -> Vec<std::path::PathBuf> {
    let inside = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut found = Vec::new();
    for path in inside.map(|entry| entry.path()) {
        if path.is_dir() {
            found.extend(having(&path, text));
        } else if fs::read(&path).is_ok_and(|bytes| String::from_utf8_lossy(&bytes).contains(text))
        {
            found.push(path);
        }
    }
    found
}

#[test]
fn a_display_on_this_pc_gets_a_key_without_a_code_and_the_key_is_said_once() {
    let server = Server::start("windows");
    put(
        &server,
        "/api/files/settings",
        &json!({ "format": 1, "debug": true }),
    );
    let desk = json!({ "id": "desk", "title": "Desk", "kind": "window", "monitor": "Example 27", "path": "a" });
    let page = json!({ "id": "page", "title": "Page", "kind": "page" });
    put(
        &server,
        "/api/files/displays",
        &json!({ "format": 1, "displays": [desk, page] }),
    );
    let ask_for =
        |id: &str, how: &str| server.as_app("POST", &format!("/api/displays/{id}/{how}"), &[], b"");
    let mut told_keys = Vec::new();
    let mut key = |id: &str, how: &str| {
        let reply = ask_for(id, how);
        assert_eq!(reply.status, 201);
        assert_eq!(reply.header("cache-control"), Some("no-store"));
        let new: types::WireNewKey =
            serde_json::from_slice(&reply.body).expect("as the schema has it");
        told_keys.push(new.key.clone());
        new.key
    };
    let is_in = |key: &str| ask(&server, key, "GET", "/api/screen", &Value::Null).0;
    let is_now = |id: &str| {
        let all = told(&server.as_app("GET", "/api/files/displays", &[], b""));
        let all = all["displays"].as_array().expect("displays").clone();
        let mut one = all.into_iter().find(|d| d["id"] == id).expect("there");
        one["key"] = one["key"].is_string().into();
        one
    };

    // Each new one ends the one before, for the window as for an address.
    let first = key("desk", "window");
    let second = key("desk", "window");
    assert_eq!((is_in(&first), is_in(&second)), (401, 200));
    assert_eq!(is_now("desk")["path"], "a");
    let copied = key("page", "address");
    let again = key("page", "address");
    assert_eq!((is_in(&copied), is_in(&again)), (401, 200));

    // A page has no window, and nobody gets a key for a display there isn't. No answer that says no has a key in it.
    for (id, how, status, why) in [
        ("page", "window", 409, "no-window"),
        ("none", "window", 404, "missing"),
        ("none", "address", 404, "missing"),
    ] {
        let reply = ask_for(id, how);
        assert_eq!((reply.status, code(&reply).as_str()), (status, why));
        assert!(!String::from_utf8_lossy(&reply.body).contains("\"key\""));
    }
    assert_eq!(is_in(&again), 200, "and nobody was sent away by that");

    // With an address, or sent away, it is no window any more: else the app would open it again.
    let address = key("desk", "address");
    assert_eq!((is_in(&second), is_in(&address)), (401, 200));
    let page = json!({ "id": "desk", "title": "Desk", "kind": "page", "key": true });
    assert_eq!(is_now("desk"), page);
    let back = json!({ "id": "desk", "title": "Desk", "kind": "window", "monitor": "Example 27" });
    let found = server.as_app("GET", "/api/files/displays", &[], b"");
    let version = [("If-Match", found.header("etag").expect("a version"))];
    let doc = json!({ "format": 1, "displays": [back] }).to_string();
    let done = server.as_app("PUT", "/api/files/displays", &version, doc.as_bytes());
    assert_eq!(done.status, 200);
    let third = key("desk", "window");
    let away = || server.as_app("DELETE", "/api/displays/desk/key", &[], b"");
    assert_eq!((away().status, is_in(&third)), (204, 401));
    assert_eq!(is_now("desk")["kind"], "page");
    assert_eq!(ask_for("desk", "window").status, 409);

    // A copied address is over once its display is a window, also when the studio undoes that: then the file has the old key again.
    let save = |change: &dyn Fn(&mut Value)| {
        let found = server.as_app("GET", "/api/files/displays", &[], b"");
        let version = [("If-Match", found.header("etag").expect("a version"))];
        let mut doc = told(&found);
        change(&mut doc["displays"][0]);
        let doc = doc.to_string();
        let done = server.as_app("PUT", "/api/files/displays", &version, doc.as_bytes());
        assert_eq!(done.status, 200);
    };
    let old = key("desk", "address");
    assert_eq!(is_in(&old), 200);
    let hash = told(&server.as_app("GET", "/api/files/displays", &[], b""));
    let page = hash["displays"][0].clone();
    assert!(page["key"].is_string());
    save(&|desk| *desk = back.clone());
    assert_eq!(is_in(&old), 401);
    save(&|desk| *desk = page.clone());
    assert_eq!(is_in(&old), 401);

    // A window that is sent away while its file is held is a page once it can be written, and gets no key meanwhile.
    save(&|desk| *desk = back.clone());
    let fourth = key("desk", "window");
    let file = server.root.join("state/displays.json");
    let held = {
        use std::os::windows::fs::OpenOptionsExt;
        let mut only_read = fs::File::options();
        only_read.read(true).share_mode(1);
        only_read.open(&file).expect("held")
    };
    let done = away();
    assert_eq!((done.status, code(&done).as_str()), (500, "not-written"));
    assert_eq!(is_in(&fourth), 401);
    assert_eq!(is_now("desk")["kind"], "window", "the file still says so");
    assert_eq!(ask_for("desk", "window").status, 409);
    drop(held);
    let began = std::time::Instant::now();
    while is_now("desk")["kind"] == "window" && began.elapsed() < support::PATIENCE {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let page = json!({ "id": "desk", "title": "Desk", "kind": "page", "key": false });
    assert_eq!(is_now("desk"), page);

    // Nowhere but in those answers: not in a file, a backup, the log with everything in it, or the report.
    assert_eq!(server.as_app("POST", "/api/backups", &[], b"").status, 201);
    let report = server.as_app("GET", "/api/report", &[], b"");
    assert_eq!(report.status, 200);
    let log = fs::read_to_string(server.root.join("logs/server.log")).expect("the log");
    assert!(log.contains("POST /api/displays/{id}/window: 201"), "{log}");
    assert_eq!(told_keys.len(), 8);
    // What is in a zip can't be read from outside.
    let backups = fs::read_dir(server.root.join("backups")).expect("the backups");
    let mut packed = String::new();
    for backup in backups
        .flatten()
        .filter(|b| b.path().extension().is_some_and(|e| e == "zip"))
    {
        let file = fs::File::open(backup.path()).expect("opened");
        let mut zip = zip::ZipArchive::new(file).expect("a zip");
        for i in 0..zip.len() {
            let mut bytes = Vec::new();
            let mut entry = zip.by_index(i).expect("a file");
            entry.read_to_end(&mut bytes).expect("read");
            packed += &String::from_utf8_lossy(&bytes);
        }
    }
    assert!(packed.contains("\"desk\""), "the displays are in it");
    for key in &told_keys {
        assert!(!String::from_utf8_lossy(&report.body).contains(key));
        assert!(!packed.contains(key));
        assert_eq!(having(&server.root, key), Vec::<std::path::PathBuf>::new());
    }
}

#[test]
fn a_display_that_is_let_in_again_keeps_its_dots_as_they_were() {
    let server = Server::start("dots");
    let old =
        json!({ "format": 1, "displays": [{ "id": "hall", "title": "Hall", "kind": "page" }] });
    put(&server, "/api/files/displays", &old);
    let (typed, _) = server.wait();
    let again = server.let_in("displays", &typed, &json!({ "display": "hall" }));
    assert_eq!(again.status, 201);
    let file = fs::read_to_string(server.root.join("state/displays.json")).expect("the file");
    assert!(file.contains("sha256:") && !file.contains("dots"), "{file}");
}

/// Whoever pairs one hasn't touched that file, so they are told which it is and what helps.
#[test]
fn a_display_isnt_paired_over_what_a_later_version_saved() {
    let server = Server::start("later-displays");
    let file = server.root.join("state/displays.json");
    let later = r#"{"format":2,"savedBy":"9999.1.0","displays":[]}"#;
    fs::create_dir_all(file.parent().expect("a folder")).expect("made");
    fs::write(&file, later).expect("written");
    let (code, _) = server.wait();
    let refused = server.let_in("displays", &code, &json!({ "title": "Hall" }));
    let say = "Sidegrid 9999.1 saved your displays (state/displays.json), and this version can't read that file. Update Sidegrid, or put back a backup from before the update.";
    assert_eq!(refused.status, 422);
    assert_eq!(told(&refused)["error"]["say"], say);
    assert_eq!(fs::read_to_string(&file).expect("read"), later);
}

#[test]
fn what_fingers_do_on_one_display_is_allowed_there_and_on_no_other() {
    let server = Server::start("gestures");
    put(&server, "/api/files/screens/open", &screen("clock.day"));
    let mut other = screen("clock.day");
    other["title"] = "Other".into();
    put(&server, "/api/files/screens/other", &other);
    let pair = |title: &str| {
        let (typed, secret) = server.wait();
        let to = json!({ "title": title, "screen": "mine/open" });
        assert_eq!(server.let_in("displays", &typed, &to).status, 201);
        let paired = told(&server.fetch(&secret));
        paired["key"].as_str().expect("a key").to_string()
    };
    let (desk, side) = (pair("desk"), pair("side"));
    let give = |gestures: &Value| {
        let found = server.as_app("GET", "/api/files/displays", &[], b"");
        let version = found.header("etag").expect("a version").to_string();
        let mut doc = told(&found);
        match gestures {
            Value::Null => {
                _ = doc["displays"][0]
                    .as_object_mut()
                    .map(|d| d.remove("gestures"))
            }
            given => doc["displays"][0]["gestures"] = given.clone(),
        }
        let done = server.as_app(
            "PUT",
            "/api/files/displays",
            &[("If-Match", &version)],
            doc.to_string().as_bytes(),
        );
        assert_eq!(done.status, 200, "{}", String::from_utf8_lossy(&done.body));
    };
    let dim = json!({ "do": "screen.brightness", "with": { "value": 40 } });
    let screen_of = |key: &str| {
        let token = format!("Bearer {key}");
        told(&server.ask("GET", "/api/screen", &[("Authorization", &token)], b""))
    };
    let post = |key: &str, path: &str, body: &Value| ask(&server, key, "POST", path, body);
    let no = (403, "not-on-it".to_string());
    assert_eq!(post(&desk, "/api/do", &dim), no);
    let before = screen_of(&desk)["version"].clone();

    give(&json!({
        "two": { "up": [dim, { "do": "deck.press", "with": { "deck": "sidegrid-1", "key": "1" } }] },
        "three": { "tap": { "screen": "mine/other" }, "left": { "keys": [
            { "title": "{media.title}", "tap": { "do": "screen.lock" } }
        ] } }
    }));
    let own = screen_of(&desk);
    let _: types::WireOwnScreen =
        serde_json::from_value(own.clone()).expect("as the schema has it");
    assert_ne!(own["version"], before);
    assert_eq!(
        own["display"]["gestures"]["three"]["tap"]["screen"],
        "mine/other"
    );
    assert_eq!(
        own["commands"]["screen.brightness"]["title"]
            .as_str()
            .map(str::is_empty),
        Some(false)
    );
    let values = own["values"].as_array().expect("values");
    assert!(values.contains(&json!("media.title")));
    assert_eq!(post(&desk, "/api/do", &dim).0, 202);
    // Just as it is written there, and what the display itself may not do it doesn't do like this either.
    let more = json!({ "do": "screen.brightness", "with": { "value": 41 } });
    assert_eq!(post(&desk, "/api/do", &more), no);
    let press = json!({ "do": "deck.press", "with": { "deck": "sidegrid-1", "key": "1" } });
    assert_eq!(post(&desk, "/api/do", &press), (403, "off".to_string()));

    let other = json!({ "screen": "mine/other" });
    assert_eq!(post(&side, "/api/do", &dim), no);
    assert_eq!(post(&side, "/api/touch", &other), no);
    assert!(screen_of(&side)["display"].get("gestures").is_none());
    // On whichever screen it shows, until they are taken away.
    assert_eq!(post(&desk, "/api/touch", &other).0, 204);
    assert_eq!(screen_of(&desk)["name"], "mine/other");
    assert_eq!(post(&desk, "/api/do", &dim).0, 202);
    give(&Value::Null);
    assert_eq!(post(&desk, "/api/do", &dim), no);
}

/// A key can show another screen first and do something after that. It is on the screen that was there when it was touched.
#[test]
fn what_follows_another_screen_on_the_same_key_is_still_done() {
    let server = Server::start("after-a-screen");
    let dim = json!({ "do": "screen.brightness", "with": { "value": 40 } });
    let mut first = screen("clock.day");
    let last = json!({ "do": "screen.brightness", "with": { "value": 42 } });
    let on = |to: &str| json!({ "screen": to });
    let unlock = json!({ "do": "screen.lock", "with": { "on": false } });
    first["pages"][0]["cards"][0]["tap"] =
        json!([on("mine/other"), unlock, dim, on("mine/third"), last]);
    // Another key of the same screen, which wasn't touched.
    let more = json!({ "do": "screen.brightness", "with": { "value": 41 } });
    first["pages"][0]["cards"][0]["hold"] = more.clone();
    put(&server, "/api/files/screens/open", &first);
    let mut other = screen("clock.day");
    other["title"] = "Other".into();
    put(&server, "/api/files/screens/other", &other);
    put(&server, "/api/files/screens/third", &other);
    let (typed, secret) = server.wait();
    let to = json!({ "title": "desk", "screen": "mine/open" });
    assert_eq!(server.let_in("displays", &typed, &to).status, 201);
    let paired = told(&server.fetch(&secret));
    let desk = paired["key"].as_str().expect("a key");
    let post = |path: &str, body: &Value| ask(&server, desk, "POST", path, body);

    assert_eq!(post("/api/touch", &on("mine/other")).0, 204);
    let no = (403, "not-on-it".to_string());
    assert_eq!(post("/api/do", &more), no, "of another key");
    assert_eq!(post("/api/do", &last), no, "not yet");
    assert_eq!(post("/api/do", &unlock).0, 202);
    assert_eq!(post("/api/do", &dim).0, 202, "that is the next");
    assert_eq!(post("/api/do", &dim), no, "once");
    assert_eq!(post("/api/touch", &on("mine/other")), no);
    assert_eq!(post("/api/touch", &on("mine/third")).0, 204);
    assert_eq!(post("/api/do", &last).0, 202, "what follows the second one");
    assert_eq!(post("/api/do", &last), no);
}

/// The app shows these with the user's sign-ins, so each that isn't meant to be there is one too many.
#[test]
fn only_an_allowed_site_on_a_screen_of_the_users_own_keeps_them_signed_in() {
    let server = Server::start("sites");
    let page = |id: &str, url: &str, keep: Value| json!({ "id": id, "widget": "sidegrid/web-page", "settings": { "url": url, "keep": keep } });
    let at = |mut card: Value, at: usize| {
        card["at"] = json!([at % 4, at / 4, 1, 1]);
        card
    };
    let good = "https://chat.example.com/rooms?a=1";
    let own = format!("http://127.0.0.1:{}/", server.port);
    // The devices at home come by this, at the same port.
    let secure = format!("https://localhost:{}/", server.port);
    let cards = [
        page("yes", good, true.into()),
        page("off", good, false.into()),
        page("other", "https://example.com/", true.into()),
        page(
            "near",
            "https://chat.example.com.evil.example/",
            true.into(),
        ),
        page("port", "https://chat.example.com:8443/", true.into()),
        page("listed", "http://nas.lan:8080/", true.into()),
        page("plain", "http://open.lan/", true.into()),
        page("ours", &own, true.into()),
    ];
    let cards: Vec<_> = cards
        .into_iter()
        .enumerate()
        .map(|(i, c)| at(c, i))
        .collect();
    let mut doc = screen("clock.day");
    doc["pages"][1]["cards"] = json!(cards);
    let pinned = |mut card: Value, edge: &str| {
        (card["edge"], card["size"]) = (edge.into(), 100.into());
        card
    };
    doc["pinned"] = json!([
        pinned(page("beside", good, true.into()), "left"),
        pinned(page("secure", &secure, true.into()), "right"),
    ]);
    // What the user chose besides. What nobody could have chosen is as if nothing was.
    let more = |card: &mut Value, more: Value| {
        let all = card["settings"].as_object_mut().expect("settings");
        all.extend(more.as_object().expect("some").clone());
    };
    more(
        &mut doc["pages"][1]["cards"][0],
        json!({ "zoom": 75, "runs": true, "sees": "iphone", "agent": "Other/1" }),
    );
    more(
        &mut doc["pages"][1]["cards"][5],
        json!({ "sees": "own", "agent": " Other/1 " }),
    );
    more(
        &mut doc["pinned"][0],
        json!({ "sees": "own", "agent": "\u{fc}nique" }),
    );
    put(&server, "/api/files/screens/desk", &doc);

    let key = server.pair("displays");
    let id = told(&server.as_app("GET", "/api/files/displays", &[], b""));
    let id = id["displays"][0]["id"].as_str().expect("an id").to_string();
    let path = format!("/api/displays/{id}/sites");
    let sites = || {
        let said = server.as_app("GET", &path, &[], b"");
        assert_eq!(said.status, 200);
        let said = told(&said);
        let _: types::WireSites =
            serde_json::from_value(said.clone()).expect("as the schema has it");
        said
    };
    assert_eq!(sites()["sites"], json!([]), "nothing was allowed yet");
    // Not for a display, not even its own, and for nobody without a key.
    assert_eq!(ask(&server, &key, "GET", &path, &Value::Null).0, 401);
    assert_eq!(server.ask("GET", &path, &[], b"").status, 401);

    let settings = json!({
        "format": 1,
        "network": { "pages": ["http://nas.lan:8080", secure] },
        "safety": { "sites": ["https://Chat.example.com", "http://nas.lan:8080", "http://open.lan", own.trim_end_matches('/'), secure.trim_end_matches('/')] }
    });
    put(&server, "/api/files/settings", &settings);
    let all = json!([
        { "page": "two", "card": "yes", "address": good, "zoom": 75.0, "runs": true, "sees": "iphone" },
        { "page": "two", "card": "listed", "address": "http://nas.lan:8080/", "agent": "Other/1" },
        { "card": "beside", "address": good },
    ]);
    let began = std::time::Instant::now();
    while sites()["sites"] != all && began.elapsed().as_secs() < 5 {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(
        sites(),
        json!({
            "screen": "mine/desk",
            "sites": all,
            "pages": ["http://nas.lan:8080"],
            // The display's page stays on these, so none is there that can't be shown.
            "allowed": ["https://Chat.example.com", "http://nas.lan:8080"],
        })
    );
    let none = server.as_app("GET", "/api/displays/none/sites", &[], b"");
    assert_eq!(none.status, 404);
}
