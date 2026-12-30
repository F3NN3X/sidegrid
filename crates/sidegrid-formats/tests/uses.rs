//! What a screen uses: that is all a display that shows it is told and may do.
use serde_json::{Value, json};
use sidegrid_formats::screen::{Shown, screen, shown};
use sidegrid_formats::used::Given;
use sidegrid_formats::{Place, check_document};
use std::path::Path;

fn of(cards: Value, more: Value) -> Shown {
    let mut doc = json!({
        "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 4 },
        "theme": "sidegrid/classic", "pages": [{ "id": "one", "title": "One", "cards": cards }]
    });
    for (key, value) in more.as_object().into_iter().flatten() {
        doc[key] = value.clone();
    }
    shown(Path::new("no such folder"), doc)
}

fn card(widget: &str, settings: Value) -> Value {
    json!({ "id": "a", "widget": widget, "at": [0, 0, 1, 1], "settings": settings })
}

fn values(shown: &Shown) -> Vec<&str> {
    shown.uses.values.iter().map(String::as_str).collect()
}

#[test]
fn a_card_uses_what_it_was_given_and_not_what_it_could_be() {
    let one = of(
        json!([card("sidegrid/value", json!({ "value": "gpu.temp" }))]),
        json!({}),
    );
    assert_eq!(values(&one), ["gpu.temp"]);
    assert!(!one.uses.private && one.uses.commands.is_empty());
    assert!(one.widgets.contains_key("sidegrid/value") && one.themes.len() == 1);

    let private = of(
        json!([card("sidegrid/value", json!({ "value": "calendar.next" }))]),
        json!({}),
    );
    assert_eq!(
        (values(&private), private.uses.private),
        (vec!["calendar.next"], true)
    );
    let island = of(json!([]), json!({ "island": { "idle": ["time", "next"] } }));
    assert_eq!(
        (values(&island), island.uses.private),
        (vec!["calendar.next", "calendar.next.at"], true)
    );

    // Without the value that a card waits for, its display could never show it.
    let mut waits = card("sidegrid/clock", json!({}));
    waits["when"] = json!({ "value": "game.running", "is": true });
    let waits = of(json!([waits]), json!({}));
    assert!(values(&waits).contains(&"game.running"));

    // One of a list by its key is read from the list, and the end of a scale that is a value comes with it.
    let row = of(
        json!([card(
            "sidegrid/value",
            json!({ "value": "audio.channels.main.level" })
        )]),
        json!({}),
    );
    assert_eq!(values(&row), ["audio.channels"]);
    let fps = of(
        json!([card("sidegrid/value", json!({ "value": "game.fps" }))]),
        json!({}),
    );
    assert!(values(&fps).contains(&"display.hz"), "{:?}", values(&fps));
}

#[test]
fn a_card_with_a_place_reads_that_place_and_no_other() {
    let of_place = |more: Value| {
        let mut card = card("sidegrid/forecast", json!({}));
        for (key, value) in more.as_object().into_iter().flatten() {
            card[key] = value.clone();
        }
        of(json!([card]), json!({}))
    };
    let home = of_place(json!({}));
    assert!(values(&home).contains(&"weather.zone"));
    let cabin = of_place(json!({ "connection": "cabin" }));
    let all = values(&cabin);
    assert!(all.contains(&"weather.cabin.zone"), "{all:?}");
    let weather = all.iter().filter(|name| name.starts_with("weather."));
    assert!(
        weather
            .clone()
            .all(|name| name.starts_with("weather.cabin."))
    );
    assert_eq!(
        weather.count(),
        values(&home)
            .iter()
            .filter(|name| name.starts_with("weather."))
            .count()
    );
    // What can't be a place is none, and not the general one.
    let none = of_place(json!({ "connection": "A cabin" }));
    assert!(
        !values(&none)
            .iter()
            .any(|name| name.starts_with("weather."))
    );
}

#[test]
fn a_choice_that_names_a_value_is_read() {
    let playing = |colors: &str| {
        let settings = json!({ "colors": colors });
        of(json!([card("sidegrid/now-playing", settings)]), json!({}))
    };
    assert!(values(&playing("media.tint")).contains(&"media.tint"));
    assert!(!values(&playing("none")).contains(&"media.tint"));
}

#[test]
fn what_a_switch_shows_is_read_only_when_it_is_on() {
    let day = |settings: Value| of(json!([card("sidegrid/day", settings)]), json!({}));
    assert!(values(&day(json!({ "weather": true }))).contains(&"weather.hours"));
    assert!(!values(&day(json!({}))).contains(&"weather.hours"));
}

#[test]
fn a_touch_sends_only_what_is_written_there() {
    let key = |key: &str| json!({ "title": key, "icon": "", "do": { "do": "deck.press", "with": { "key": key } } });
    let keys = of(
        json!([card(
            "sidegrid/buttons",
            json!({ "buttons": [key("4"), { "title": "", "icon": "", "do": { "screen": "mine/other" } }] })
        )]),
        json!({}),
    );
    let sent = &keys.uses.commands;
    assert_eq!((sent.len(), sent[0].command.as_str()), (1, "deck.press"));
    assert_eq!(sent[0].with["key"], Given::This("4".into()));
    assert!(keys.uses.screens.contains("mine/other"));

    let faders = of(json!([card("sidegrid/mix", json!({}))]), json!({}));
    let fader = &faders.uses.commands[0];
    assert_eq!(fader.command, "wavelink.level");
    assert!(fader.with.values().all(|given| *given == Given::Any));
}

