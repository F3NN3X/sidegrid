//! What a screen.json says that the schema cannot: that every page, widget, theme, value and file it names is there, and nothing lies on anything else.
mod grid;
mod island;
mod pinned;
mod scene;
mod uses;

pub(crate) use scene::{Around, Scene};
pub use uses::{Shown, Uses, package_of, part_folder, screen, shown};

use crate::contrast;
use crate::explain::{join, suggest};
use crate::finding::{Level, Rule, Sink};
use crate::known::Known;
use crate::names::Scope;
use crate::outside;
use crate::state;
use crate::used::Used;
use crate::widget;
use grid::{crossing, inside, place};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// The smallest a cell of the grid may be, in px.
const MIN_CELL: f64 = 8.0;

/// One screen being checked: the file, where it lies, and what it may name.
struct Run<'r> {
    doc: &'r Value,
    dir: &'r Path,
    scope: &'r Scope<'r>,
    scene: &'r Scene<'r>,
    used: &'r mut Used,
    sink: &'r mut Sink,
    grid: (i64, i64),
    /// Cards and pinned items share their ids: each is called once on the whole screen.
    ids: Vec<(String, String)>,
}

/// `dir` is the screen's own folder, which holds the `files` it may name.
pub(crate) fn check(
    doc: &Value,
    dir: &Path,
    scope: &Scope<'_>,
    around: &Around<'_>,
    used: &mut Used,
    sink: &mut Sink,
) {
    let pages = items(doc.get("pages"))
        .iter()
        .filter_map(|p| Some(p.get("id")?.as_str()?.to_string()))
        .collect();
    let scene = Scene::new(around, pages);
    let own = match around.in_package {
        true => scope.of_package(),
        false => *scope,
    };
    let mut run = Run {
        doc,
        dir,
        scope: &own,
        scene: &scene,
        used,
        sink,
        grid: grid::size(doc),
        ids: Vec::new(),
    };
    run.cells();
    if let Some(theme) = doc.get("theme") {
        run.theme(theme, "theme");
    }
    run.pages();
    run.rules();
    run.pinned();
    run.island();
    state::with_screen(items(doc.get("alerts")), (&own, &scene), run.used, run.sink);
    let ids = std::mem::take(&mut run.ids);
    run.unique("card or pinned item", &ids);
    run.pictures(doc, "");
    run.packages();
    if around.in_package {
        uses::reach(doc, scope, around, run.used);
    }
}

fn items(value: Option<&Value>) -> &[Value] {
    value.and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn text<'v>(value: &'v Value, key: &str) -> &'v str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

impl<'r> Run<'r> {
    fn pages(&mut self) {
        let mut pages = Vec::new();
        for (i, page) in items(self.doc.get("pages")).iter().enumerate() {
            let at = format!("pages[{i}]");
            pages.push((join(&at, "id"), text(page, "id").to_string()));
            if let Some(theme) = page.get("theme") {
                self.theme(theme, &join(&at, "theme"));
            }
            if let Some(badge) = page.get("badge") {
                widget::condition(
                    badge,
                    self.scope,
                    self.scene,
                    &join(&at, "badge"),
                    self.used,
                    self.sink,
                );
            }
            let mut placed = Vec::new();
            for (j, card) in items(page.get("cards")).iter().enumerate() {
                let here = format!("{at}.cards[{j}]");
                self.ids
                    .push((join(&here, "id"), text(card, "id").to_string()));
                self.card(card, &here);
                self.shown_when(card, &here);
                self.colors(card, page.get("theme").or(self.doc.get("theme")), &here);
                if let Some(at) = place(card.get("at")) {
                    inside(at, self.grid, &join(&here, "at"), self.sink);
                    if card.get("off") != Some(&Value::Bool(true)) {
                        placed.push((text(card, "id").to_string(), at));
                    }
                }
            }
            for (a, b) in crossing(&placed) {
                self.sink.error(
                    Rule::Meaning,
                    &join(&at, "cards"),
                    format!("cards \"{a}\" and \"{b}\" overlap"),
                    "move a card or disable it with \"off\": true",
                );
            }
        }
        self.unique("page", &pages);
        self.belonging();
    }

