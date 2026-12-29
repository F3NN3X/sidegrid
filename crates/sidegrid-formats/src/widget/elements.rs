//! Elements: each kind of element holds a name, and the name has to be of a kind the element can show.
use super::Check;
use super::info::{Info, Kind};
use super::resolve::Frame;
use crate::bundle;
use crate::explain::join;
use crate::finding::Rule;
use crate::foreign;
use crate::levels;
use crate::limit::is_over;
use crate::names::{Slot, slots};
use serde_json::{Map, Value};
use std::sync::OnceLock;

type Object = Map<String, Value>;

/// The first word of each kind of element, as the schema has them.
fn elements() -> &'static [String] {
    static WORDS: OnceLock<Vec<String>> = OnceLock::new();
    WORDS.get_or_init(|| {
        let kinds = bundle::at("/$defs/Element/oneOf").and_then(Value::as_array);
        kinds
            .into_iter()
            .flatten()
            .filter_map(|k| bundle::at(k.get("$ref")?.as_str()?.trim_start_matches('#')))
            .filter_map(|def| def.get("required")?.get(0)?.as_str().map(str::to_string))
            .collect()
    })
}
/// Elements whose first word is the name of a value.
const NAMED: [&str; 21] = [
    "number", "stat", "lamp", "gauge", "bar", "meter", "spectrum", "chart", "heat", "share",
    "swatch", "repeat", "table", "timeline", "clock", "compass", "image", "video", "art", "fader",
    "toggle",
];
pub(super) const LISTS: [&str; 6] = ["repeat", "table", "timeline", "chart", "heat", "share"];
const TIMES: [Kind; 1] = [Kind::Time];
const NUMBERS: [Kind; 1] = [Kind::Number];

