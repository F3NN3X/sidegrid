//! What a display may see and do: what the screen it shows names, and what the user has several fingers do on it. Nothing else. It is
//! worked out when these are read, and every request and every message is held against it.
use crate::http::scenes::{BACK, RUN, STOP};
use crate::programs::START;
use crate::values::about::{fits, named};
use crate::values::known::row_of;
use crate::values::pattern::Pattern;
use serde_json::{Map, Value};
use sidegrid_formats::foreign::{is_for_audience, is_ours_only};
use sidegrid_formats::screen::{Shown, Uses};
use sidegrid_formats::used::{Follow, Given, Next, Sent};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// The lists of which a display is told only the rows that its cards name: what a scene does and why it failed is only for who can run it, and
/// so is what a streamer has planned.
const ROWS: [&str; 2] = ["scenes.list", "streamerbot.actions"];

#[derive(Debug, Default, Clone)]
pub struct May {
    names: HashSet<String>,
    /// The rows it is told of, for each of [`ROWS`] where that isn't all of them.
    rows: BTreeMap<&'static str, BTreeSet<String>>,
    /// Names with a `*` for a part that is only known while it runs.
    open: Vec<String>,
    commands: Vec<Sent>,
    screens: BTreeSet<String>,
    follows: Vec<Follow>,
    files: BTreeSet<String>,
    pictures: BTreeSet<String>,
    fonts: BTreeSet<String>,
    themes: BTreeSet<String>,
    widgets: BTreeSet<String>,
    /// Of another PC that edits: what is drawn with, all of it. Nothing else that is asked for here is for it.
    is_editor: bool,
}

impl May {
    /// `changes` is what the user changed in the themes the screen wears, by their names: that can name a font of the library.
    pub fn of(shown: &Shown, changes: &Map<String, Value>) -> Self {
        let uses = &shown.uses;
        let mut fonts = uses.fonts.clone();
        changes.values().for_each(|one| changed(one, &mut fonts));
        let (open, names): (Vec<_>, Vec<_>) =
            uses.values.iter().cloned().partition(|n| n.contains('*'));
        Self {
            names: names.into_iter().collect(),
            rows: rows_of(uses),
            open,
            commands: uses.commands.clone(),
            screens: uses.screens.clone(),
            follows: uses.follows.clone(),
            files: uses.files.clone(),
            pictures: uses.pictures.clone(),
            fonts: fonts.iter().map(|font| font.to_lowercase()).collect(),
            themes: shown.themes.keys().cloned().collect(),
            widgets: shown.widgets.keys().cloned().collect(),
            is_editor: false,
        }
    }