    /// When a card is there. It is asked before the card is, so it can't name a setting of its widget.
    fn shown_when(&mut self, card: &Value, at: &str) {
        if let Some(when) = card.get("when") {
            let (scope, scene) = (self.scope, self.scene);
            widget::condition(when, scope, scene, &join(at, "when"), self.used, self.sink);
        } else if card.get("closes") == Some(&Value::Bool(true)) {
            self.sink.warning(
                Rule::Meaning,
                &join(at, "closes"),
                "\"closes\" does nothing on a card that is always shown",
                "add \"when\", or remove \"closes\"",
            );
        }
    }

    /// A page can be under another one that is under none. One that isn't there counts as none, as after somebody took it away.
    fn belonging(&mut self) {
        let pages = items(self.doc.get("pages"));
        let over = |id: &str| {
            let page = pages.iter().find(|page| text(page, "id") == id)?;
            let over = text(page, "under");
            pages.iter().any(|p| text(p, "id") == over).then_some(over)
        };
        for (i, page) in pages.iter().enumerate() {
            let (id, under) = (text(page, "id"), text(page, "under"));
            if under.is_empty() {
                continue;
            }
            let at = format!("pages[{i}].under");
            if let Err((problem, fix)) = self.scene.page(under) {
                self.sink.warning(Rule::Names, &at, problem, fix);
            } else if under == id {
                self.sink.error(
                    Rule::Meaning,
                    &at,
                    format!("page \"{id}\" cannot be its own parent"),
                    "remove \"under\", or name another page",
                );
            } else if let Some(above) = over(under) {
                self.sink.error(
                    Rule::Meaning,
                    &at,
                    format!(
                        "only one page level is allowed. \"{id}\" is under \"{under}\", which is under \"{above}\""
                    ),
                    format!("remove \"under\" from either page or move \"{id}\" to a top-level page"),
                );
            }
        }
    }

    fn rules(&mut self) {
        let mut ids = Vec::new();
        for (i, rule) in items(self.doc.get("rules")).iter().enumerate() {
            let at = format!("rules[{i}]");
            ids.push((join(&at, "id"), text(rule, "id").to_string()));
            if let Some(when) = rule.get("when") {
                widget::rule_condition(
                    when,
                    self.scope,
                    self.scene,
                    &join(&at, "when"),
                    self.used,
                    self.sink,
                );
            }
            self.page(text(rule, "page"), &join(&at, "page"));
        }
        self.unique("rule", &ids);
    }

    /// The cells have to be large enough to hold something.
    fn cells(&mut self) {
        let number = |pointer: &str| {
            self.doc
                .pointer(pointer)
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
        };
        let (width, height) = (number("/size/width"), number("/size/height"));
        let (columns, rows) = (self.grid.0 as f64, self.grid.1 as f64);
        let (gap, pad) = (number("/grid/gap"), number("/grid/pad"));
        if columns < 1.0 || rows < 1.0 {
            return;
        }
        let across = (width - 2.0 * pad - gap * (columns - 1.0)) / columns;
        let down = (height - 2.0 * pad - gap * (rows - 1.0)) / rows;
        if across < MIN_CELL || down < MIN_CELL {
            self.sink.error(
                Rule::Meaning,
                "grid",
                format!("cell size is {across:.1} × {down:.1} px. Minimum width and height are {MIN_CELL} px"),
                "lower \"gap\" or \"pad\", or use fewer columns and rows",
            );
        }
    }

    /// A page of this screen.
    fn page(&mut self, id: &str, at: &str) {
        if let Err((problem, fix)) = self.scene.page(id) {
            self.sink.error(Rule::Names, at, problem, fix);
        }
    }

    /// A name used twice among things that each need their own.
    fn unique(&mut self, noun: &str, found: &[(String, String)]) {
        for (i, (at, id)) in found.iter().enumerate() {
            if let Some((first, _)) = found[..i].iter().find(|(_, other)| other == id) {
                self.sink.error(
                    Rule::Names,
                    at,
                    format!("\"{id}\" is used twice among the {noun}s, first at {first}"),
                    format!("give each {noun} its own id"),
                );
            }
        }
    }

