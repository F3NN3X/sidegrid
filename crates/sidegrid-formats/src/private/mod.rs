//! Takes out of a document what is only the user's: which connection, account, place or display something is for, addresses, keys, the
//! places of files, and their own names of values. What is left can be given to anybody, and asks for a connection where it is opened.
//!
//! It goes down the document along its schema, so every text is looked at, also one at a key that is new in the format. Where something
//! was needed that is taken out, what it stood in goes too.
mod common;
mod ids;
mod own;
mod pieces;
mod script;
mod shape;
mod shared;
#[cfg(test)]
mod tests;
mod text;

pub use ids::neutral_ids;
pub use own::{Own, Parts};
pub use shared::{Asks, Open};
pub use text::is_path;

use crate::known::Known;
use crate::package::embedded_catalog;
use serde_json::{Map, Value, json};
use shape::{Shape, Way};
use std::collections::{BTreeMap, BTreeSet};

/// What was left out. In the order it is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Left {
    Connection,
    Address,
    Key,
    Path,
    /// A text with an account, a place, a connection or a display in it.
    Word,
    /// The user's own name of a value.
    Name,
    /// What is chosen from the things of this PC: a drive, a channel, a scene, or a value of one of them.
    Thing,
    /// A value that is only there with a connection of this PC.
    Value,
    /// What a touch does with a thing of this PC.
    Touch,
    /// A touch that opens another screen of the user's.
    Screen,
    /// One that opens a page that doesn't go with it.
    Page,
    /// A key of a rail that has nothing to do any more.
    RailKey,
    /// A rule of the island or of the pages, without which it can't be told when it holds or what it shows.
    Rule,
    /// An alert that would come at another time without it.
    Alert,
    /// What a card waits for. It is always shown without it.
    Waits,
}

/// What was left out, and where: the pages and cards by what people call them.
pub type LeftOut = BTreeMap<Left, BTreeSet<String>>;

/// The parts of a condition: with one less it asks for something else.
const ASKS: [&str; 4] = ["all", "any", "is", "not"];
/// Without one of these an alert would come at another time.
const COMES: [&str; 3] = ["when", "until", "notice"];
/// What is only so when that is so.
const ONLY_THEN: [&str; 2] = ["if", "when"];

/// Where a page is named.
const PAGES: [&str; 3] = ["page", "pages", "under"];
/// The keys in these are parts of a theme, its options, and what a command takes.
const NAMED_BY_THE_APP: [&str; 3] = ["styles", "values", "with"];

/// The keys in these name what the widget or the theme has, which tells them itself.
const NAMED_ELSEWHERE: [&str; 3] = ["settings", "opens", "options"];

/// Whether a script says something that is only the user's.
pub fn is_private_script(code: &str, own: &Own, parts: &Parts) -> bool {
    script::is_private(code, own, parts)
}

/// Puts a picture where it goes, and gives its new name. None: it doesn't go.
pub type Take<'a> = &'a mut dyn FnMut(&str) -> Option<String>;

pub struct Cleaner<'a> {
    pub own: &'a Own,
    /// To know what the settings of a card are.
    pub known: &'a [&'a Known],
    pub parts: &'a Parts,
    /// The screen itself, by its name, and what it is called from now on: a touch that opens that one stays.
    pub itself: (&'a str, &'a str),
    /// It is somebody else's file that is opened here: only what names a connection goes.
    pub is_opened: bool,
    /// Only this page goes.
    pub only_page: Option<&'a str>,
    /// Without one a picture stays as it is named.
    pub take: Option<Take<'a>>,
    /// It is for everybody: what only the user can say yes to is asked about. None: a web address never goes, and what a touch does does.
    pub asks: Option<Asks<'a>>,
    pub left: LeftOut,
    /// The names of parts that say something of the user. They can't be taken out: something else names them.
    pub ids: BTreeSet<String>,
    place: Vec<String>,
    /// The settings of the widget that this is.
    settings: Vec<Value>,
    /// This is what a command is told, and all of that is the user's.
    is_told: bool,
    /// The pages that go with it, by their ids.
    pages: BTreeSet<String>,
}

/// What stands in the place of a name that can't be missing.
fn instead(way: &Way, key: &str) -> Option<Value> {
    match key {
        "title" if way.is("Page") => Some("Page".into()),
        // Only a key of a rail has a plate.
        "title" if way.at("plate").1 => Some("Key".into()),
        "title" => Some("Untitled".into()),
        _ => None,
    }
}

/// Whether a setting finds the thing by itself when "auto" is chosen.
fn has_auto(setting: &Map<String, Value>) -> bool {
    let auto = setting.get("auto");
    auto.is_some_and(|auto| *auto != Value::Bool(false))
}

