//! What a package can't do, however its files say it. A game's id is no secret, as that of a program on the user's list is: it is the same
//! on every PC, and a scene can do anything its user can. So only the widgets of Sidegrid and what the user made start a game, or run, stop or
//! undo a scene, or do something on the user's Twitch channel.
//! A package can have those widgets on its screens, but not choose scenes for them: the user does that in a copy. Buttons for an audience do
//! nothing at all there, and a copy of the screen has none of their settings: what they say would be somebody else's words.
//!
//! What is of a person's calls, music and stream ([`PERSONAL`]) is for no package either, and neither are the values of it: [`may_read`] says that
//! one. What is [`is_bound`] isn't even for the user's own buttons, rules and scenes.
//!
//! [`may_send`] is the one place that says so. It is asked with the name a command is declared under, never with what is written in a file:
//! when a package is read ([`of_widget`], [`of_screen`]), and once more when it is worked out what each card of a screen sends
//! (`screen/uses.rs`). A display says at each press which card it comes from, and is held to that.
use crate::known::Known;
use crate::names::Scope;
use crate::package::{embedded_catalog, embedded_known, embedded_sources};
use serde_json::{Value, json};

/// The command that starts a game.
pub const START_GAME: &str = "games.start";
/// The command that runs a scene.
pub const RUN_SCENE: &str = "scenes.run";
/// The command that ends one that runs.
pub const STOP_SCENE: &str = "scenes.stop";
/// The command that puts back what one changed.
pub const BACK_SCENE: &str = "scenes.back";

/// The command that changes Windows' wallpaper. Only a step of a scene does: a scene remembers what was there.
pub const SET_WALLPAPER: &str = "wallpaper.set";

/// The command that arranges the monitors as the user remembered them. Only a step of a scene does.
pub const ARRANGE_MONITORS: &str = "monitors.arrange";

/// Whether only a scene can do this, and no button, gesture, widget or package.
pub fn is_of_scene(command: &str) -> bool {
    command == SET_WALLPAPER || command == ARRANGE_MONITORS
}

/// The commands for sound that a scene can do by itself: what they change can be read before, so it can go back.
const SOUND: [&str; 8] = [
    "audio.level",
    "audio.mute",
    "audio.use",
    "wavelink.level",
    "wavelink.mute",
    "wavelink.input.mute",
    "wavelink.send.level",
    "wavelink.send.mute",
];

/// A channel of the sound of this PC that is no microphone.
#[derive(Clone, Copy, PartialEq)]
enum Sound {
    Output,
    Program,
}

/// Which it is, as far as its name says. Windows' own ids have braces in them, so the studio writes which row of a list it is:
/// `{audio.channels.output-….id}`. The key of a row begins with its kind, as its id does. None: it can be a microphone.
fn sound_of(channel: &str) -> Option<Sound> {
    const LISTS: [&str; 3] = ["channels.", "outputs.", "apps."];
    if channel.starts_with("output:") || channel == "{audio.id}" {
        return Some(Sound::Output);
    }
    if channel.starts_with("app:") {
        return Some(Sound::Program);
    }
    let row = channel.strip_prefix("{audio.")?.strip_suffix(".id}")?;
    let key = LISTS.iter().find_map(|list| row.strip_prefix(list))?;
    let is_key = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    match key.split_once('-')? {
        _ if !key.chars().all(is_key) => None,
        ("output", _) => Some(Sound::Output),
        ("app", _) => Some(Sound::Program),
        _ => None,
    }
}

/// Whether this channel of the sound of this PC is no microphone, as far as its name says: an output, the one that is used, or a program.
pub fn is_sound(channel: &str) -> bool {
    sound_of(channel).is_some()
}