    /// A card, a pinned widget or a rail widget: the widget has to be there, and the card fits it.
    fn card(&mut self, card: &Value, at: &str) {
        let name = card.get("widget").and_then(Value::as_str);
        let Some(name) = name.filter(|_| !crate::limit::is_over()) else {
            return;
        };
        let here = join(at, "widget");
        if let Some(found) = self.part(name, &here, "widget", Level::Error, |k| &k.widgets) {
            let pictures = widget::card(
                found, card, self.scope, self.scene, at, self.used, self.sink,
            );
            for (here, name) in pictures {
                self.picture(&name, &here);
            }
        } else {
            self.touches(card, at);
        }
    }

    /// What a card of a widget that isn't here does by itself. What names the widget's own settings or memory can't be told.
    fn touches(&mut self, card: &Value, at: &str) {
        for key in ["tap", "hold"] {
            let action = card.get(key).filter(|action| {
                let text = action.to_string();
                !["set", "my.", "item."].iter().any(|own| text.contains(own))
            });
            if let Some(action) = action {
                let (scope, scene) = (self.scope, self.scene);
                widget::action(action, scope, scene, &join(at, key), self.used, self.sink);
            }
        }
        let own = |swipe: &Value| {
            let text = swipe.to_string();
            ["set", "my.", "item."].iter().any(|own| text.contains(own))
        };
        if card.get("swipe").is_some_and(|swipe| !own(swipe)) {
            widget::swipe(card, self.scope, self.scene, at, self.used, self.sink);
        }
    }