/// What a setting is when what it was can't go.
fn usual(setting: &Map<String, Value>) -> Option<Value> {
    let many = setting.get("many") == Some(&Value::Bool(true));
    match setting.get("type")?.as_str()? {
        "text" | "value" | "time" | "icon" => Some("".into()),
        "values" | "list" => Some(json!([])),
        "choice" if many => Some(json!([])),
        "choice" if has_auto(setting) => Some("auto".into()),
        "choice" => {
            let first = setting
                .get("options")
                .and_then(|all| all.get(0)?.get("value"));
            Some(first.cloned().unwrap_or_else(|| "".into()))
        }
        _ => None,
    }
}

fn is_screen(text: &str) -> bool {
    let own = text.strip_prefix("mine/");
    own.is_some_and(crate::names::is_id)
}

/// Whether a widget is one of those that go with it, and not one that everybody has or can get.
pub fn is_given(name: &str) -> bool {
    name.starts_with("mine/") || name.starts_with("shared.")
}

impl<'a> Cleaner<'a> {
    pub fn new(own: &'a Own, known: &'a [&'a Known], parts: &'a Parts) -> Self {
        Self {
            own,
            known,
            parts,
            itself: ("", ""),
            is_opened: false,
            only_page: None,
            take: None,
            asks: None,
            left: LeftOut::new(),
            ids: BTreeSet::new(),
            place: Vec::new(),
            settings: Vec::new(),
            is_told: false,
            pages: BTreeSet::new(),
        }
    }

    /// The whole document without it. `title`: which format it is, such as `Screen`.
    pub fn clean(&mut self, title: &str, doc: &mut Value) {
        let settings = doc.get("settings").and_then(Value::as_array);
        self.settings = settings.cloned().unwrap_or_default();
        let pages = doc.get("pages").and_then(Value::as_array);
        let pages = pages.into_iter().flatten();
        self.pages = pages
            .filter_map(|page| Some(page["id"].as_str()?.to_string()))
            .collect();
        if let Value::Object(map) = doc {
            self.object(&Shape::of(title), map, "");
        }
    }

    fn leave(&mut self, what: Left) {
        let place = self.place.join(" › ");
        self.left.entry(what).or_default().insert(place);
    }

    /// Whether what stands at `key` stays.
    fn value(&mut self, shape: &Shape, key: &str, value: &mut Value) -> bool {
        match value {
            Value::String(text) => match self.text(shape, key, text) {
                Some(new) => {
                    *text = new;
                    true
                }
                None => false,
            },
            Value::Array(all) => {
                let (inside, least) = shape.items();
                let had = all.len();
                all.retain_mut(|one| self.value(&inside, key, one));
                let is_whole = all.len() == had;
                is_whole || (!all.is_empty() && all.len() >= least && !ASKS.contains(&key))
            }
            Value::Object(map) => {
                let had = map.len();
                self.object(shape, map, key) && (had == 0 || !map.is_empty())
            }
            // What a choice stands for, which is told as a text is.
            Value::Number(number) if key == "value" => {
                self.tell(number.to_string());
                true
            }
            _ => true,
        }
    }

    fn object(&mut self, shape: &Shape, map: &mut Map<String, Value>, at: &str) -> bool {
        let depth = self.place.len();
        let text = |map: &Map<String, Value>, key: &str| {
            let text = map.get(key).and_then(Value::as_str);
            text.filter(|t| !t.trim().is_empty()).map(str::to_string)
        };
        let way = shape.way(map).cloned().unwrap_or_default();
        let widget = text(map, "widget");
        if way.is("Page") {
            self.place.extend(text(map, "title"));
        } else if let Some(widget) = &widget {
            let name = self
                .widget(widget)
                .and_then(|w| w.get("title")?.as_str().map(str::to_string));
            self.place.push(name.unwrap_or_else(|| widget.clone()));
        } else if at == "rail" {
            self.place.extend(text(map, "title"));
        } else if at == "rules" || way.is("Alert") {
            // Rules of the pages have none.
            self.place.extend(text(map, "title"));
        }
        let was_told = self.is_told;
        self.is_told |= at == "with";
        let mut stays = self.inside(&way, map, at, widget.as_deref());
        self.is_told = was_told;
        if way.is("Pinned") && !map.contains_key("widget") && !map.contains_key("rail") {
            stays = false;
        }
        if !stays && at == "rail" {
            self.leave(Left::RailKey);
        } else if !stays && at == "rules" {
            self.leave(Left::Rule);
        } else if !stays && way.is("Alert") {
            self.leave(Left::Alert);
        }
        self.place.truncate(depth);
        stays
    }

    fn inside(
        &mut self,
        way: &Way,
        map: &mut Map<String, Value>,
        at: &str,
        widget: Option<&str>,
    ) -> bool {
        // A rule has an id, and goes with the pages. This is what a touch does.
        if !map.contains_key("id") && !self.is_of_it(map.get("page")) {
            self.leave(Left::Page);
            return false;
        }
        self.parts_in(way, map, widget);
        let mut gone: Vec<String> = Vec::new();
        if self.is_of_a_thing(map) {
            self.leave(Left::Touch);
            for key in ["do", "with"] {
                gone.extend(map.remove(key).map(|_| key.to_string()));
            }
        }
        if let Some((name, title)) = shared::acts(map)
            && !self.is_open(Open::Touch, &name, &title)
        {
            for key in ["do", "with"] {
                gone.extend(map.remove(key).map(|_| key.to_string()));
            }
        }
        for key in ["connection", "connections"] {
            if map.get(key).is_some_and(|value| value != "all") {
                map.remove(key);
                self.leave(Left::Connection);
            }
        }
        if at == "values"
            && !self.is_opened
            && map.contains_key("value")
            && map.contains_key("label")
        {
            map.remove("label");
            self.leave(Left::Name);
        }
        let is_setting = way.is("Setting") || way.is("ListField");
        let default = is_setting.then(|| map.remove("default")).flatten();
        let keys: Vec<String> = map.keys().cloned().collect();
        for key in keys {
            let Some(mut value) = map.remove(&key) else {
                continue;
            };
            let (shape, is_listed) = way.at(&key);
            if !is_listed && !way.is_keyed_by("ValueName") {
                self.id(&key);
                match way.keys().filter(|_| !NAMED_ELSEWHERE.contains(&at)) {
                    Some(keys) if !keys.has_word(&key) => self.names(&key, ""),
                    None if !NAMED_BY_THE_APP.contains(&at) => {
                        self.reads(&Shape::default(), "", &key);
                    }
                    _ => {}
                }
            }
            let stays = match (key.as_str(), &mut value) {
                ("values", Value::Object(values)) if widget.is_some() => self.changes(values),
                ("settings", Value::Object(settings)) if widget.is_some() => {
                    self.chosen(widget.unwrap_or_default(), settings);
                    !settings.is_empty()
                }
                ("settings", Value::Object(set)) if at == "presets" => {
                    let declared = std::mem::take(&mut self.settings);
                    self.settings(&declared, true, set);
                    self.settings = declared;
                    true
                }
                (_, value) => self.value(&shape, &key, value),
            };
            if stays {
                map.insert(key, value);
            } else {
                gone.push(key);
            }
        }
        if let Some(mut default) = default {
            let setting = Value::Object(map.clone());
            if self.setting(Some(&setting), true, &mut default) {
                map.insert("default".into(), default);
            } else if let Some(usual) = usual(map) {
                map.insert("default".into(), usual);
            }
        }
        for key in gone {
            // The card itself is nobody's.
            if way.is("Card") && key == "when" {
                map.remove("closes");
                self.leave(Left::Waits);
                continue;
            }
            if let Some(instead) = instead(way, &key).filter(|_| !way.can_miss(&key, usize::MAX)) {
                map.insert(key, instead);
                continue;
            }
            let is_needed = way.is("Condition")
                || (ONLY_THEN.contains(&key.as_str()) && !is_setting)
                || (way.is("Alert") && COMES.contains(&key.as_str()))
                || (at, key.as_str()) == ("backdrop", "picture")
                || !way.can_miss(&key, map.len());
            if is_needed {
                return false;
            }
        }
        self.empty(way, map);
        true
    }

    /// Tells the names of parts that somebody can have made up here: from a title that is another one now, or from what the widget was called.
    fn parts_in(&mut self, way: &Way, map: &Map<String, Value>, widget: Option<&str>) {
        if self.asks.is_none() {
            return;
        }
        let text = |key: &str| map.get(key).and_then(Value::as_str);
        let ours = widget.filter(|widget| !is_given(widget));
        // One that is taken out itself says nothing beside it any more.
        let stays = |text: &&str| {
            let is_kept = |name: &str| self.own.find(name, false, self.parts).is_none();
            *text != self.itself.0
                && !is_screen(text)
                && self.own.plain(text).is_some_and(|name| is_kept(&name))
        };
        let beside =
            [text("title"), text("label"), ours].map(|text| text.filter(stays).unwrap_or_default());
        for key in ["id", "name"] {
            if let Some(id) = text(key).filter(|_| way.at(key).0.is("Id")) {
                self.names(id, &beside.join(" "));
            }
        }
        if let Some(widget) = widget {
            let whose = self.widget(widget);
            for key in ["layout", "hide", "opens", "settings"] {
                self.names_of(whose, map.get(key));
            }
        }
        if let Some((package, id)) = text("use").and_then(|name| name.split_once('/')) {
            let known = self.known.iter().find(|known| known.id == package);
            let whose = known.and_then(|known| known.themes.get(id));
            for key in ["palette", "options"] {
                self.names_of(whose, map.get(key));
            }
        }
    }

    /// What says nothing any more without what was taken out of it.
    fn empty(&self, way: &Way, map: &mut Map<String, Value>) {
        let is_empty = |list: Option<&Value>| {
            list.and_then(Value::as_array)
                .is_none_or(|all| all.iter().all(|one| one.get("space").is_some()))
        };
        if way.is("Pinned") && !self.is_opened && is_empty(map.get("rail")) {
            map.remove("rail");
        }
        let shows = map.get("idle").and_then(Value::as_array);
        let shows = shows.is_some_and(|all| all.iter().any(|what| what == "values"));
        if way.is("Island") && shows && !map.contains_key("values") {
            // What it shows when nobody says.
            map.remove("idle");
        }
    }

    /// Whether this page, if it is one, goes with it.
    fn is_of_it(&self, page: Option<&Value>) -> bool {
        let page = page.and_then(Value::as_str).filter(|page| !page.is_empty());
        page.is_none() || self.only_page.is_none() || self.only_page == page
    }

    /// Whether a command here is given one of the things of this PC, or a text that is the user's.
    fn is_of_a_thing(&self, map: &Map<String, Value>) -> bool {
        let Some(command) = map.get("do").and_then(Value::as_str) else {
            return false;
        };
        let with = map.get("with").and_then(Value::as_object);
        // One of Sidegrid's own takes a word only from a list of what there is: a scene, a channel, a deck.
        let ours = embedded_catalog().command_of(command);
        let is_text = |key: &str| {
            let kind = ours.map(|(_, _, def)| &def["with"][key]);
            kind.is_some_and(|kind| kind == "text" || kind["type"] == "text")
        };
        let is_own = |text: &str| self.own.connections.iter().any(|(_, id)| id == text);
        with.into_iter().flatten().any(|(key, value)| {
            let Some(text) = value.as_str() else {
                return !self.is_opened && !value.is_boolean() && is_text(key);
            };
            // The next page of a deck is one wherever it is.
            let is_way = command == "deck.page"
                && key == "to"
                && (matches!(text, "next" | "previous")
                    || text.bytes().all(|b| b.is_ascii_digit()));
            let is_color = ours.is_some_and(|(_, _, def)| def["with"][key]["is"] == "color")
                && text.len() == 7
                && text.starts_with('#')
                && text[1..].bytes().all(|b| b.is_ascii_hexdigit());
            let is_chosen = is_text(key) && !is_way && !is_color && !text.contains('{');
            is_own(text)
                || (!self.is_opened
                    && (is_chosen || self.own.find(text, false, self.parts).is_some()))
        })
    }

    fn widget(&self, name: &str) -> Option<&'a Value> {
        let (package, id) = name.split_once('/')?;
        let known = self.known.iter().find(|known| known.id == package)?;
        known.widgets.get(id)
    }