    /// What this allows and what that allows.
    pub fn and(&self, other: &Self) -> Self {
        let mut all = self.clone();
        let own = other.clone();
        let rows = |list: &&'static str| {
            let both = match (self.value(list), other.value(list)) {
                (true, true) => self.rows(list).zip(other.rows(list)).map(|(a, b)| a | b),
                (true, false) => self.rows(list).cloned(),
                _ => other.rows(list).cloned(),
            };
            Some((*list, both?))
        };
        all.rows = ROWS.iter().filter_map(rows).collect();
        all.names.extend(own.names);
        all.open.extend(own.open);
        all.commands.extend(own.commands);
        all.screens.extend(own.screens);
        all.follows.extend(own.follows);
        all.files.extend(own.files);
        all.pictures.extend(own.pictures);
        all.fonts.extend(own.fonts);
        all.themes.extend(own.themes);
        all.widgets.extend(own.widgets);
        all.is_editor |= own.is_editor;
        all
    }

    /// What another PC that edits may see of this: every theme, widget, font and file of the library.
    pub fn of_editor() -> Self {
        let is_editor = true;
        Self {
            is_editor,
            ..Self::default()
        }
    }

    pub fn value(&self, name: &str) -> bool {
        self.names.contains(name) || self.open.iter().any(|open| fits(open, name))
    }

    /// The rows of a list it is told of, by their keys. None: all there are.
    pub fn rows(&self, list: &str) -> Option<&BTreeSet<String>> {
        self.rows.get(list)
    }

    /// Whether it may know how a source is doing. A plugin's says what the user calls a server, so it has to show a value of it.
    pub fn source(&self, id: &str) -> bool {
        // One of a plugin, or a place of the weather: its title is the user's own.
        let is_of = |name: &String| {
            let mut parts = name.splitn(3, '.');
            let place = parts.next().zip(parts.next());
            named(name).is_some_and(|n| fits(n.source, id))
                || place.is_some_and(|(source, own)| fits(&format!("{source}.{own}"), id))
        };
        !id.contains('.') || self.names.iter().chain(&self.open).any(is_of)
    }

    /// Whether these can be asked for. Every name below one only when the screen has it like that.
    pub fn ask(&self, pattern: &Pattern) -> bool {
        match pattern {
            Pattern::All => false,
            Pattern::Below(below) => self.open.iter().any(|open| {
                let whole = open.strip_suffix('*');
                whole == Some(below.as_str())
            }),
            Pattern::Name(name) => {
                self.value(name) || row_of(name).is_some_and(|(list, ..)| self.value(list))
            }
        }
    }

    /// The values, as a page can ask for them.
    pub fn values(&self) -> Vec<String> {
        let mut all: Vec<_> = self.names.iter().chain(&self.open).cloned().collect();
        all.sort();
        all
    }

    /// Whether the screen sends this command with this. `card` and `is_only`: as `is_sent` has them.
    pub fn command(
        &self,
        command: &str,
        with: &Map<String, Value>,
        card: Option<&str>,
        is_only: impl Fn(&str) -> bool,
    ) -> bool {
        is_sent(&self.commands, (command, with, card), is_only)
    }

    /// What the keys that do this do after it.
    pub fn rests(&self, is_it: impl Fn(&Next) -> bool) -> Vec<Vec<Next>> {
        let own = self.follows.iter().filter(|follow| is_it(&follow.after));
        own.map(|follow| follow.then.clone()).collect()
    }

    /// The names of the commands it can send. A connection that isn't named is a `*`.
    pub fn commands(&self) -> BTreeSet<&str> {
        self.commands.iter().map(|sent| &*sent.command).collect()
    }

    /// Whether a touch on the screen shows this other one.
    pub fn screen(&self, name: &str) -> bool {
        self.screens.contains(name)
    }

    /// A file beside the screen.
    pub fn file(&self, name: &str) -> bool {
        self.files.contains(&format!("files/{name}"))
    }

    /// A file of the user's library: a picture by its name, or a font by the name it has without its ending.
    pub fn library(&self, name: &str) -> bool {
        let font = name.rsplit_once('.').filter(|(_, end)| *end == "woff2");
        self.is_editor
            || self.files.contains(&format!("mine/{name}"))
            || font.is_some_and(|(font, _)| self.font(font))
    }

    /// A font of the library, by the name it has without its ending.
    pub fn font(&self, name: &str) -> bool {
        self.is_editor || self.fonts.contains(&name.to_lowercase())
    }

    /// A picture from the internet, by its address just as it is written.
    pub fn picture(&self, address: &str) -> bool {
        self.pictures.contains(address)
    }

    pub fn theme(&self, name: &str) -> bool {
        self.is_editor || self.themes.contains(name)
    }

    pub fn widget(&self, name: &str) -> bool {
        self.is_editor || self.widgets.contains(name)
    }
}

/// The rows of [`ROWS`] that a screen shows. A list isn't in it when that is all there are.
fn rows_of(uses: &Uses) -> BTreeMap<&'static str, BTreeSet<String>> {
    let of = |list: &&'static str| {
        let own = uses.rows.iter().filter(|(of, _)| of == list);
        let own: BTreeSet<_> = own.map(|(_, key)| key.clone()).collect();
        let is_all = uses.wholes.contains(*list) || own.contains("*");
        (!is_all).then_some((*list, own))
    };
    ROWS.iter().filter_map(of).collect()
}