/// Why a scene that begins by itself can't do this, and what else to do: nobody is there then. Only sound, lights and the wallpaper change, and
/// no microphone is opened. Only outputs and programs are known to be none.
pub fn not_by_itself(action: &Value) -> Option<(&'static str, &'static str)> {
    let command = action["do"].as_str().unwrap_or_default();
    let is_fit =
        SOUND.contains(&command) || command.starts_with("openrgb.") || command == SET_WALLPAPER;
    if !is_fit {
        return Some((
            "a scene that begins by itself changes only sound, lights and the wallpaper",
            "take this step away, or take \"when\" away and run the scene from a button",
        ));
    }
    let with = &action["with"];
    let channel = with["channel"].as_str().unwrap_or_default();
    let sound = sound_of(channel).filter(|_| command.starts_with("audio."));
    // Another microphone can be a live one, and one that is turned down can be so for a reason.
    if (command == "audio.use" && sound != Some(Sound::Output))
        || (command == "audio.level" && sound.is_none())
    {
        return Some((
            "a scene that begins by itself leaves microphones alone, but for muting them",
            "choose an output, or for a volume a program",
        ));
    }
    (command.ends_with(".mute") && sound.is_none() && with["on"] != true).then_some((
        "a scene that begins by itself can only mute this: it can be a microphone",
        "set \"on\" to true",
    ))
}

/// What the commands for streamers begin with: they act before the audience of the user's channel, and an action of Streamer.bot can do
/// anything that its user made it do.
const AUDIENCE: [&str; 2] = ["twitch.", "streamerbot."];

/// The widget that can keep its user signed in, and its settings for that.
const WEB_PAGE: &str = "sidegrid/web-page";
pub(crate) const KEEP: [&str; 4] = ["keep", "runs", "sees", "agent"];

/// The value that has the user's scenes.
const SCENES: &str = "scenes.list";

/// What the names begin with that say who the user speaks with, what they play or what a streamer has planned, and what can be done there. No
/// package gets them, also not when somebody types one of them in a setting of its widget.
const PERSONAL: [&str; 3] = ["discord.", "streamerbot.", BOUND];

/// Spotify's rules want its buttons and what it plays only in what is made for them: no gestures, no automations and nothing beside other
/// services. So these names are found only as `this.` in a widget whose `source` it is.
const BOUND: &str = "spotify.";

/// Whether a value or a command is only for a widget that is made for its source, by the name it is declared under.
pub fn is_bound(name: &str) -> bool {
    name.starts_with(BOUND)
}

/// Whether the source of a widget is one of those. What the user adds to a card of it, such as a touch, has no part in it.
pub(crate) fn has_bound(source: Option<&str>) -> bool {
    source.is_some_and(|source| BOUND.strip_suffix('.') == Some(source))
}

/// Whether a value or a command is of that ([`PERSONAL`]), by the name it is declared under.
pub fn is_personal(name: &str) -> bool {
    PERSONAL.iter().any(|front| name.starts_with(front))
}

/// Whether a command acts before the audience of the user's channel. Not even the widgets of Sidegrid send one on the screen of a package.
pub fn is_for_audience(command: &str) -> bool {
    AUDIENCE.iter().any(|front| command.starts_with(front))
}

/// Whether only the widgets of Sidegrid and what the user made send this command.
pub fn is_ours_only(command: &str) -> bool {
    [START_GAME, RUN_SCENE, STOP_SCENE, BACK_SCENE].contains(&command)
        || is_for_audience(command)
        || is_personal(command)
}

/// Whether something of this package may show this value.
pub(crate) fn may_read(package: &str, value: &str) -> bool {
    is_ours(package) || !is_personal(value)
}

pub(crate) fn is_ours(package: &str) -> bool {
    matches!(package, "mine" | "sidegrid")
}

/// Whether something of this package may send this command. `mine` is what the user made, and `sidegrid` what comes with it.
pub(crate) fn may_send(package: &str, command: &str) -> bool {
    is_ours(package) || !is_ours_only(command)
}

/// What `this.` stands for where an action is.
#[derive(Clone, Copy)]
enum This<'a> {
    /// The source that the widget names, if it names one.
    Of(Option<&'a str>),
    /// The widget isn't here to look at, so it can be any.
    Any,
}

/// Whose file it is, and the packages whose widgets can be looked at.
struct Whose<'a> {
    package: &'a str,
    known: &'a [&'a Known],
}

/// Takes what this package may not send out of one of its widgets, with its settings and presets. A script sends only what its widget's
/// file has.
pub(crate) fn of_widget(package: &str, widget: &mut Value) {
    if package != "sidegrid" {
        keeps_nobody(widget);
    }
    if is_ours(package) {
        return;
    }
    let source = widget["source"].as_str().map(str::to_string);
    let whose = Whose {
        package,
        known: &[],
    };
    whose.take(widget, This::Of(source.as_deref()), false);
}