    /// What a card says otherwise of single values, by their names.
    fn changes(&mut self, values: &mut Map<String, Value>) -> bool {
        let shape = Shape::of("ValueChange");
        for (name, mut change) in std::mem::take(values) {
            let Some(name) = self.text(&Shape::of("ValueName"), "", &name) else {
                continue;
            };
            if let Some(change) = change.as_object_mut().filter(|_| !self.is_opened)
                && change.remove("label").is_some()
            {
                self.leave(Left::Name);
            }
            if self.value(&shape, "values", &mut change) && change != json!({}) {
                values.insert(name, change);
            }
        }
        !values.is_empty()
    }

    /// What was chosen on a card for its widget.
    fn chosen(&mut self, widget: &str, settings: &mut Map<String, Value>) {
        let declared = self.widget(widget);
        let declared = declared.and_then(|w| w.get("settings")?.as_array());
        let declared = declared.map_or(&[][..], Vec::as_slice);
        self.settings(declared, is_given(widget), settings);
    }

    /// `is_own`: the settings are of a widget that goes with it, so what can be chosen there is the user's word too.
    fn settings(&mut self, declared: &[Value], is_own: bool, settings: &mut Map<String, Value>) {
        for (id, mut value) in std::mem::take(settings) {
            let setting = declared.iter().find(|s| s["id"] == id.as_str());
            if self.setting(setting, is_own, &mut value) {
                settings.insert(id, value);
            }
        }
    }