/// Whether one of these is this command with this. What it leaves open can be anything, but not which of several connections it is for: the
/// page doesn't send it then, except from a row, which is of one of them. `is_only`: whether no other connection could be meant by a name
/// with a `*` for it. `card` is the card it comes from, as the page says it: what starts a game, runs a scene or mutes a call is held to what that card sends, or a
/// button of a package beside a wall of games would do what the wall may.
pub fn is_sent(
    all: &[Sent],
    (command, with, card): (&str, &Map<String, Value>, Option<&str>),
    is_only: impl Fn(&str) -> bool,
) -> bool {
    all.iter().any(|sent| {
        if is_ours_only(command) && sent.card.is_some() && sent.card.as_deref() != card {
            return false;
        }
        let is_open = named(&sent.command).is_some_and(|name| name.connection == "*");
        if is_open && !sent.of_row && fits(&sent.command, command) && !is_only(command) {
            return false;
        }
        let is_it = |(key, given): (&String, &Given)| match (given, with.get(key)) {
            (_, None) => false,
            // A program or a scene runs, and an audience is told something, only when the screen itself says which or what: not a row, a
            // value or a script. A game can be the one of a
            // row, as on a wall of them, but nothing of a package has one here: see `foreign` in sidegrid-formats.
            (Given::Any, Some(_)) => {
                ![START, RUN, STOP, BACK].contains(&command) && !is_for_audience(command)
            }
            (Given::This(wanted), Some(value)) => same(wanted, value),
        };
        fits(&sent.command, command) && sent.with.len() == with.len() && sent.with.iter().all(is_it)
    })
}

/// The fonts of the library that are named anywhere in what was changed in a theme. One of the theme's own has no `mine/` in front.
fn changed(value: &Value, found: &mut BTreeSet<String>) {
    let all = value["font"].as_str().into_iter();
    let parts = value["styles"]
        .as_object()
        .into_iter()
        .flat_map(|all| all.values());
    let parts = parts.filter_map(|style| style["text"]["font"].as_str()?.strip_prefix("mine/"));
    found.extend(all.chain(parts).map(str::to_string));
}

