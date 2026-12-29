//! What a package may do, when it does it with something of another package. Nothing of that may be missing from what the user is asked.
use serde_json::{Value, json};
use sidegrid_formats::{Access, Helper, Kind, Known, Setup, check_with, create, names};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn scratch(name: &str) -> Scratch {
    let root = std::env::temp_dir().join(format!("sidegrid-asks-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("made");
    Scratch(root)
}

fn setup() -> Setup {
    Setup::new(Helper::new("", "", [""; 0])).answers(false)
}

fn change(file: &Path, change: impl FnOnce(&mut Value)) {
    let mut doc = serde_json::from_slice(&fs::read(file).expect("read")).expect("JSON");
    change(&mut doc);
    fs::write(file, doc.to_string()).expect("written");
}

/// A package with a plugin that has something private and a command, and a widget that takes whatever a card gives it.
fn other(root: &Path) -> PathBuf {
    let folder = create(Kind::Plugin, "acme.nas", root).expect("a package");
    change(&folder.join("plugin/plugin.json"), |doc| {
        doc["values"]["diary"] = json!({ "label": "Diary", "type": "text", "private": true });
        doc["commands"] = json!({ "restart": {
            "title": "Restart", "connection": "main", "send": { "method": "POST", "path": "api/restart" }
        } });
    });
    let widget = json!({
        "format": 1, "title": "Any", "icon": "cpu",
        "settings": [
            { "type": "value", "id": "shown", "title": "Shown", "default": "cpu.load" },
            { "type": "text", "id": "text", "title": "Text", "default": "" },
            { "type": "text", "id": "agent", "title": "Agent", "default": "" },
            { "type": "picture", "id": "photo", "title": "Photo" },
            { "type": "action", "id": "go", "title": "Go", "default": { "page": "main" } },
            { "type": "list", "id": "keys", "title": "Keys", "default": [],
              "fields": [{ "type": "action", "id": "do", "title": "Does" }] }
        ],
        "view": { "col": [
            { "number": "{set.shown}" }, { "button": "{set.text}", "tap": "set.go" },
            { "repeat": "set.keys", "as": { "button": "x", "tap": "item.do" } }
        ] }
    });
    let own = json!({
        "format": 1, "title": "Own", "icon": "cpu",
        "view": { "col": [{ "text": "{this.diary}" }, { "button": "x", "tap": { "do": "this.restart" } }] }
    });
    for (id, widget) in [("any", widget), ("own", own)] {
        let folder = folder.join("widgets").join(id);
        fs::create_dir_all(&folder).expect("made");
        fs::write(folder.join("widget.json"), widget.to_string()).expect("written");
    }
    folder
}

/// What the user is asked about a screen with this card.
fn asked(folder: &Path, given: &[Known], card: &Value, more: &Value) -> Vec<Access> {
    change(&folder.join("screens/desk/screen.json"), |doc| {
        let mut card = card.clone();
        (card["id"], card["at"]) = ("a".into(), json!([0, 0, 2, 2]));
        doc["pages"][0]["cards"] = json!([card]);
        for key in ["background", "island", "pinned"] {
            doc[key] = more[key].clone();
        }
        let doc = doc.as_object_mut().expect("a screen");
        doc.retain(|_, value| !value.is_null());
    });
    let report = check_with(folder, &[], given, &setup());
    assert_eq!(report.errors(), 0, "{card}: {}", report.to_text());
    report.access
}

#[test]
fn a_screen_hides_nothing_behind_the_widget_of_another_package() {
    let scratch = scratch("behind");
    let given = Known::load(&other(&scratch.0));
    let folder = create(Kind::Screen, "acme.desk", &scratch.0).expect("a package");
    change(&folder.join("sidegrid.json"), |doc| {
        doc["needs"] = json!({ "packages": { "acme.nas": "0.1.0" } });
    });
    let stream = json!({ "do": "obs.stream" });
    let any = |key: &str, value: Value| json!({ "widget": "acme.nas/any", key: value });
    let set = |key: &str, value: Value| any("settings", json!({ key: value }));
    let none = json!({});
    let cases = [
        (any("tap", stream.clone()), "use:obs.stream"),
        // What it hands to a command is read for that.
        (
            any(
                "tap",
                json!({ "do": "obs.scene", "with": { "scene": "{calendar.next}" } }),
            ),
            "private:calendar.next",
        ),
        (
            any("tap", json!({ "do": "pkg.acme.nas.*.restart" })),
            "use:pkg.acme.nas.restart",
        ),
        (
            any("hold", json!([{ "page": "main" }, stream])),
            "use:obs.stream",
        ),
        (
            any("tap", json!({ "keys": [{ "title": "x", "tap": stream }] })),
            "use:obs.stream",
        ),
        (set("go", stream.clone()), "use:obs.stream"),
        (set("keys", json!([{ "do": stream }])), "use:obs.stream"),
        (
            set("shown", "calendar.next".into()),
            "private:calendar.next",
        ),
        (
            set("shown", "pkg.acme.nas.*.diary".into()),
            "private:pkg.acme.nas.diary",
        ),
        // It is text now, and with the next version of the widget it can be the name of a value.
        (set("text", "calendar.next".into()), "private:calendar.next"),
        (
            set("text", "{calendar.next}".into()),
            "private:calendar.next",
        ),
        (
            set("photo", "https://a.example/x.png".into()),
            "pictures:a.example",
        ),
        (
            any("values", json!({ "calendar.next": { "label": "x" } })),
            "private:calendar.next",
        ),
        // What the widget does by itself, there and here.
        (
            json!({ "widget": "acme.nas/own" }),
            "private:pkg.acme.nas.diary",
        ),
        (
            json!({ "widget": "acme.nas/own" }),
            "use:pkg.acme.nas.restart",
        ),
        (
            json!({ "widget": "sidegrid/agents" }),
            "private:agents.sessions",
        ),
        (json!({ "widget": "sidegrid/deck" }), "use:deck.press"),
        // Switched off, and the user can switch it on.
        (
            json!({ "widget": "acme.nas/own", "off": true }),
            "use:pkg.acme.nas.restart",
        ),
    ];
    for (card, want) in cases {
        // Also when nobody has the other package: then only what the card itself says can be told.
        let is_told_alone = card["widget"] == "acme.nas/any"
            && !want.contains("pictures")
            && !want.contains("pkg.");
        let alone: &[Known] = &[];
        for given in [&given[..], alone]
            .iter()
            .take(1 + usize::from(is_told_alone))
        {
            let all = asked(&folder, given, &card, &none);
            let has = all.iter().any(|a| a.id == want);
            assert!(has, "{card} with {}: {all:?}", given.len());
        }
    }

    // Outside its cards.
    let clock = json!({ "widget": "sidegrid/cpu" });
    let picture = |name: &str| json!({ "background": { "picture": name } });
    for (more, want) in [
        (picture("{calendar.next}.png"), "private:calendar.next"),
        (
            json!({ "island": { "idle": ["values"], "values": [{ "value": "pkg.acme.nas.*.diary" }] } }),
            "private:pkg.acme.nas.diary",
        ),
        (
            json!({ "pinned": [{ "id": "p", "edge": "top", "size": 40, "widget": "acme.nas/any", "tap": stream }] }),
            "use:obs.stream",
        ),
        (
            json!({ "pinned": [{ "id": "p", "edge": "top", "size": 40,
                "rail": [{ "id": "r", "widget": "acme.nas/own" }] }] }),
            "use:pkg.acme.nas.restart",
        ),
    ] {
        let all = asked(&folder, &given, &clock, &more);
        assert!(all.iter().any(|a| a.id == want), "{more}: {all:?}");
    }
    // A plain one has nothing of this.
    let plain = asked(&folder, &given, &any("title", "x".into()), &none);
    let ids: Vec<_> = plain.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["package:acme.nas"]);
}

#[test]
fn a_screen_of_a_package_shows_the_call_and_hands_it_to_nobody() {
    let scratch = scratch("call");
    let folder = create(Kind::Screen, "acme.desk", &scratch.0).expect("a package");
    let call = json!({ "widget": "sidegrid/call" });
    let all = asked(&folder, &[], &call, &json!({}));
    assert!(
        all.iter().any(|a| a.id == "private:discord.people"),
        "{all:?}"
    );
    // Buttons that act before an audience do nothing there.
    let twitch = json!({ "widget": "sidegrid/twitch-buttons" });
    let all = asked(&folder, &[], &twitch, &json!({}));
    assert!(!format!("{all:?}").contains("twitch.clip"), "{all:?}");
    let give = json!({ "do": "obs.scene", "with": { "scene": "{discord.channel}" } });
    let button = json!([{ "title": "x", "do": give }]);
    let rail = json!([{ "id": "p", "edge": "top", "size": 40, "rail": [{ "id": "r", "title": "x", "icon": "play", "tap": give }] }]);
    for (key, value) in [
        ("tap", give.clone()),
        ("hold", give.clone()),
        ("swipe", json!({ "left": give })),
        ("pinned", rail),
        ("settings", json!({ "buttons": button })),
    ] {
        change(&folder.join("screens/desk/screen.json"), |doc| {
            let is_pinned = key == "pinned";
            doc.as_object_mut().map(|doc| doc.remove("pinned"));
            let mut card = call.clone();
            if key == "settings" {
                card["widget"] = "sidegrid/buttons".into();
            }
            (card["id"], card["at"]) = ("a".into(), json!([0, 0, 2, 2]));
            let to = if is_pinned { &mut *doc } else { &mut card };
            to[key] = value;
            doc["pages"][0]["cards"] = json!([card]);
        });
        let said = check_with(&folder, &[], &[], &setup()).to_text();
        assert!(said.contains("no package gets it"), "{key}: {said}");
    }
}

#[test]
fn a_widget_says_which_screens_of_others_it_opens() {
    let scratch = scratch("opens");
    let folder = create(Kind::Widget, "acme.key", &scratch.0).expect("a package");
    let file = folder.join("widgets/key/widget.json");
    change(&file, |doc| {
        doc["settings"] =
            json!([{ "type": "text", "id": "to", "title": "To", "default": "mine/desk" }]);
        doc["view"] = json!({ "col": [
            { "button": "a", "tap": { "screen": "{set.to}" } }, { "button": "b", "tap": { "screen": "acme.nas/desk" } }
        ] });
    });
    let report = check_with(&folder, &[], &[], &setup());
    assert_eq!(report.errors(), 0, "{}", report.to_text());
    let ids: Vec<_> = report.access.iter().map(|a| a.id.as_str()).collect();
    // The second is what it is set to, and the user can type another.
    let want = [
        "screen:acme.nas/desk",
        "screen:mine/desk",
        "typed:screen:key/to",
    ];
    assert_eq!(ids, want);

    // A package that takes too long is refused, and has no list that somebody could take for all of it.
    let slow = check_with(&folder, &[], &[], &setup().within(Duration::ZERO));
    assert!(slow.errors() == 1 && slow.access.is_empty());
}

#[test]
fn no_package_is_called_like_what_is_sidegrids() {
    assert!(names::is_package("acme.nas") && names::is_package("json.acme"));
    for name in [
        "installed.json",
        "changing.json",
        "acme.sidegrid",
        ".sidegrid",
        "a..json",
        "acme.con",
        "acme",
        "acme.a.b",
    ] {
        assert!(!names::is_package(name), "{name}");
        let scratch = scratch("names");
        let folder = scratch.0.join(name);
        fs::create_dir_all(&folder).expect("made");
        let doc = json!({ "format": 1, "title": "A", "version": "1.0.0", "author": "a", "license": "MIT" });
        fs::write(folder.join("sidegrid.json"), doc.to_string()).expect("written");
        assert!(
            check_with(&folder, &[], &[], &setup()).errors() > 0,
            "{name}"
        );
    }
    for name in [
        "Sidegrid",
        "SIDE GRID",
        "s\u{456}degr\u{456}d",
        "SideGr1d",
        "S\u{ed}degrid",
        "Side\u{200b}grid",
        "The Sidegrid Team",
        "\u{ff33}idegrid",
        "Themely",
        "theme1y",
        "Thernely AS",
        "\u{422}hemely",
    ] {
        assert!(names::is_ours(name), "{name}");
    }
    for name in [
        "F3NN3X",
        "Acme",
        "Side Projects",
        "Grid & Co",
        "Themes by Ly",
    ] {
        assert!(!names::is_ours(name), "{name}");
    }
}

/// What a widget is told by a way round is in its own list, which is all the user is asked for on a screen of their own.
#[test]
fn a_widget_hides_nothing_in_its_memory_or_in_a_scale() {
    let scratch = scratch("round");
    let folder = other(&scratch.0);
    let ids = || {
        let report = check_with(&folder, &[], &[], &setup());
        assert_eq!(report.errors(), 0, "{}", report.to_text());
        let ids = report.access.into_iter().map(|a| a.id);
        ids.collect::<Vec<_>>()
    };
    assert!(!ids().contains(&"private:calendar.next".into()));
    let widget = json!({
        "format": 1, "title": "Memory", "icon": "cpu", "my": { "shown": "cpu.load" },
        "view": { "col": [
            { "number": "{my.shown}" }, { "button": "x", "tap": { "remember": { "shown": "calendar.next" } } }
        ] }
    });
    let own = folder.join("widgets/own/widget.json");
    fs::write(&own, widget.to_string()).expect("written");
    assert!(
        ids().contains(&"private:calendar.next".into()),
        "{:?}",
        ids()
    );

    change(&folder.join("plugin/plugin.json"), |doc| {
        doc["values"]["used"] =
            json!({ "label": "Used", "type": "number", "min": 0, "max": "agents.claude.today" });
    });
    let widget = json!({
        "format": 1, "title": "Scale", "icon": "cpu", "view": { "gauge": "this.used" }
    });
    fs::write(&own, widget.to_string()).expect("written");
    assert!(
        ids().contains(&"private:agents.claude.today".into()),
        "{:?}",
        ids()
    );
}

#[test]
fn a_theme_with_something_that_moves_says_so() {
    let scratch = scratch("moves");
    let folder = create(Kind::Theme, "acme.dusk", &scratch.0).expect("a package");
    let theme = folder.join("themes/dusk");
    let moves = || {
        let report = check_with(&folder, &[], &[], &setup());
        assert_eq!(report.errors(), 0, "{}", report.to_text());
        let says = report.to_text().contains("may contain flashing");
        assert_eq!(says, report.moves);
        report.moves
    };
    assert!(!moves(), "nothing in it moves");
    let effects = |all: Value| {
        change(&theme.join("theme.json"), |doc| {
            doc["effects"] = all.clone();
        })
    };
    effects(json!({ "scanlines": { "strength": 0.2 }, "vignette": {}, "grain": {}, "own": [] }));
    assert!(!moves(), "all of these lie still");
    effects(json!({ "glitch": { "every": 30 } }));
    assert!(moves(), "an effect that moves");
    effects(json!({ "flicker": {} }));
    assert!(moves(), "another one");
    effects(json!({}));
    assert!(!moves(), "no effect any more");
    let pulse = |on: Value| {
        change(&theme.join("theme.json"), |doc| {
            doc["elements"]["lamp"]["pulse"] = on.clone();
        })
    };
    pulse(json!(["ok", "danger"]));
    assert!(moves(), "a lamp that pulses when all is well");
    pulse(json!(["warning", "danger"]));
    assert!(!moves(), "a lamp that calls when something is wrong");
    fs::create_dir_all(theme.join("drawings")).expect("a folder");
    let drawing = r#"<svg viewBox="0 0 9 9"><circle data-loop="pulse 2" cx="4" cy="4" r="3" fill="lit"/></svg>"#;
    fs::write(theme.join("drawings/art-clear.svg"), drawing).expect("a drawing");
    assert!(moves(), "a loop");
    let classics = include_str!("../../../builtin/themes/classic/drawings/art-clear.svg");
    let doc = include_str!("../../../builtin/themes/classic/theme.json");
    let own = fs::read(theme.join("theme.json")).expect("a theme");
    fs::write(theme.join("theme.json"), doc).expect("a theme");
    fs::write(theme.join("drawings/art-clear.svg"), classics).expect("a drawing");
    assert!(!moves(), "the one that every theme has when it brings none");
    change(&theme.join("theme.json"), |doc| {
        doc["background"] = json!({ "drawing": "art-clear" });
    });
    assert!(moves(), "the same one as the background");
    fs::write(theme.join("theme.json"), own).expect("a theme");
    // How many seconds one is ahead is a number in its bounds, and nothing else.
    for (loops, fits) in [
        ("blink 2.4 0.6", true),
        ("fall 40", true),
        ("blink 2.4 -1", false),
        ("blink 2.4 601", false),
        ("blink 2.4 x", false),
        ("blink 2.4 1 1", false),
    ] {
        let drawing = drawing.replace("pulse 2", loops);
        fs::write(theme.join("drawings/art-clear.svg"), drawing).expect("a drawing");
        let report = check_with(&folder, &[], &[], &setup());
        assert_eq!(report.errors() == 0, fits, "{loops}: {}", report.to_text());
    }
}