    fn setting(&mut self, setting: Option<&Value>, is_own: bool, value: &mut Value) -> bool {
        let is = setting
            .and_then(|s| s.get("type")?.as_str())
            .unwrap_or_default();
        let has = |key: &str| setting.and_then(|s| s.get(key)?.as_array());
        if is == "choice" && setting.is_some_and(|s| s.get("from").is_some()) && !self.is_opened {
            let has_auto = setting.and_then(Value::as_object).is_some_and(has_auto);
            let is_chosen = match &*value {
                Value::String(text) => !(text.is_empty() || (has_auto && text == "auto")),
                Value::Array(all) => !all.is_empty(),
                _ => true,
            };
            if is_chosen {
                self.leave(Left::Thing);
            }
            return !is_chosen;
        }
        if value.is_number() {
            // What the widget begins with is its author's.
            if setting.and_then(|own| own.get("default")) != Some(&*value) {
                let title = setting.and_then(|own| own.get("title")?.as_str());
                self.tell(format!("{}: {value}", title.unwrap_or("A number")));
            }
            return true;
        }
        if is == "choice" && !is_own {
            // It is one of the words its author wrote.
            let is_one = |value: &Value| {
                let mut all = has("options").into_iter().flatten();
                all.any(|option| option["value"] == *value)
            };
            let all = value.as_array().map(|all| all.iter().all(is_one));
            if all.unwrap_or_else(|| is_one(value)) {
                // Anybody has the choice, and which one it is says where the user lives.
                if let Some(zone) = value.as_str().filter(|text| shared::is_zone(text)) {
                    self.reads(&Shape::default(), "", zone);
                }
                return true;
            }
        }
        if is == "list"
            && let Some(rows) = value.as_array_mut()
        {
            let fields = has("fields").map_or(&[][..], Vec::as_slice);
            rows.retain_mut(|row| {
                // A key for a page that doesn't go with it.
                let stays = self.is_of_it(row.get("page"));
                if !stays {
                    self.leave(Left::Page);
                } else if let Some(row) = row.as_object_mut() {
                    self.settings(fields, is_own, row);
                }
                stays
            });
            return true;
        }
        // Nobody can say what one is whose widget isn't here, so it is held to be a text.
        let shape = match is {
            "value" | "values" => Shape::of("ValueName"),
            "action" => Shape::of("Actions"),
            "icon" => Shape::of("AnyIcon"),
            _ => Shape::default(),
        };
        match value {
            Value::Array(all) if is == "values" => {
                all.retain_mut(|one| self.value(&shape, "", one));
                true
            }
            value => self.value(&shape, "", value),
        }
    }

