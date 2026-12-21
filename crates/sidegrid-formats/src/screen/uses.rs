//! What a screen shows and does, for whoever may see that screen and nothing else: the values its cards name, the commands a touch on
//! it sends, and the files it is drawn with. What only the server reads, such as the conditions of its rules, is not in it.
use super::{Around, Scene, items, text};
use crate::finding::Sink;
use crate::known::Known;
use crate::names::Scope;
use crate::package::{embedded_catalog, embedded_known, embedded_screens, read_json};
use crate::used::{Sent, Used};
use crate::widget;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct Uses {
    /// The values, by name. A part that is only known while it runs is a `*`.
    pub values: BTreeSet<String>,
    /// Whether any of them is one that is not for everyone.
    pub private: bool,
    pub commands: Vec<Sent>,
    /// The screens a touch can show instead of this one.
    pub screens: BTreeSet<String>,
    /// The pictures it names, as they are written: `files/desk.webp` beside it, `mine/desk.webp` from the library.
    pub files: BTreeSet<String>,
    /// The fonts it names from the library.
    pub fonts: BTreeSet<String>,
}

/// A screen with everything it takes to draw it.
#[derive(Debug)]
pub struct Shown {
    pub screen: Value,
    pub uses: Uses,
    /// By name, as the screen names them.
    pub widgets: BTreeMap<String, Value>,
    pub themes: BTreeMap<String, Value>,
}

/// Where a part of a package lies in a data folder. None for what comes with Sidegrid, and for what is no such name.
pub fn part_folder(root: &Path, name: &str, kind: &str) -> Option<PathBuf> {
    let (package, part) = name.split_once('/')?;
    let is_name = |name: &str| crate::names::is_id(name) && !crate::names::device(name);
    let folder = match package.split_once('.') {
        Some((publisher, short)) if is_name(publisher) && is_name(short) => {
            root.join("packages").join(package)
        }
        None if package == "mine" => root.join("mine"),
        _ => return None,
    };
    is_name(part).then(|| folder.join(kind).join(part))
}

/// The screen with this name, as the data folder has it now. None when there is none, or when it can't be read.
pub fn screen(root: &Path, name: &str) -> Option<Shown> {
    let doc = match name.strip_prefix("sidegrid/") {
        Some(own) => embedded_screens().get(own).cloned()?,
        None => {
            let file = part_folder(root, name, "screens")?.join("screen.json");
            read_json(&file, &mut Sink::new(""))?
        }
    };
    Some(shown(root, doc))
}

/// The same for a screen that has been read already.
pub fn shown(root: &Path, doc: Value) -> Shown {
    let mine = Known::read(&root.join("mine"), "mine");
    let installed = Known::load(&root.join("packages"));
    let mut packages = vec![&mine, embedded_known()];
    packages.extend(&installed);
    let around = Around {
        packages,
        own: "mine",
        in_package: false,
        needs: None,
    };
    let pages = items(doc.get("pages")).iter();
    let pages = pages.map(|p| text(p, "id").to_string()).collect();
    let scene = Scene::new(&around, pages);
    let mut walk = Walk {
        scope: &Scope::new(embedded_catalog()),
        scene: &scene,
        used: Used::default(),
        widgets: BTreeMap::new(),
        themes: BTreeMap::new(),
    };
    walk.screen(&doc);
    let mut uses = Uses {
        private: !walk.used.private.is_empty(),
        values: walk.used.names,
        commands: walk.used.sent,
        screens: walk.used.screens,
        ..Uses::default()
    };
    files(&doc, &mut uses);
    let (widgets, themes) = (walk.widgets, walk.themes);
    // Only a widget of the user's own can name a picture of the user's library, and a theme none: its fonts and pictures are in its
    // own folder.
    let mine = widgets.iter().filter(|(name, _)| name.starts_with("mine/"));
    for (_, widget) in mine {
        let mut named = Uses::default();
        files(widget, &mut named);
        // What it has in `files/` is beside the widget, and not beside the screen.
        let of_library = named.files.into_iter().filter(|f| f.starts_with("mine/"));
        uses.files.extend(of_library);
    }
    Shown {
        screen: doc,
        uses,
        widgets,
        themes,
    }
}