/// The same value, also when a number is written as text or the other way round.
fn same(wanted: &Value, given: &Value) -> bool {
    let plain = |value: &Value| match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    match (wanted.as_f64(), given.as_f64()) {
        (Some(wanted), Some(given)) => wanted == given,
        _ => plain(wanted) == plain(given),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::Path;

    fn may(value: &str) -> May {
        let doc = json!({
            "theme": "sidegrid/classic",
            "background": { "picture": "files/desk.webp" },
            "font": "Barlow",
            "pages": [{ "id": "one", "cards": [
                { "id": "a", "widget": "sidegrid/value", "at": [0, 0, 1, 1], "settings": { "value": value },
                  "tap": { "do": "timer.start", "with": { "minutes": 5 } }, "hold": { "screen": "mine/other" } }
            ] }]
        });
        let shown = sidegrid_formats::screen::shown(Path::new("no such folder"), doc);
        let changes = json!({ "sidegrid/classic": { "font": "Lato" } });
        May::of(&shown, changes.as_object().expect("changes"))
    }

    #[test]
    fn a_widget_that_repeats_what_was_picked_runs_those_scenes_and_no_other() {
        let doc = json!({ "theme": "sidegrid/classic", "pages": [{ "id": "one", "cards": [
            { "id": "a", "widget": "sidegrid/scenes", "at": [0, 0, 1, 1], "settings": { "scenes": ["night", "day"] } }
        ] }] });
        let shown = sidegrid_formats::screen::shown(Path::new("no such folder"), doc);
        let may = May::of(&shown, &Map::new());
        let runs = |scene: &str| {
            let with = json!({ "scene": scene });
            may.command(RUN, with.as_object().expect("an object"), Some("a"), |_| {
                true
            })
        };
        assert!(runs("night") && runs("day") && !runs("other"));
    }

    /// Its rules want no gestures and no automations, and nothing of it beside other services.
    #[test]
    fn what_spotify_plays_is_only_for_its_own_widget() {
        let next = json!({ "do": "spotify.next" });
        let own = json!({ "do": "this.next" });
        let music = |more: Value| {
            let mut card =
                json!({ "id": "m", "widget": "sidegrid/music-spotify", "at": [0, 0, 1, 1] });
            let more = more.as_object().cloned().unwrap_or_default();
            card.as_object_mut().expect("a card").extend(more);
            card
        };
        let may = |cards: Value| {
            let doc =
                json!({ "theme": "sidegrid/classic", "pages": [{ "id": "one", "cards": cards }] });
            let shown = sidegrid_formats::screen::shown(Path::new("no such folder"), doc);
            May::of(&shown, &Map::new())
        };
        let sends = |may: &May, command: &str, card: &str| {
            let with = Map::new();
            may.command(command, &with, Some(card), |_| true)
        };
        let theirs = may(json!([
            { "id": "a", "widget": "sidegrid/value", "at": [0, 0, 1, 1], "settings": { "value": "spotify.title" }, "tap": next },
            { "id": "b", "widget": "sidegrid/buttons", "at": [1, 0, 1, 1], "swipe": { "left": next },
              "settings": { "buttons": [{ "title": "Next", "act": next }] } }
        ]));
        assert!(!theirs.value("spotify.title"));
        assert!(!sends(&theirs, "spotify.next", "a") && !sends(&theirs, "spotify.next", "b"));
        let both = may(
            json!([music(json!({})), { "id": "a", "widget": "sidegrid/clock", "at": [1, 0, 1, 1], "tap": next }]),
        );
        assert!(both.value("spotify.title") && sends(&both, "spotify.next", "m"));
        assert!(!sends(&both, "spotify.next", "a"));
        // What is written on the card itself adds nothing. The widget has no way to turn it off with one word, so that one tells.
        let off = json!({ "do": "this.shuffle", "with": { "on": false } });
        let held = may(json!([music(
            json!({ "hold": off, "swipe": { "left": own } })
        )]));
        let with = json!({ "on": false });
        let with = with.as_object().expect("an object");
        assert!(!held.command("spotify.shuffle", with, Some("m"), |_| true));
        // The other one reads the lists that somebody opens, and nothing that only the first one sends.
        let lists =
            may(json!([{ "id": "l", "widget": "sidegrid/playlists-spotify", "at": [0, 0, 1, 1] }]));
        for name in ["lists.all-2.rows", "songs.liked.rows", "songs.ab1-3.title"] {
            assert!(lists.value(&format!("spotify.{name}")), "{name}");
            assert!(!both.value(&format!("spotify.{name}")), "{name}");
        }
        let with = json!({ "from": "ab1", "song": "3" });
        let with = with.as_object().expect("an object");
        assert!(lists.command("spotify.start", with, Some("l"), |_| true));
        assert!(
            !sends(&lists, "spotify.like", "l")
                && !both.command("spotify.start", with, Some("m"), |_| true)
        );
    }

    /// What one card allows.
    fn of_card(widget: &str, settings: &Value) -> May {
        let doc = json!({ "theme": "sidegrid/classic", "pages": [{ "id": "one", "cards": [
            { "id": "a", "widget": widget, "at": [0, 0, 1, 1], "settings": settings }
        ] }] });
        let shown = sidegrid_formats::screen::shown(Path::new("no such folder"), doc);
        May::of(&shown, &Map::new())
    }

    fn sends(may: &May, command: &str, with: &Value) -> bool {
        let with = with.as_object().expect("an object");
        may.command(command, with, Some("a"), |_| true)
    }

    #[test]
    fn a_card_with_nothing_chosen_allows_nothing() {
        let too_many: Vec<_> = (100..200).map(|id| id.to_string()).collect();
        for settings in [
            json!({ "channels": [] }),
            json!({}),
            json!({ "channels": [""] }),
            json!({ "channels": null }),
            json!({ "channels": too_many }),
        ] {
            let may = of_card("sidegrid/voice-channels", &settings);
            for command in ["discord.join", "discord.move"] {
                let is_sent = sends(&may, command, &json!({ "channel": "30" }));
                assert!(!is_sent, "{command} {settings}");
            }
            for value in ["discord.room.30.people", "discord.room.30.name"] {
                assert!(!may.value(value), "{value} {settings}");
            }
            assert!(!may.value("discord.channels") && !may.value("discord.unlisted"));
            assert!(may.value("discord.in-call"));
        }
        for settings in [json!({ "scenes": [] }), json!({})] {
            let may = of_card("sidegrid/scenes", &settings);
            assert!(!sends(&may, "scenes.run", &json!({ "scene": "night" })));
        }
        let one = of_card("sidegrid/scenes", &json!({ "scenes": ["night"] }));
        assert!(sends(&one, "scenes.run", &json!({ "scene": "night" })));
    }

    #[test]
    fn a_display_reads_and_joins_only_the_channels_that_were_chosen() {
        let may = of_card(
            "sidegrid/voice-channels",
            &json!({ "channels": ["10", "20"] }),
        );
        let joins =
            |command: &str, channel: &str| sends(&may, command, &json!({ "channel": channel }));
        assert!(joins("discord.join", "10") && joins("discord.move", "20"));
        assert!(!joins("discord.join", "30") && !joins("discord.move", "30"));
        assert!(may.value("discord.room.10.people") && may.value("discord.room.20.name"));
        assert!(!may.value("discord.room.30.people") && !may.value("discord.channels"));
    }

    /// `web/engine/values/names.test.ts` reads the same words: a page asks for these names.
    #[test]
    fn a_widget_that_repeats_what_was_picked_reads_the_names_that_a_page_asks_for() {
        let shared = include_str!("../../../../tests/cases/parts.json");
        let shared: Value = serde_json::from_str(shared).expect("the cases");
        let root = std::env::temp_dir().join(format!("sidegrid-parts-{}", std::process::id()));
        let widget = json!({ "format": 1, "title": "One", "settings": [
            { "id": "rooms", "type": "choice", "title": "Rooms", "from": "discord.channels", "many": true, "default": [] }
        ], "view": { "repeat": "set.rooms", "as": { "number": "discord.room.{item}.people" } } });
        let folder = root.join("mine/widgets/one");
        std::fs::create_dir_all(&folder).expect("a folder");
        std::fs::write(folder.join("widget.json"), widget.to_string()).expect("written");
        for case in shared["cases"].as_array().expect("cases") {
            let doc = json!({ "theme": "sidegrid/classic", "pages": [{ "id": "one", "cards": [
                { "id": "a", "widget": "mine/one", "at": [0, 0, 1, 1], "settings": { "rooms": [case["word"]] } }
            ] }] });
            let may = May::of(&sidegrid_formats::screen::shown(&root, doc), &Map::new());
            let part = case["part"].as_str().expect("a part");
            let name = format!("discord.room.{part}.people");
            assert_eq!(may.value(&name), !part.is_empty(), "{case}");
            assert!(!may.value("discord.room.other.people"), "{case}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_screen_with_nothing_private_shows_only_what_it_names() {
        let may = may("cpu.load");
        let ask = |name: &str| may.ask(&Pattern::read(name).expect("a name"));
        assert!(ask("cpu.load"));
        for name in [
            "cpu.temp",
            "calendar.next",
            "*",
            "cpu.*",
            "sensors.*",
            "alerts",
        ] {
            assert!(!ask(name), "{name}");
        }
        assert!(!may.value("calendar.next"));
    }

    #[test]
    fn a_screen_that_names_something_private_shows_that_one() {
        let may = may("calendar.next");
        assert!(may.value("calendar.next"));
        assert!(!may.value("calendar.next.at") && !may.value("calendar.events"));
    }

    /// Only what is written in a widget's file opens a microphone: not what a setting, a row or the memory makes of a name.
    #[test]
    fn a_microphone_is_only_for_a_file_that_says_so_itself() {
        const MIC: &str = "audio.microphone.input-a";
        let root = std::env::temp_dir().join(format!("sidegrid-may-{}", std::process::id()));
        let may = |name: &str, more: Value| {
            let mut widget = json!({ "format": 1, "title": "One", "settings": [
                { "id": "kind", "type": "text", "title": "Kind", "default": "microphone" },
                { "id": "id", "type": "text", "title": "Id", "default": "input-a" },
                { "id": "value", "type": "value", "title": "Value", "default": MIC }
            ], "my": { "of": MIC }, "view": { "repeat": "audio.inputs", "as": { "spectrum": name } } });
            let source = more.get("source").cloned();
            widget
                .as_object_mut()
                .expect("one")
                .extend(source.map(|s| ("source".into(), s)));
            let folder = root.join("mine/widgets/one");
            std::fs::create_dir_all(&folder).expect("a folder");
            std::fs::write(folder.join("widget.json"), widget.to_string()).expect("written");
            let mut doc = json!({ "theme": "sidegrid/classic", "pages": [{ "id": "one", "cards": [
                { "id": "a", "widget": "mine/one", "at": [0, 0, 1, 1] }
            ] }] });
            doc.as_object_mut()
                .expect("one")
                .extend(more.get("island").map(|i| ("island".into(), i.clone())));
            May::of(&sidegrid_formats::screen::shown(&root, doc), &Map::new())
        };
        for name in [
            "audio.microphone.{item.id}",
            "audio.microphone.{set.id}",
            MIC,
        ] {
            assert!(may(name, json!({})).value(MIC), "{name}");
        }
        for name in [
            "audio.{set.kind}.{item.id}",
            "audio.{set.kind}.input-a",
            "audio.{item.name}.{item.id}",
            "{set.value}",
            "{my.of}",
        ] {
            let may = may(name, json!({}));
            assert!(!may.value(MIC), "{name}: {:?}", may.values());
            assert!(!may.ask(&Pattern::read(MIC).expect("a name")), "{name}");
        }
        assert!(!may("this.microphone.{item.id}", json!({ "source": "audio" })).value(MIC));
        assert!(!may("this.microphone.input-a", json!({ "source": "audio" })).value(MIC));
        // Nor the island, which is there on every page.
        let island = json!({ "idle": ["values"], "values": [{ "value": MIC }], "rules": [
            { "id": "a", "when": "timer.running", "show": format!("{{{MIC}}}"), "open": { "spectrum": MIC } }
        ] });
        assert!(!may("audio.spectrum", json!({ "island": island })).value(MIC));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn it_knows_the_title_of_no_place_but_its_own() {
        let may = may("weather.oslo.temp");
        assert!(may.source("weather") && may.source("weather.oslo"));
        assert!(!may.source("weather.home") && !may.source("ping.oslo"));
    }

    #[test]
    fn a_card_for_one_program_steers_only_that_one() {
        for (chosen, steered) in [
            ("obs", &["obs"][..]),
            ("meld", &["meld"]),
            ("auto", &["obs", "meld"]),
        ] {
            let doc = json!({ "theme": "sidegrid/classic", "pages": [{ "id": "one", "cards": [
                { "id": "a", "widget": "sidegrid/stream", "at": [0, 0, 1, 1], "settings": { "program": chosen } }
            ] }] });
            let shown = sidegrid_formats::screen::shown(Path::new("no such folder"), doc);
            let may = May::of(&shown, &Map::new());
            for program in ["obs", "meld"] {
                let with = json!({ "program": program });
                let is_sent =
                    may.command("onair.stream", with.as_object().expect("one"), None, |_| {
                        true
                    });
                assert_eq!(is_sent, steered.contains(&program), "{chosen}: {program}");
            }
        }
    }

    #[test]
    fn it_does_only_what_a_touch_on_it_does() {
        let may = may("cpu.load");
        let with = |with: Value| with.as_object().cloned().expect("an object");
        let any = |_: &str| true;
        assert!(may.command("timer.start", &with(json!({ "minutes": 5 })), None, any));
        for (command, given) in [
            ("timer.start", json!({ "minutes": 6 })),
            ("timer.start", json!({})),
            ("timer.start", json!({ "minutes": 5, "more": 1 })),
            ("timer.stop", json!({})),
        ] {
            assert!(!may.command(command, &with(given), None, any), "{command}");
        }
        assert!(may.screen("mine/other") && !may.screen("mine/third"));
        assert!(may.file("desk.webp") && !may.file("other.webp"));
        assert!(may.library("Lato.woff2") && may.library("Barlow.woff2"));
        assert!(!may.library("Barlow.exe"));
        assert!(may.theme("sidegrid/classic") && !may.theme("mine/blue"));
    }
    #[test]
    fn a_command_for_any_connection_goes_to_the_only_one() {
        let sent = |of_row| Sent {
            command: "pkg.acme.nas.*.restart".into(),
            with: Default::default(),
            card: None,
            of_row,
        };
        let sends = |of_row, is_only: bool| {
            let commands = vec![sent(of_row)];
            let may = May {
                commands,
                ..May::default()
            };
            may.command("pkg.acme.nas.cellar.restart", &Map::new(), None, |_| {
                is_only
            })
        };
        assert!(sends(false, true) && !sends(false, false));
        assert!(sends(true, false), "each row is of one of them");
    }
}