    /// Notes the name of a part that has something of the user in it.
    fn id(&mut self, id: &str) {
        if !self.is_opened && self.own.is_in_code(id, self.parts) {
            self.ids.insert(id.to_string());
        }
    }

    /// The text as it may be given away. None: not at all.
    fn text(&mut self, shape: &Shape, key: &str, text: &str) -> Option<String> {
        if shape.has_word(text) {
            return Some(text.to_string());
        }
        let is_file =
            text.starts_with("files/") || (text.starts_with("mine/") && text.contains('.'));
        if let Some(take) = self.take.as_mut().filter(|_| is_file) {
            // Who takes it says why it doesn't go.
            return take(text);
        }
        let Some(named) = self.own.plain(text) else {
            self.leave(Left::Value);
            return None;
        };
        if self.is_opened {
            return Some(named);
        }
        // What the parts of it are called, and which source it reads. The widgets and themes that go with it get other names.
        if shape.is("Id") || shape.is("PartName") || key == "source" {
            if shape.is("Id") {
                self.id(&named);
                if PAGES.contains(&key) && !self.pages.contains(&named) {
                    self.names(&named, "");
                }
            }
            return Some(named);
        }
        if text == self.itself.0 && !text.is_empty() {
            return Some(self.itself.1.to_string());
        }
        if is_screen(text) {
            self.leave(Left::Screen);
            return None;
        }
        if let Some(what) = self.own.find(&named, shape.is("ValueName"), self.parts) {
            if what == Left::Address && self.asks.is_some() && self.is_page(&named) {
                return self.is_open(Open::Web, &named, &named).then_some(named);
            }
            self.leave(what);
            return None;
        }
        self.reads(shape, key, &named);
        Some(named)
    }
}