#[test]
fn what_is_off_and_what_only_the_server_reads_is_not_in_it() {
    let mut off = card("sidegrid/value", json!({ "value": "calendar.next" }));
    off["off"] = true.into();
    let screen = of(
        json!([off]),
        json!({
            "background": { "picture": "files/desk.webp" },
            "rules": [{ "id": "r", "when": "calendar.next", "page": "one" }],
            "island": {
                "idle": ["values"], "values": [{ "value": "mem.load" }],
                "rules": [{ "id": "i", "title": "I", "when": "media.playing", "show": "{media.title}", "tap": { "do": "media.next" } }]
            }
        }),
    );
    assert_eq!(values(&screen), ["mem.load"]);
    assert!(!screen.uses.private && screen.uses.files.contains("files/desk.webp"));
    assert_eq!(screen.uses.commands[0].command, "media.next");
}

/// Every built-in widget shows something, and none asks for everything. A web page shows only the address somebody typed, which nobody is asked for.
/// Good test, it found this: a widget no longer said that it reads the clock.
#[test]
fn the_built_in_widgets_and_the_starter_say_what_they_read() {
    let starter =
        screen(Path::new("no such folder"), "sidegrid/starter").expect("it comes with it");
    assert!(starter.uses.values.contains("cpu.load"));
    assert!(screen(Path::new("no such folder"), "mine/../x").is_none());
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../builtin/widgets");
    for widget in std::fs::read_dir(folder).expect("the widgets").flatten() {
        let id = widget.file_name().to_string_lossy().to_string();
        let settings = match id.as_str() {
            "picture" => json!({ "picture": "https://example.com/a.png" }),
            _ => json!({}),
        };
        let found = of(
            json!([card(&format!("sidegrid/{id}"), settings)]),
            json!({}),
        );
        let names = values(&found);
        let uses = &found.uses;
        let shows = !(names.is_empty() && uses.commands.is_empty() && uses.pictures.is_empty());
        assert!(shows || id == "web-page", "{id}");
        assert!(!names.contains(&"*"), "{id}: {names:?}");
    }
}

/// `web/engine/values/names.test.ts` reads the same cases, and gets no more than these values for them.
#[test]
fn a_row_that_a_setting_finds_uses_what_the_page_reads() {
    let shared: Value =
        serde_json::from_str(include_str!("../../../tests/cases/names.json")).expect("the cases");
    let root = std::env::temp_dir().join(format!("sidegrid-names-{}", std::process::id()));
    let folder = root.join("mine/widgets/names");
    std::fs::create_dir_all(&folder).expect("a folder");
    let strings = |all: &Value| -> Vec<String> {
        let all = all.as_array().into_iter().flatten();
        all.filter_map(Value::as_str).map(str::to_string).collect()
    };
    for case in shared["cases"].as_array().expect("cases") {
        let widget = json!({
            "format": 1, "title": "Names", "icon": "cpu", "settings": shared["settings"],
            "view": { "col": [{ "number": case["name"] }, { "text": "{set.drive} {set.same} {set.own.x.name}" }] }
        });
        std::fs::write(folder.join("widget.json"), widget.to_string()).expect("a file");
        let wrong = check_document(&root, Place::Widget("names"), &widget);
        assert!(wrong.is_empty(), "{wrong:#?}");
        let cards = json!([card("mine/names", case["chosen"].clone())]);
        let doc = json!({
            "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 4 },
            "theme": "sidegrid/classic", "pages": [{ "id": "one", "title": "One", "cards": cards }]
        });
        let found = shown(&root, doc);
        let mut wanted = strings(&shared["uses"]);
        wanted.extend(strings(&case["uses"]));
        wanted.sort();
        assert_eq!(values(&found), wanted, "{}", case["about"]);
    }
    // Which row Auto is shows only while it runs, so a command with it may name any.
    let widget = json!({
        "format": 1, "title": "Names", "icon": "cpu", "settings": shared["settings"],
        "view": { "button": "Go", "tap": { "do": "deck.press", "with": { "deck": "{set.drive}", "key": "4" } } }
    });
    std::fs::write(folder.join("widget.json"), widget.to_string()).expect("a file");
    let doc = json!({
        "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 4 },
        "theme": "sidegrid/classic", "pages": [{ "id": "one", "title": "One", "cards": [card("mine/names", json!({}))] }]
    });
    let found = shown(&root, doc);
    let with = &found.uses.commands[0].with;
    assert_eq!(
        (&with["deck"], &with["key"]),
        (&Given::Any, &Given::This("4".into()))
    );
    std::fs::remove_dir_all(root).expect("it goes");
}