impl Check<'_> {
    pub(super) fn element(&mut self, element: &Value, at: &str) {
        let Some(object) = element.as_object().filter(|_| !is_over()) else {
            return;
        };
        let Some(kind) = elements()
            .iter()
            .map(String::as_str)
            .find(|k| object.contains_key(*k))
        else {
            return;
        };
        if kind == "piece" {
            // In a widget of the user's own it was filled in before this.
            self.sink.error(
                Rule::Inside,
                &join(at, "piece"),
                "a shared part can only be in a widget of your own",
                "put what is in it here instead",
            );
            return;
        }
        for key in ["col", "row"] {
            for (i, child) in object
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .enumerate()
            {
                self.element(child, &format!("{}[{i}]", join(at, key)));
            }
        }
        self.holds(kind, object, at);
        self.templates(
            object,
            &["note", "label", "icon", "letters", "zone", "well"],
            at,
        );
        if object.contains_key("zone") {
            self.zone(object, &join(at, "zone"));
        }
        for (i, text) in object
            .get("names")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .enumerate()
        {
            self.template(text, &format!("{}[{i}]", join(at, "names")));
        }
        let is_sound = matches!(kind, "meter" | "spectrum");
        if is_sound {
            self.sound(kind, object, at);
        }
        for key in ["min", "max"].iter().filter(|_| !is_sound) {
            if let Some(bound) = object.get(*key) {
                self.bound(bound, &join(at, key));
            }
        }
        if let Some(levels) = object.get("levels") {
            let here = join(at, "levels");
            levels::check(levels, &here, self.sink);
            for key in ["lit", "warning", "danger"].iter().filter(|_| !is_sound) {
                if let Some(name) = levels.get(key).and_then(Value::as_str) {
                    self.number_name(name, &join(&here, key));
                }
            }
        }
        if kind == "heat" {
            let words = words_of("/$defs/Heat/properties/ramp/anyOf/0/enum");
            self.word_or_name(object, "ramp", &words, "is a word for its colours", at);
        }
        for key in ["minutes", "change", "above", "step", "fullMinutes", "zoom"] {
            if let Some(Value::String(name)) = object.get(key) {
                self.number_name(name, &join(at, key));
            }
        }
        if kind == "web" {
            let bool = [Kind::Bool];
            self.of_kind(object, "full", &bool, "switches true or false", kind, at);
            for key in ["keep", "runs"] {
                self.of_kind(object, key, &bool, "switches true or false", kind, at);
            }
            for key in ["sees", "agent"] {
                let text = [Kind::Text, Kind::Word];
                self.of_kind(object, key, &text, "is a text", kind, at);
            }
            for key in foreign::KEEP {
                if object.contains_key(key) && !self.keeps {
                    self.sink.error(
                        Rule::Inside,
                        &join(at, key),
                        "only Sidegrid's own Web page widget can use Sidegrid's own browser",
                        format!("remove \"{key}\", or put a Web page widget on the screen instead"),
                    );
                }
            }
        }
        let lines = object.get("lines").and_then(Value::as_array);
        for (i, line) in lines.into_iter().flatten().enumerate() {
            if let Some(name) = line.get("at").and_then(Value::as_str) {
                self.number_name(name, &format!("{}[{i}].at", join(at, "lines")));
            }
        }
        if let Some(condition) = object.get("if") {
            self.condition(condition, &join(at, "if"));
        }
        if matches!(kind, "bar" | "fader" | "toggle") {
            self.sends(object, at);
        }
        if !LISTS.contains(&kind) {
            self.state(object, at);
        }
        if kind != "table" {
            // A button for the audience of a stream that the card has switched off isn't one that a display may press. Others are told
            // of all the same: who installs a package is to know what it can do once it is switched on.
            let is_off = object.get("if").is_some_and(|c| self.is_switched_off(c));
            let is_left = |action: &Value| {
                let command = action["do"].as_str().unwrap_or_default();
                is_off && foreign::is_for_audience(command)
            };
            for key in ["tap", "hold"] {
                if let Some(action) = object.get(key).filter(|action| !is_left(action)) {
                    self.action(action, &join(at, key));
                }
            }
        }
        self.swipe(element, at);
        self.box_things(kind, object, at);
        // The number of one of the theme's colors is picked in a setting. A reading is never one.
        let picked = object
            .get("tint")
            .and_then(Value::as_str)
            .is_some_and(|name| self.is_setting(name));
        let colors: &[Kind] = if picked {
            &[Kind::Color, Kind::Number]
        } else {
            &[Kind::Color]
        };
        self.of_kind(
            object,
            "tint",
            colors,
            "tints with a color",
            if kind == "text" { "text" } else { "tile" },
            at,
        );
        if matches!(kind, "col" | "row") {
            let boxes = ["tile", "plain"];
            self.word_or_name(object, "box", &boxes, "is a word for a surface", at);
            self.tile_look(object, at);
        }
        if kind == "repeat" {
            for key in ["wide", "gap"] {
                if let Some(name) = object.get(key).and_then(Value::as_str) {
                    self.number_name(name, &join(at, key));
                }
            }
        }
        if kind == "bar"
            && let Some(name) = object.get("blocks").and_then(Value::as_str)
        {
            self.number_name(name, &join(at, "blocks"));
        }
        if kind == "fader" {
            self.fader_look(object, at);
        }
        if let Some(backdrop) = object.get("backdrop") {
            self.backdrop(backdrop, &join(at, "backdrop"));
        }
        self.identity(object, at);
    }

    /// An icon whose name a value gives. Whether a text is one is only seen when it is there, as on the picture.
    fn icon_named(&mut self, text: &str, at: &str) {
        let name = match slots(text).as_deref() {
            Ok([Slot::Value { name, format: None }]) if text == format!("{{{name}}}") => {
                name.clone()
            }
            _ => return self.template(text, at),
        };
        let Some(info) = self.name(&name, at) else {
            return;
        };
        let icons = bundle::at("/$defs/IconName/enum").and_then(Value::as_array);
        let is_icon = |word: &&String| icons.is_some_and(|all| all.iter().any(|i| i == *word));
        let wrong = info.words.iter().find(|word| !is_icon(word));
        let problem = match info.kind {
            Kind::Text | Kind::Id | Kind::Any => return,
            Kind::Word => match wrong {
                Some(word) => {
                    format!("no icon matches \"{word}\", a possible value of \"{name}\"")
                }
                None => return,
            },
            kind => format!("expected an icon name for \"{name}\", got {}", kind.word()),
        };
        let fix = "have it give the name of an icon, or use a symbol with \"if\" for each";
        self.sink.warning(Rule::Visible, at, problem, fix);
    }

    /// What the one thing the element is about has to be.
    fn holds(&mut self, kind: &str, object: &Object, at: &str) {
        let here = join(at, kind);
        let text = object.get(kind).and_then(Value::as_str);
        let named = text.filter(|_| NAMED.contains(&kind));
        let info = named.and_then(|n| self.name(n, &here)).zip(named);
        let wants = |wanted: &[Kind], phrase: &str, s: &mut Self| {
            if let Some((i, n)) = &info {
                s.require(i, wanted, phrase, kind, n, &here);
            }
        };
        match kind {
            "heading" | "text" | "button" | "web" => {
                if let Some(text) = text {
                    self.template(text, &here);
                    if kind == "web" {
                        self.web(text, &here);
                    }
                }
                self.of_kind(
                    object,
                    "blink",
                    &[Kind::Bool],
                    "switches true or false",
                    kind,
                    at,
                );
            }
            "symbol" => {
                if let Some(text) = text.filter(|t| t.contains('{')) {
                    self.icon_named(text, &here);
                }
                self.of_kind(
                    object,
                    "spin",
                    &[Kind::Number, Kind::Bool],
                    "turns by a number or a switch",
                    kind,
                    at,
                );
                self.fills(object, at);
            }
            "image" => {
                wants(&[Kind::Picture], "shows a picture", self);
                self.of_kind(
                    object,
                    "spin",
                    &[Kind::Number, Kind::Bool],
                    "turns by a number or a switch",
                    kind,
                    at,
                );
            }
            "lamp" => {
                let picture = [Kind::Picture];
                self.of_kind(object, "picture", &picture, "shows a picture", kind, at);
            }
            "gauge" | "bar" => {
                wants(&NUMBERS, "shows a number", self);
                if let Some((i, n)) = &info {
                    let one = [(i.clone(), n.to_string())];
                    self.needs_top(object, &one, kind, &here);
                }
            }
            "fader" => wants(&NUMBERS, "moves a number", self),
            "toggle" => wants(&[Kind::Bool], "switches true or false", self),
            "meter" => wants(&[Kind::Meter], "shows a meter", self),
            "spectrum" => wants(&[Kind::Series], "shows a series", self),
            "video" => {
                wants(
                    &[Kind::Video, Kind::Picture],
                    "plays a video or shows a picture",
                    self,
                );
                self.of_kind(
                    object,
                    "still",
                    &[Kind::Picture],
                    "shows a picture",
                    kind,
                    at,
                );
            }
            "compass" => wants(&NUMBERS, "shows degrees", self),
            "sunpath" => {
                self.sun(kind, object, at);
                let words = [Kind::Text, Kind::Word];
                self.of_kind(object, "stays", &words, "is up or down", kind, at);
            }
            "clock" => {
                wants(&TIMES, "shows a time", self);
                let bool = [Kind::Bool];
                self.of_kind(
                    object,
                    "showSeconds",
                    &bool,
                    "switches true or false",
                    kind,
                    at,
                );
            }
            "number" if object.contains_key("change") || object.contains_key("above") => {
                if let Some((info, name)) = &info {
                    let key =
                        ["above", "change"].map(|key| object.contains_key(key).then_some(key));
                    let key = key.into_iter().flatten().next().unwrap_or_default();
                    let what = format!("a number with \"{key}\"");
                    self.keeps(info, &what, name, &here);
                }
            }
            "trend" | "blocks" => {
                self.history(kind, object, &here);
                let bool = [Kind::Bool];
                self.of_kind(object, "mirror", &bool, "switches true or false", kind, at);
            }
            "rings" | "range" => {
                self.several_numbers(kind, object, at);
                if let Some(name) = object.get("mark").and_then(Value::as_str) {
                    self.number_name(name, &join(at, "mark"));
                }
                let when = object.get("when").and_then(Value::as_array);
                for (i, one) in when.into_iter().flatten().enumerate() {
                    if !one.is_boolean() {
                        self.condition(one, &format!("{}[{i}]", join(at, "when")));
                    }
                }
                if let Some(middle) = object.get("middle") {
                    self.element(middle, &join(at, "middle"));
                }
            }
            "repeat" | "table" | "timeline" | "chart" | "heat" | "share" => {
                if let Some((list, n)) = &info
                    && self.require(list, &[Kind::List], "goes over a list", kind, n, &here)
                {
                    self.list(kind, object, list, at);
                }
            }
            "draw" => self.draw(object, at),
            _ => {}
        }
    }

    /// How a meter or a spectrum follows the sound: numbers, a switch and a word, each of which can be a setting too.
    fn sound(&mut self, kind: &str, object: &Object, at: &str) {
        for key in [
            "min", "max", "bands", "tilt", "rise", "fall", "gain", "wide",
        ] {
            if let Some(name) = object.get(key).and_then(Value::as_str) {
                self.number_name(name, &join(at, key));
            }
        }
        for key in ["warning", "danger"] {
            let level = object.get("levels").and_then(|levels| levels.get(key));
            if let Some(name) = level.and_then(Value::as_str) {
                self.number_name(name, &join(&join(at, "levels"), key));
            }
        }
        // With a switch the marks of a spectrum stay a second, or there are none.
        let lingers = [Kind::Number, Kind::Bool];
        let wanted = &lingers[..if kind == "spectrum" { 2 } else { 1 }];
        self.of_kind(object, "linger", wanted, "is a number", kind, at);
        if let Some(look) = object.get("look").and_then(Value::as_object) {
            let here = join(at, "look");
            if kind == "meter" {
                self.meter_look(look, &here);
            } else {
                self.sound_look(look, &here);
            }
        }
        let bool = [Kind::Bool];
        for key in ["axis", "boost"] {
            self.of_kind(object, key, &bool, "switches true or false", kind, at);
        }
        let of_words = [
            (
                "response",
                words_of("/$defs/Meter/properties/response/anyOf/0/enum"),
                "is a word for how it follows the sound",
            ),
            (
                "curve",
                words_of("/$defs/Meter/properties/curve/anyOf/0/enum"),
                "is a word for how its dB are spread",
            ),
        ];
        for (key, words, what) in of_words {
            self.word_or_name(object, key, &words, what, at);
        }
        let numbers = ["min", "max"].map(|key| object.get(key).and_then(Value::as_f64));
        if let [Some(min), Some(max)] = numbers
            && max - min < 6.0
        {
            self.sink.error(
                Rule::Meaning,
                &join(at, "max"),
                format!("invalid scale. Maximum {max} dB must exceed minimum {min} dB"),
                "leave at least 6 dB between them",
            );
        }
    }

    /// How a spectrum is drawn: words and numbers, each of which can be a setting too.
    fn sound_look(&mut self, look: &Object, at: &str) {
        for key in ["opacity", "rest", "fade"] {
            if let Some(name) = look.get(key).and_then(Value::as_str) {
                self.number_name(name, &join(at, key));
            }
        }
        let bool = [Kind::Bool];
        self.of_kind(
            look,
            "smooth",
            &bool,
            "switches true or false",
            "spectrum",
            at,
        );
        let own = |key: &str| {
            words_of(&format!(
                "/$defs/SpectrumLook/properties/{key}/anyOf/0/enum"
            ))
        };
        for (key, words) in [
            ("style", words_of("/$defs/SoundStyle/enum")),
            ("ends", words_of("/$defs/SoundEnds/enum")),
            ("space", own("space")),
            ("line", words_of("/$defs/SoundLine/enum")),
            ("from", own("from")),
            ("coloring", words_of("/$defs/SoundColoring/enum")),
            ("marks", words_of("/$defs/ColorRole/enum")),
            ("glow", words_of("/$defs/SoundGlow/enum")),
        ] {
            self.word_or_name(look, key, &words, "is a word for how it is drawn", at);
        }
    }

    /// How a meter is drawn, the same way.
    fn meter_look(&mut self, look: &Object, at: &str) {
        if let Some(name) = look.get("cells").and_then(Value::as_str) {
            self.number_name(name, &join(at, "cells"));
        }
        let bool = [Kind::Bool];
        for key in ["sides", "readings", "clip"] {
            self.of_kind(look, key, &bool, "switches true or false", "meter", at);
        }
        for key in ["style", "coloring"] {
            let words = words_of(&format!("/$defs/MeterLook/properties/{key}/anyOf/0/enum"));
            self.word_or_name(look, key, &words, "is a word for how it is drawn", at);
        }
    }

    fn fader_look(&mut self, object: &Object, at: &str) {
        let bool = [Kind::Bool];
        self.of_kind(object, "axis", &bool, "switches true or false", "fader", at);
        let Some(look) = object.get("look").and_then(Value::as_object) else {
            return;
        };
        let here = join(at, "look");
        self.of_kind(
            look,
            "hollow",
            &bool,
            "switches true or false",
            "fader",
            &here,
        );
        let words = words_of("/$defs/FaderLook/properties/style/anyOf/0/enum");
        self.word_or_name(
            look,
            "style",
            &words,
            "is a word for how it is drawn",
            &here,
        );
    }

    fn tile_look(&mut self, object: &Object, at: &str) {
        let Some(look) = object.get("tile").and_then(Value::as_object) else {
            return;
        };
        let here = join(at, "tile");
        if !object.contains_key("box") {
            self.sink.error(
                Rule::Meaning,
                &here,
                "it says how a tile looks, and there is none",
                "add \"box\": \"tile\"",
            );
        }
        for key in ["frame", "gloss", "press"] {
            let words = words_of(&format!("/$defs/TileLook/properties/{key}/anyOf/0/enum"));
            self.word_or_name(look, key, &words, "is a word for how a tile looks", &here);
        }
        // Of a choice each option is a number, or a word for all it isn't.
        if let Some(name) = look.get("corners").and_then(Value::as_str)
            && name != "pill"
        {
            let at = join(&here, "corners");
            if let Some(info) = self.name(name, &at) {
                let kinds = [Kind::Number, Kind::Text, Kind::Word];
                self.require(&info, &kinds, "is how round corners are", "tile", name, &at);
            }
        }
    }

    /// A field with one of these words, or the name of a value that holds one.
    pub(super) fn word_or_name(
        &mut self,
        object: &Object,
        key: &str,
        words: &[&str],
        what: &str,
        at: &str,
    ) {
        let here = join(at, key);
        if let Some(name) = object.get(key).and_then(Value::as_str)
            && !words.contains(&name)
            && let Some(info) = self.name_in(name, &here, words)
        {
            self.require(&info, &[Kind::Text, Kind::Word], what, key, name, &here);
        }
    }

    /// A field that names a value, which has to be of a kind.
    fn of_kind(
        &mut self,
        object: &Object,
        key: &str,
        wanted: &[Kind],
        phrase: &str,
        el: &str,
        at: &str,
    ) {
        if let Some(name) = object.get(key).and_then(Value::as_str) {
            let here = join(at, key);
            if let Some(info) = self.name(name, &here) {
                self.require(&info, wanted, phrase, el, name, &here);
            }
        }
    }

    /// Says so when a value is not of a kind an element can use. Gives whether it is.
    pub(super) fn require(
        &mut self,
        info: &Info,
        wanted: &[Kind],
        phrase: &str,
        el: &str,
        name: &str,
        at: &str,
    ) -> bool {
        let fits = info.is(wanted);
        if !fits {
            let article = if el.starts_with(['a', 'e', 'i', 'o', 'u']) {
                "an"
            } else {
                "a"
            };
            self.sink.error(
                Rule::Meaning,
                at,
                format!(
                    "{article} {el} {phrase}, and \"{name}\" is of type {}",
                    info.kind.word()
                ),
                format!(
                    "use a value of type {}",
                    wanted
                        .iter()
                        .map(|k| k.word())
                        .collect::<Vec<_>>()
                        .join(" or ")
                ),
            );
        }
        fits
    }

    /// A gauge, a bar or a ring needs something to be a share of.
    fn needs_top(&mut self, object: &Object, values: &[(Info, String)], kind: &str, at: &str) {
        if object.contains_key("max") {
            return;
        }
        for (info, name) in values.iter().filter(|(i, _)| i.is(&NUMBERS)) {
            if !info.top && info.kind != Kind::Any {
                self.sink.error(
                    Rule::Meaning,
                    at,
                    format!("a {kind} needs a top, and \"{name}\" has none"),
                    "add \"max\" to the element, or to the value in its source",
                );
            }
        }
    }

    /// An icon that fills up has no "max" of its own: the value has to have one.
    fn fills(&mut self, object: &Object, at: &str) {
        let Some(name) = object.get("fill").and_then(Value::as_str) else {
            return;
        };
        let here = join(at, "fill");
        if let Some(info) = self.name(name, &here)
            && self.require(&info, &NUMBERS, "fills by a number", "symbol", name, &here)
            && !info.top
            && info.kind != Kind::Any
        {
            self.sink.error(
                Rule::Meaning,
                &here,
                format!("a symbol fills up to a top, and \"{name}\" has none"),
                "add \"max\" to the value in its source",
            );
        }
    }

    /// Rings and the two ends of a range: several numbers.
    fn several_numbers(&mut self, kind: &str, object: &Object, at: &str) {
        let mut found: Vec<(Info, String)> = Vec::new();
        for key in [kind, "within"] {
            if key == "within" && kind != "range" {
                continue;
            }
            for (i, name) in object
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .enumerate()
            {
                let here = format!("{}[{i}]", join(at, key));
                if let Some(info) = self.name(name, &here)
                    && self.require(&info, &NUMBERS, "shows numbers", kind, name, &here)
                {
                    found.push((info, name.to_string()));
                }
            }
        }
        if kind == "rings" {
            self.needs_top(object, &found, kind, &join(at, kind));
        }
    }

    /// A trend, blocks and how much a number changed are of readings that were kept.
    fn history(&mut self, kind: &str, object: &Object, here: &str) {
        let names: Vec<(String, String)> = match object.get(kind) {
            Some(Value::String(name)) => vec![(name.clone(), here.to_string())],
            Some(Value::Array(names)) => names
                .iter()
                .filter_map(Value::as_str)
                .enumerate()
                .map(|(i, n)| (n.to_string(), format!("{here}[{i}]")))
                .collect(),
            _ => Vec::new(),
        };
        for (name, at) in names {
            let Some(info) = self.name(&name, &at) else {
                continue;
            };
            // Its blocks are what the conditions say, and no reading of it.
            if kind == "blocks" && object.contains_key("held") {
                continue;
            }
            if kind == "blocks" && object.contains_key("well") {
                let words = [Kind::Word, Kind::Text, Kind::Bool];
                let what = "with \"well\" shows a word, or on and off";
                self.require(&info, &words, what, "blocks", &name, &at);
                continue;
            }
            let series = kind == "trend" && info.kind == Kind::Series;
            if !series {
                let article = if kind == "trend" { "a trend" } else { "blocks" };
                self.keeps(&info, article, &name, &at);
            }
        }
    }

    /// Says so when nothing is kept of a value that needs it.
    fn keeps(&mut self, info: &Info, what: &str, name: &str, at: &str) {
        if !info.history && info.kind != Kind::Any {
            self.sink.error(
                Rule::Meaning,
                at,
                format!("{what} requires history. \"{name}\" does not store readings"),
                "add \"history\": true to the value in its source",
            );
        }
    }

    /// The level lines through items side by side.
    fn levels_across(&mut self, object: &Object, at: &str) {
        let lines = object.get("lines").and_then(Value::as_array);
        if lines.is_some()
            && !(object.contains_key("along")
                && object.get("across").and_then(Value::as_str) == Some("all"))
        {
            self.sink.error(
                Rule::Meaning,
                &join(at, "lines"),
                "lines need items on one line, and a number that goes up from one to the next",
                "add \"across\": \"all\", and the field with that number as \"along\"",
            );
        }
        for (i, line) in lines.into_iter().flatten().enumerate() {
            let here = format!("{}[{i}]", join(at, "lines"));
            if let Some(label) = line.get("label").and_then(Value::as_str) {
                self.template(label, &join(&here, "label"));
            }
            if let Some(condition) = line.get("if") {
                self.condition(condition, &join(&here, "if"));
            }
        }
    }

    /// What goes with a list: fields of its items, and for some of them what shows each item.
    fn list(&mut self, kind: &str, object: &Object, list: &Info, at: &str) {
        let field = |s: &mut Self, key: &str, wanted: Option<&[Kind]>| {
            s.field(list, object, key, wanted, kind, at)
        };
        match kind {
            "chart" => {
                field(self, "at", Some(&TIMES));
                for (i, name) in object
                    .get("of")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .enumerate()
                {
                    self.field_named(
                        list,
                        name,
                        Some(&NUMBERS),
                        kind,
                        &format!("{}[{i}]", join(at, "of")),
                    );
                }
                field(self, "bars", Some(&NUMBERS));
                field(self, "icons", None);
                field(self, "shade", Some(&[Kind::Bool]));
            }
            "heat" | "share" => field(self, "of", Some(&NUMBERS)),
            "timeline" => {
                field(self, "at", Some(&TIMES));
                field(self, "to", Some(&TIMES));
                field(self, "lane", None);
                self.behind(object, at);
                let ends = object.get("span").and_then(Value::as_array);
                for (i, end) in ends.into_iter().flatten().enumerate() {
                    if let Some(name) = end.as_str() {
                        self.number_name(name, &format!("{}[{i}]", join(at, "span")));
                    }
                }
            }
            _ => {}
        }
        let frame = Frame::of(
            list,
            object.get(kind).and_then(Value::as_str).unwrap_or_default(),
        );
        if let Some(Value::String(limit)) = object.get("limit") {
            self.number_name(limit, &join(at, "limit"));
        }
        if let Some(Value::String(across)) = object.get("across")
            && !words_of("/$defs/Repeat/properties/across/anyOf/1/enum").contains(&across.as_str())
        {
            self.number_name(across, &join(at, "across"));
        }
        if let Some(text) = object.get("empty").and_then(Value::as_str) {
            self.template(text, &join(at, "empty"));
        }
        if kind == "repeat" {
            let bool = [Kind::Bool];
            self.of_kind(object, "foot", &bool, "switches true or false", kind, at);
            field(self, "along", Some(&NUMBERS));
            self.levels_across(object, at);
        }
        let per_connection = object.get("repeat").and_then(Value::as_str) == Some("connections");
        self.per_connection += usize::from(per_connection);
        let name = object.get(kind).and_then(Value::as_str).unwrap_or_default();
        let of_one = usize::from(per_connection || name.starts_with("this."));
        self.of_one += of_one;
        self.frames.push(frame);
        if let Some(condition) = object.get("where") {
            self.condition(condition, &join(at, "where"));
        }
        if let Some(sort) = object.get("sort").and_then(Value::as_str) {
            if sort.starts_with("set.") {
                self.sort_setting(sort, list, &join(at, "sort"));
            } else {
                self.name(sort.strip_prefix('-').unwrap_or(sort), &join(at, "sort"));
            }
        }
        self.state(object, at);
        if let Some(tap) = object.get("tap").filter(|_| kind == "table") {
            self.action(tap, &join(at, "tap"));
        }
        if let Some(each) = object.get("as") {
            self.element(each, &join(at, "as"));
        }
        for (i, column) in object
            .get("columns")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            let here = format!("{}[{i}]", join(at, "columns"));
            if let Some(column) = column.as_object() {
                self.identity(column, &here);
            }
            if let Some(head) = column.get("head").and_then(Value::as_str) {
                self.template(head, &join(&here, "head"));
            }
            if let Some(cell) = column.get("cell") {
                self.element(cell, &join(&here, "cell"));
            }
        }
        self.frames.pop();
        self.per_connection -= usize::from(per_connection);
        self.of_one -= of_one;
    }

    /// A sort the user chooses: a choice setting with written options, each of them a field of the list to sort by.
    fn sort_setting(&mut self, sort: &str, list: &Info, at: &str) {
        if self.name(sort, at).is_none() {
            return;
        }
        let id = sort.trim_start_matches("set.");
        let Some(options) = self.choices.get(id).cloned() else {
            self.sink.error(
                Rule::Meaning,
                at,
                format!("\"{sort}\" is not a choice with its options written out"),
                "sort by a choice setting whose values are the fields to sort by",
            );
            return;
        };
        let names: Vec<&str> = list.field_names().collect();
        for option in options {
            // An empty one keeps the order they come in.
            if option.is_empty() {
                continue;
            }
            let field = option.trim_start_matches('-');
            let field = field.strip_prefix("item.").unwrap_or(field);
            if field != "key" && !names.contains(&field) {
                self.sink.error(
                    Rule::Meaning,
                    at,
                    format!("the option \"{option}\" of \"{sort}\" is not a field of the list"),
                    Self::fix_for(field, &names),
                );
            }
        }
    }

    /// A field of a list's items that an element names, as at, to, lane or by.
    fn field(
        &mut self,
        list: &Info,
        object: &Object,
        key: &str,
        wanted: Option<&[Kind]>,
        el: &str,
        at: &str,
    ) {
        if let Some(name) = object.get(key).and_then(Value::as_str) {
            self.field_named(list, name, wanted, el, &join(at, key));
        }
    }

    fn field_named(
        &mut self,
        list: &Info,
        name: &str,
        wanted: Option<&[Kind]>,
        el: &str,
        at: &str,
    ) {
        if list.fields.is_none() {
            return;
        }
        match list.field(name) {
            None => {
                let fields: Vec<&str> = list.field_names().collect();
                self.sink.error(
                    Rule::Names,
                    at,
                    format!("the items of this list have no \"{name}\""),
                    Self::fix_for(name, &fields),
                );
            }
            Some(info) => {
                if let Some(wanted) = wanted
                    && !info.is(wanted)
                {
                    self.sink.error(
                        Rule::Meaning,
                        at,
                        format!(
                            "a {el} needs \"{name}\" to be of type {}, and it is of type {}",
                            wanted[0].word(),
                            info.kind.word()
                        ),
                        "use another field",
                    );
                }
            }
        }
    }

    fn draw(&mut self, object: &Object, at: &str) {
        let here = join(at, "draw");
        let Some(name) = object.get("draw").and_then(Value::as_str) else {
            return;
        };
        if !self.script {
            self.sink.error(
                Rule::Meaning,
                &here,
                "a drawing comes from a script, and this widget has none",
                "add \"script\": \"view.js\" and the drawing under \"draws\"",
            );
        } else if !self.draws.iter().any(|d| d == name) {
            let draws: Vec<&str> = self.draws.iter().map(String::as_str).collect();
            self.sink.error(
                Rule::Names,
                &here,
                format!("\"{name}\" is not in \"draws\""),
                Self::fix_for(name, &draws),
            );
        }
    }

    /// Whether it has a surface whatever happens. A name has one only as a choice that can be nothing else.
    fn has_surface(&self, object: &Object) -> bool {
        let is_one = |word: &str| matches!(word, "tile" | "plain");
        object
            .get("box")
            .and_then(Value::as_str)
            .is_some_and(|name| {
                let options = name
                    .strip_prefix("set.")
                    .and_then(|id| self.choices.get(id));
                is_one(name) || options.is_some_and(|all| all.iter().all(|word| is_one(word)))
            })
    }

    /// A touch or a backdrop needs a tile to be on.
    fn box_things(&mut self, kind: &str, object: &Object, at: &str) {
        if !matches!(kind, "col" | "row") || self.has_surface(object) {
            return;
        }
        for (key, what) in [
            ("tap", "touched"),
            ("hold", "touched"),
            ("backdrop", "given a backdrop"),
        ] {
            if object.contains_key(key) {
                self.sink.error(
                    Rule::Meaning,
                    at,
                    format!("something that can be {what} needs \"box\": \"tile\", for now"),
                    if object.contains_key("box") {
                        "write \"tile\" there, or name a choice of which each option is tile or plain"
                    } else {
                        "add \"box\": \"tile\""
                    },
                );
                break;
            }
        }
    }

    /// Ids and optional names: each of them once in an arrangement.
    fn identity(&mut self, object: &Object, at: &str) {
        if object.contains_key("optional") && !object.contains_key("id") {
            self.sink.error(
                Rule::Complete,
                &join(at, "optional"),
                "\"optional\" needs an \"id\", so a card can remember whether it's hidden",
                "add an \"id\"",
            );
        }
        for (key, noun) in [("id", "id"), ("optional", "name")] {
            let Some(word) = object.get(key).and_then(Value::as_str) else {
                continue;
            };
            let used = if key == "id" {
                &mut self.ids
            } else {
                &mut self.optional
            };
            match used.get(word) {
                Some(first) => {
                    let problem =
                        format!("\"{word}\" is used twice in this arrangement, first at {first}");
                    let fix = format!("give each element its own {noun}");
                    self.sink.error(Rule::Names, &join(at, key), problem, fix);
                }
                None => {
                    used.insert(word.to_string(), at.to_string());
                }
            }
        }
    }

    /// A picture from the data behind the content, or several of which the first that holds counts.
    pub(super) fn backdrop(&mut self, backdrop: &Value, at: &str) {
        for (i, one) in backdrop.as_array().into_iter().flatten().enumerate() {
            self.backdrop(one, &format!("{at}[{i}]"));
        }
        let Some(object) = backdrop.as_object() else {
            return;
        };
        self.of_kind(
            object,
            "image",
            &[Kind::Picture],
            "shows a picture",
            "backdrop",
            at,
        );
        let bool = [Kind::Bool];
        self.of_kind(object, "drift", &bool, "drifts by a switch", "backdrop", at);
        if let Some(drift) = object.get("drift").filter(|drift| drift.is_object()) {
            self.condition(drift, &join(at, "drift"));
        }
        for key in ["dim", "blur", "color", "middle"] {
            if let Some(name) = object.get(key).and_then(Value::as_str) {
                self.number_name(name, &join(at, key));
            }
        }
        if let Some(condition) = object.get("if") {
            self.condition(condition, &join(at, "if"));
        }
    }

    /// Sunrise and sunset.
    fn sun(&mut self, key: &str, object: &Object, at: &str) {
        let both = object.get(key).and_then(Value::as_array);
        for (i, name) in both.into_iter().flatten().enumerate() {
            let here = format!("{}[{i}]", join(at, key));
            if let Some(name) = name.as_str()
                && let Some(info) = self.name(name, &here)
            {
                self.require(&info, &TIMES, "is a time", "sun", name, &here);
            }
        }
    }

    /// Whether this only asks for a switch, and the card has that off: then nothing is read for it.
    fn is_switched_off(&self, condition: &Value) -> bool {
        let id = condition
            .as_str()
            .and_then(|name| name.strip_prefix("set."));
        let chosen = self.chosen.as_ref().zip(id);
        chosen.is_some_and(|(all, id)| all.get(id) == Some(&Value::Bool(false)))
    }

    /// Another list with times, behind the blocks of a timeline.
    fn behind(&mut self, object: &Object, at: &str) {
        let Some(behind) = object.get("behind").and_then(Value::as_object) else {
            return;
        };
        let here = join(at, "behind");
        if let Some(condition) = behind.get("if") {
            self.condition(condition, &join(&here, "if"));
            if self.is_switched_off(condition) {
                return;
            }
        }
        let Some(name) = behind.get("list").and_then(Value::as_str) else {
            return;
        };
        let own = join(&here, "list");
        if let Some(list) = self.name(name, &own)
            && self.require(
                &list,
                &[Kind::List],
                "goes over a list",
                "timeline",
                name,
                &own,
            )
        {
            for (key, wanted) in [("at", &TIMES), ("line", &NUMBERS), ("bars", &NUMBERS)] {
                self.field(&list, behind, key, Some(wanted), "timeline", &here);
            }
        }
    }

    /// A sky that follows the weather.
    pub(super) fn sky(&mut self, sky: &Value, at: &str) {
        let Some(object) = sky.as_object() else {
            return;
        };
        let words = [Kind::Text, Kind::Word];
        self.of_kind(
            object,
            "kind",
            &words,
            "is a word for the weather",
            "sky",
            at,
        );
        self.of_kind(object, "stays", &words, "is up or down", "sky", at);
        self.sun("sun", object, at);
        for key in ["wind", "from", "strength", "speed"] {
            if let Some(name) = object.get(key).and_then(Value::as_str) {
                self.number_name(name, &join(at, key));
            }
        }
        let bool = [Kind::Bool];
        for key in ["lightning", "clouds"] {
            self.of_kind(object, key, &bool, "switches true or false", "sky", at);
        }
        for key in ["show", "blows"] {
            let words = words_of(&format!("/$defs/Sky/properties/{key}/anyOf/0/enum"));
            self.word_or_name(object, key, &words, "is a word for the sky", at);
        }
        if let Some(condition) = object.get("if") {
            self.condition(condition, &join(at, "if"));
        }
    }
}

/// The words a schema allows at a place, such as the ones that stand for a number of columns.
pub(super) fn words_of(pointer: &str) -> Vec<&'static str> {
    bundle::at(pointer)
        .and_then(Value::as_array)
        .map(|words| words.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}
