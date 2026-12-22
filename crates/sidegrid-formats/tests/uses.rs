//! What a screen uses: that is all a display that shows it is told and may do.
use serde_json::{Value, json};
use sidegrid_formats::screen::{Shown, screen, shown};
use sidegrid_formats::used::Given;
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

/// Every built-in widget shows something, and none asks for everything.
#[test]
fn the_built_in_widgets_and_the_starter_say_what_they_read() {
    let starter =
        screen(Path::new("no such folder"), "sidegrid/starter").expect("it comes with it");
    assert!(starter.uses.values.contains("cpu.load"));
    assert!(screen(Path::new("no such folder"), "mine/../x").is_none());
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../builtin/widgets");
    for widget in std::fs::read_dir(folder).expect("the widgets").flatten() {
        let id = widget.file_name().to_string_lossy().to_string();
        let found = of(
            json!([card(&format!("sidegrid/{id}"), json!({}))]),
            json!({}),
        );
        let names = values(&found);
        assert!(!names.is_empty() || !found.uses.commands.is_empty(), "{id}");
        assert!(!names.contains(&"*"), "{id}: {names:?}");
    }
}