/// Takes out that a web page keeps the user signed in: only the Web page widget that comes with Sidegrid does, and no copy of it.
pub(crate) fn keeps_nobody(widget: &mut Value) {
    match widget {
        Value::Array(all) => all.iter_mut().for_each(keeps_nobody),
        Value::Object(all) => {
            if all.contains_key("web") {
                all.retain(|key, _| !KEEP.contains(&key.as_str()));
            }
            all.values_mut().for_each(keeps_nobody);
        }
        _ => {}
    }
}

/// The same for one of its screens. `known`: whose widgets can be on it.
pub(crate) fn of_screen(package: &str, screen: &mut Value, known: &[&Known]) {
    if !is_ours(package) {
        Whose { package, known }.take(screen, This::Of(None), true);
    }
}

impl<'a> Whose<'a> {
    /// Whether this name comes to a command that the package may not send.
    fn is_kept_back(&self, name: &str, this: This<'_>) -> bool {
        let is_so = |source: Option<&str>| {
            let scope = Scope::new(embedded_catalog()).with_source(source);
            let found = scope.command_entry(name);
            found.is_some_and(|(_, command, _)| !may_send(self.package, command))
        };
        match this {
            This::Of(source) => is_so(source),
            This::Any => {
                let mut all = embedded_sources().iter();
                all.any(|(source, _)| is_so(Some(source.as_str())))
            }
        }
    }

    fn sends(&self, value: &Value, this: This<'_>) -> bool {
        let name = value.get("do").and_then(Value::as_str);
        name.is_some_and(|name| self.is_kept_back(name, this))
    }

    /// An action by itself. An element that sends a command has more to it, and stays without it.
    fn is_action(&self, value: &Value, this: This<'_>) -> bool {
        let keys = value.as_object().map(|own| own.keys());
        let is_alone = keys.is_some_and(|mut keys| keys.all(|key| key == "do" || key == "with"));
        is_alone && self.sends(value, this)
    }

    fn widget(&self, name: &str) -> Option<&'a Value> {
        let (of, id) = name.split_once('/')?;
        match of {
            "sidegrid" => embedded_known().widgets.get(id),
            _ => {
                let own = self.known.iter().find(|own| own.id == of)?;
                own.widgets.get(id)
            }
        }
    }

    /// The source of the widget with this name.
    fn this(&self, widget: &str) -> This<'a> {
        let found = self.widget(widget);
        found.map_or(This::Any, |widget| This::Of(widget["source"].as_str()))
    }

    /// Takes out of a card's settings what only its user chooses: the scenes and the channels of calls, which are somebody else's, and the user
    /// can have some with the same ids; all that a widget is told that acts before an audience, such as a title or a channel, which two taps
    /// would publish; and that a web page keeps its user signed in.
    fn unpick(&self, widget: &str, settings: &mut Value) {
        if widget == WEB_PAGE {
            let own = settings.as_object_mut();
            own.into_iter()
                .for_each(|own| own.retain(|id, _| !KEEP.contains(&id.as_str())));
        }
        let found = self.widget(widget);
        if found.is_some_and(acts_before_an_audience)
            && let Some(own) = settings.as_object_mut()
        {
            own.clear();
        }
        let known = found.and_then(|w| w["settings"].as_array());
        let is_theirs = |from: &str| from == SCENES || is_personal(from);
        let picked = known.into_iter().flatten();
        let picked = picked.filter(|s| s["from"].as_str().is_some_and(is_theirs));
        for id in picked.filter_map(|setting| setting["id"].as_str()) {
            settings.as_object_mut().map(|own| own.remove(id));
        }
    }

    /// `cards`: whether an object with a `widget` is a card here. In a widget's file and in a card's settings it is a name that whoever
    /// made the package chose, and says nothing.
    fn take(&self, value: &mut Value, this: This<'_>, cards: bool) {
        // What lies in a card is of its widget.
        let card = value.get("widget").and_then(Value::as_str);
        let card = card.filter(|_| cards);
        let of_card = card.map(str::to_string);
        let card = card.map(|widget| self.this(widget));
        let is_card = card.is_some();
        let this = card.unwrap_or(this);
        let sends = self.sends(value, this);
        match value {
            Value::Array(all) => {
                all.retain(|one| !self.is_action(one, this));
                all.iter_mut().for_each(|one| self.take(one, this, cards));
            }
            Value::Object(map) => {
                if let Some((name, settings)) = of_card.zip(map.get_mut("settings")) {
                    self.unpick(&name, settings);
                }
                if sends {
                    map.remove("do");
                    map.remove("with");
                }
                let had_tap = map.contains_key("tap");
                map.retain(|name, one| {
                    if self.is_action(one, this) {
                        return false;
                    }
                    let is_empty = |one: &Value| one.as_array().is_some_and(Vec::is_empty);
                    let was_empty = is_empty(one);
                    self.take(one, this, cards && !(is_card && name == "settings"));
                    was_empty || !is_empty(one)
                });
                // A button and a key have to have one, or the file is none that a copy can be made of. This opens nothing, and says so.
                if had_tap && !map.contains_key("tap") && !is_card {
                    map.insert("tap".into(), json!({ "page": "" }));
                }
            }
            _ => {}
        }
    }
}