struct Walk<'a> {
    scope: &'a Scope<'a>,
    scene: &'a Scene<'a>,
    used: Used,
    widgets: BTreeMap<String, Value>,
    themes: BTreeMap<String, Value>,
}

impl Walk<'_> {
    fn screen(&mut self, doc: &Value) {
        self.theme(doc.get("theme"));
        self.pictures(doc);
        for page in items(doc.get("pages")) {
            self.theme(page.get("theme"));
            self.badge(page);
            items(page.get("cards")).iter().for_each(|c| self.card(c));
        }
        for item in items(doc.get("pinned")).iter().filter(|p| is_shown(p)) {
            self.card(item);
            for item in items(item.get("rail")) {
                self.badge(item);
                self.touches(item);
                self.card(item);
            }
        }
        let Some(island) = doc.get("island").filter(|i| is_shown(i)) else {
            return;
        };
        for value in items(island.get("values")) {
            self.name(text(value, "value"));
        }
        for rule in items(island.get("rules")).iter().filter(|r| is_shown(r)) {
            self.touches(rule);
            if let Some(open) = rule.get("open") {
                let (scope, scene, used) = (self.scope, self.scene, &mut self.used);
                widget::element(open, scope, scene, "", used, &mut Sink::new(""));
            }
        }
    }

    fn card(&mut self, card: &Value) {
        let name = text(card, "widget");
        let Some((package, id)) = name.split_once('/').filter(|_| is_shown(card)) else {
            return;
        };
        let Some(found) = self.scene.uses(package).and_then(|k| k.widgets.get(id)) else {
            return;
        };
        widget::uses(found, card, self.scope, self.scene, &mut self.used);
        self.widgets.insert(name.to_string(), found.clone());
    }

    fn theme(&mut self, choice: Option<&Value>) {
        let name = choice.and_then(|c| c.as_str().or_else(|| c.get("use")?.as_str()));
        let Some((package, id)) = name.and_then(|name| name.split_once('/')) else {
            return;
        };
        if let Some(theme) = self.scene.uses(package).and_then(|k| k.themes.get(id)) {
            self.themes.insert(format!("{package}/{id}"), theme.clone());
        }
    }

    fn badge(&mut self, item: &Value) {
        if let Some(badge) = item.get("badge") {
            let (scope, scene, used) = (self.scope, self.scene, &mut self.used);
            widget::condition(badge, scope, scene, "", used, &mut Sink::new(""));
        }
    }

    fn touches(&mut self, item: &Value) {
        for action in ["tap", "hold"].iter().filter_map(|key| item.get(*key)) {
            let (scope, scene, used) = (self.scope, self.scene, &mut self.used);
            widget::action(action, scope, scene, "", used, &mut Sink::new(""));
        }
    }

    fn name(&mut self, name: &str) {
        let (scope, scene, used) = (self.scope, self.scene, &mut self.used);
        widget::value_name(name, scope, scene, "", used, &mut Sink::new(""));
    }

    /// The values that pictures and icons follow, wherever in the screen they are. What is switched off is not drawn.
    fn pictures(&mut self, value: &Value) {
        match value {
            Value::Array(all) => all.iter().for_each(|v| self.pictures(v)),
            Value::Object(map) if is_shown(value) => {
                for (key, item) in map {
                    let follows = item.as_str().filter(|_| key == "picture" || key == "icon");
                    let name = follows.and_then(|t| t.split_once('{')?.1.split_once('}'));
                    match name {
                        Some((name, _)) => self.name(name),
                        None => self.pictures(item),
                    }
                }
            }
            _ => {}
        }
    }
}

fn is_shown(item: &Value) -> bool {
    item.get("off") != Some(&Value::Bool(true))
}

/// The files that are named anywhere in the screen, and the fonts.
fn files(value: &Value, uses: &mut Uses) {
    match value {
        Value::String(text) if text.starts_with("files/") || text.starts_with("mine/") => {
            uses.files.insert(text.clone());
        }
        Value::Array(all) => all.iter().for_each(|v| files(v, uses)),
        Value::Object(map) if is_shown(value) => {
            for (key, item) in map {
                match item.as_str().filter(|_| key == "font") {
                    Some(font) => _ = uses.fonts.insert(font.to_string()),
                    None => files(item, uses),
                }
            }
        }
        _ => {}
    }
}