    /// A part of a package, by its name: gives it when its package is known and has it, and says so when it hasn't. `level` is how bad
    /// that is.
    fn part(
        &mut self,
        name: &str,
        at: &str,
        noun: &str,
        level: Level,
        of: fn(&Known) -> &BTreeMap<String, Value>,
    ) -> Option<&'r Value> {
        let (package, id) = name.split_once('/')?;
        let parts = of(self.scene.uses(package)?);
        let found = parts.get(id);
        if found.is_none() {
            let all: Vec<&str> = parts.keys().map(String::as_str).collect();
            self.sink.add(
                level,
                Rule::Names,
                at,
                format!("{package} has no {noun} called \"{id}\""),
                suggest(id, &all),
            );
        }
        found
    }

    /// A theme, with the palette and options chosen for it.
    fn theme(&mut self, choice: &Value, at: &str) {
        let (name, chosen) = match choice {
            Value::String(name) => (name.as_str(), None),
            other => (text(other, "use"), Some(other)),
        };
        let level = self.scene.around.without_theme();
        let Some(theme) = self.part(name, at, "theme", level, |k| &k.themes) else {
            return;
        };
        let Some(chosen) = chosen else { return };
        if let Some(palette) = chosen.get("palette").and_then(Value::as_str) {
            let all: Vec<&str> = items(theme.get("palettes"))
                .iter()
                .map(|p| text(p, "id"))
                .collect();
            if !all.contains(&palette) {
                self.sink.add(
                    level,
                    Rule::Names,
                    &join(at, "palette"),
                    format!("{name} has no palette called \"{palette}\""),
                    if all.is_empty() {
                        "it has none".to_string()
                    } else {
                        suggest(palette, &all)
                    },
                );
            }
        }
        for (id, value) in chosen
            .get("options")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let here = join(&join(at, "options"), id);
            let options = items(theme.get("options"));
            let Some(option) = options.iter().find(|o| text(o, "id") == id) else {
                let all: Vec<&str> = options.iter().map(|o| text(o, "id")).collect();
                self.sink.add(
                    level,
                    Rule::Names,
                    &here,
                    format!("{name} has no option called \"{id}\""),
                    suggest(id, &all),
                );
                continue;
            };
            let choices: Vec<&Value> = items(option.get("choices"))
                .iter()
                .filter_map(|c| c.get("value"))
                .collect();
            if !choices.is_empty() && !choices.contains(&value) {
                let words: Vec<String> = choices
                    .iter()
                    .map(|c| c.as_str().map_or_else(|| c.to_string(), str::to_string))
                    .collect();
                let wanted: Vec<&str> = words.iter().map(String::as_str).collect();
                self.sink.add(
                    level,
                    Rule::Meaning,
                    &here,
                    format!("{value} is not one of the choices of \"{id}\""),
                    format!("use one of: {}", wanted.join(", ")),
                );
            }
        }
    }

    /// The colours a card has for itself: one can be another of the theme it wears, when the theme writes that.
    fn colors(&mut self, card: &Value, choice: Option<&Value>, at: &str) {
        let Some(own) = card.get("colors").and_then(Value::as_object) else {
            return;
        };
        let name = choice.and_then(|c| c.as_str().or_else(|| c.get("use")?.as_str()));
        let Some((package, id)) = name.and_then(|name| name.split_once('/')) else {
            return;
        };
        let Some(theme) = self.scene.uses(package).and_then(|k| k.themes.get(id)) else {
            return;
        };
        let palette = choice.and_then(|c| c.get("palette")?.as_str());
        for name in contrast::lost(&contrast::nameable(theme, palette), own) {
            self.sink.warning(
                Rule::Roles,
                &join(&join(at, "colors"), &name),
                format!(
                    "unknown colour {} in {package}/{id}. Using the theme colour",
                    own[&name]
                ),
                "use #rrggbb, a colour role or a named theme colour",
            );
        }
    }

    /// Pictures: a file beside the screen has to be there, and a value that a picture follows has to be one.
    fn pictures(&mut self, value: &Value, at: &str) {
        match value {
            Value::Array(all) => {
                for (i, item) in all.iter().enumerate() {
                    self.pictures(item, &format!("{at}[{i}]"));
                }
            }
            Value::Object(map) => {
                for (key, item) in map {
                    let here = join(at, key);
                    // What a card's settings hold is found by the type its widget gives each setting, not by the key.
                    if key == "settings" {
                        continue;
                    }
                    match item
                        .as_str()
                        .filter(|_| matches!(key.as_str(), "picture" | "icon"))
                    {
                        Some(name) => self.picture(name, &here),
                        None => self.pictures(item, &here),
                    }
                }
            }
            _ => {}
        }
    }

    fn picture(&mut self, name: &str, at: &str) {
        // An address can have braces of its own.
        let mut other = Sink::new("");
        for value in uses::followed(name) {
            let sink = if name.starts_with("http") {
                &mut other
            } else {
                &mut *self.sink
            };
            widget::value_name(value, self.scope, self.scene, at, self.used, sink);
        }
        if let Some(file) = name.strip_prefix("files/") {
            if !crate::package::exact_file(self.dir, &format!("files/{file}")) {
                self.sink.error(
                    Rule::Complete,
                    at,
                    format!("there is no file \"{name}\" beside the screen"),
                    "put it in the files folder next to screen.json",
                );
            }
        } else if name.starts_with("mine/") && self.scene.around.closed() {
            self.sink.error(
                Rule::Names,
                at,
                "a package cannot use the user's own pictures",
                "use a file from this screen's files/ folder",
            );
        } else if name.contains("://") {
            match outside::picture(name) {
                Ok(url) => {
                    let host = url.host_str().unwrap_or_default().to_string();
                    let detail = format!("Shows pictures from {host}.");
                    self.used.web(format!("pictures:{host}"), host, detail);
                }
                Err(why) => self.sink.error(
                    Rule::Meaning,
                    at,
                    why,
                    "write it as https://example.com/picture.webp, or put the picture in files/",
                ),
            }
        }
    }

    /// The packages the screen names that aren't there to be looked into, or that it has no right to.
    fn packages(&mut self) {
        let around = self.scene.around;
        for id in self.scene.used() {
            if around.closed() && id == "mine" {
                self.sink.error(
                    Rule::Names,
                    "",
                    "only the user's own screens can use their own widgets, themes, screens and pictures",
                    "use built-in items or items from a required package",
                );
            } else if around.needs.is_some_and(|needs| !needs.contains(&id)) {
                self.sink.error(
                    Rule::Names,
                    "",
                    format!(
                        "the screen uses {id}, which sidegrid.json does not list under \"needs\""
                    ),
                    format!("add {id} to \"needs\": {{ \"packages\": ... }}, or leave it out"),
                );
            } else if !around.packages.iter().any(|k| k.id == id) {
                self.sink.warning(
                    Rule::Names,
                    "",
                    format!("skipped validation of references to {id}. Package unavailable"),
                    "give its folder with --with",
                );
            }
        }
    }
}