/// Whether a widget's file sends one of [`AUDIENCE`] anywhere.
fn acts_before_an_audience(widget: &Value) -> bool {
    match widget {
        Value::Array(all) => all.iter().any(acts_before_an_audience),
        Value::Object(all) => {
            all.get("do")
                .and_then(Value::as_str)
                .is_some_and(is_for_audience)
                || all.values().any(acts_before_an_audience)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_web_page_of_sidegrid_keeps_somebody_signed_in() {
        let page = json!({ "row": [{ "web": "https://example.com", "keep": true, "sees": "set.sees", "full": true }, { "text": "a" }] });
        let left =
            json!({ "row": [{ "web": "https://example.com", "full": true }, { "text": "a" }] });
        for (package, view) in [("sidegrid", &page), ("mine", &left), ("acme.lights", &left)] {
            let mut doc = json!({ "view": page });
            of_widget(package, &mut doc);
            assert_eq!(doc["view"], *view, "{package}");
        }
    }

    #[test]
    fn nothing_of_a_package_starts_a_game_and_the_rest_stays() {
        for (source, name) in [
            (None, START_GAME),
            (Some("games"), "this.start"),
            (Some("games"), START_GAME),
            (None, RUN_SCENE),
            (None, BACK_SCENE),
            (Some("scenes"), "this.run"),
            (None, "discord.mute"),
            (None, "streamerbot.run"),
            (None, "twitch.ad"),
            (Some("discord"), "this.leave"),
            (Some("spotify"), "this.next"),
        ] {
            let start = json!({ "do": name, "with": { "game": "steam-10" } });
            let mut doc = json!({
                "tap": start, "hold": [{ "page": "a" }, start], "none": [],
                "view": { "row": [
                    { "button": "Lights", "tap": start }, { "toggle": "a", "do": name, "with": { "game": "{item.id}" } },
                    { "keys": [{ "title": "One", "tap": { "do": "timer.stop" } }] }
                ] },
                "settings": [{ "type": "action", "default": [start] }],
                "presets": [{ "id": "a", "settings": { "go": start, "n": 1 } }]
            });
            let nothing = json!({ "page": "" });
            let mut left = json!({
                "tap": nothing,
                "hold": [{ "page": "a" }], "none": [],
                "view": { "row": [
                    { "button": "Lights", "tap": nothing }, { "toggle": "a" },
                    { "keys": [{ "title": "One", "tap": { "do": "timer.stop" } }] }
                ] },
                "settings": [{ "type": "action" }],
                "presets": [{ "id": "a", "settings": { "n": 1 } }]
            });
            if let Some(source) = source {
                doc["source"] = source.into();
                left["source"] = source.into();
            }
            let was = doc.clone();
            of_widget("mine", &mut doc);
            assert_eq!(doc, was);
            of_widget("acme.lights", &mut doc);
            assert_eq!(doc, left, "{name}");
        }
        // A field may be called `widget`, and that makes no card of what it lies in.
        let row = json!({ "widget": "sidegrid/clock", "act": { "do": "this.start" } });
        let mut named =
            json!({ "source": "games", "settings": [{ "type": "list", "default": [row] }] });
        of_widget("acme.lights", &mut named);
        let left = json!({ "source": "games", "settings": [{ "type": "list", "default": [{ "widget": "sidegrid/clock" }] }] });
        assert_eq!(named, left);
        // The same words are another command for another widget.
        let mut timer =
            json!({ "source": "timer", "tap": { "do": "this.start", "with": { "minutes": 5 } } });
        let was = timer.clone();
        of_widget("acme.lights", &mut timer);
        assert_eq!(timer, was);
    }

    #[test]
    fn a_screen_of_a_package_brings_no_choice_of_scenes_or_channels() {
        let mut screen = json!({ "pages": [{ "cards": [
            { "widget": "sidegrid/scenes", "settings": { "scenes": ["night"], "columns": 2 } },
            { "widget": "sidegrid/value", "tap": { "do": "scenes.stop", "with": { "scene": "night" } } },
            { "widget": "sidegrid/voice-channels", "settings": { "channels": ["10"], "people": false } },
            { "widget": "sidegrid/twitch-buttons", "settings": { "ads": true, "length": 180, "plans": [{ "title": "Mine" }], "friends": [{ "channel": "x" }] } },
            { "widget": "sidegrid/streamer-bot", "settings": { "actions": ["47da7c2c-1b7e-4ee7-9bbf-306bf18ff1b8"], "columns": 2 } }
        ] }] });
        let was = screen.clone();
        of_screen("mine", &mut screen, &[]);
        assert_eq!(screen, was);
        of_screen("shared.desk", &mut screen, &[]);
        let left = json!({ "pages": [{ "cards": [
            { "widget": "sidegrid/scenes", "settings": { "columns": 2 } }, { "widget": "sidegrid/value" },
            { "widget": "sidegrid/voice-channels", "settings": { "people": false } },
            { "widget": "sidegrid/twitch-buttons", "settings": {} }, { "widget": "sidegrid/streamer-bot", "settings": {} }
        ] }] });
        assert_eq!(screen, left);
    }

    #[test]
    fn a_screen_of_a_package_keeps_nobody_signed_in() {
        let page = |settings: Value| {
            let card = json!({ "widget": WEB_PAGE, "settings": settings });
            let other = json!({ "widget": "acme.lights/one", "settings": { "keep": true } });
            json!({ "pages": [{ "cards": [card, other] }], "pinned": [card, { "rail": [card, other] }] })
        };
        let url = "https://example.com";
        let was = page(
            json!({ "url": url, "keep": true, "runs": true, "sees": "own", "agent": "Other/1" }),
        );
        for (package, left) in [
            ("mine", was.clone()),
            ("acme.desk", page(json!({ "url": url }))),
        ] {
            let mut screen = was.clone();
            of_screen(package, &mut screen, &[]);
            assert_eq!(screen, left, "{package}");
        }
    }

    #[test]
    fn a_card_on_the_screen_of_a_package_has_the_words_of_its_widget() {
        let start = |name: &str| json!({ "do": name });
        let mut screen = json!({ "pages": [{ "cards": [
            { "widget": "acme.gone/one", "tap": start("this.start") }, { "widget": "sidegrid/clock", "hold": start(START_GAME) },
            { "widget": "acme.gone/one", "settings": { "widget": "sidegrid/clock", "rows": [{ "widget": "sidegrid/clock", "act": start("this.start") }] } }
        ] }], "pinned": [{ "rail": [{ "icon": "play", "tap": start(START_GAME) }, { "tap": start("timer.stop") }] }] });
        of_screen("acme.desk", &mut screen, &[]);
        let left = json!({ "pages": [{ "cards": [{ "widget": "acme.gone/one" }, { "widget": "sidegrid/clock" },
            { "widget": "acme.gone/one", "settings": { "widget": "sidegrid/clock", "rows": [{ "widget": "sidegrid/clock" }] } }] }],
            "pinned": [{ "rail": [{ "icon": "play", "tap": { "page": "" } }, { "tap": start("timer.stop") }] }] });
        assert_eq!(screen, left);
    }

    /// The studio reads the same (itself.ts).
    #[test]
    fn what_a_scene_does_by_itself_opens_no_microphone_and_needs_nobody() {
        let all = include_str!("../../../tests/cases/by-itself.json");
        let all: Value = serde_json::from_str(all).expect("a table");
        for (key, may) in [("may", true), ("not", false)] {
            for action in all[key].as_array().expect("a list") {
                assert_eq!(not_by_itself(action).is_none(), may, "{action}");
            }
        }
    }
}
