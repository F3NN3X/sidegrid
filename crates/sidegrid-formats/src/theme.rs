//! What a theme.json says that the schema cannot: colours that are roles, names that exist, files that are there.
use crate::bundle;
use crate::explain::{join, suggest};
use crate::finding::{Rule, Sink};
use crate::names::{list, nearest};
use crate::package::is_link;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;

/// The colours a theme has to say; the rest comes from Classic.
const NEEDED: [&str; 4] = ["screen", "card", "text", "accent"];

/// Where a colour is written, whatever the part of the theme.
const COLOUR_KEYS: [&str; 5] = ["fill", "line", "color", "off", "gradient"];

/// `dir` is the theme's folder. `credited` is whether the package's sidegrid.json lists credits, when it has one.
pub fn check(doc: &Value, dir: &Path, credited: Option<bool>, sink: &mut Sink) {
    let words = |title: &str| -> Vec<&'static str> {
        bundle::definition(title)
            .and_then(|d| d.get("enum"))
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default()
    };
    let named = |key: &str, field: &str| -> Vec<String> {
        doc.get(key)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|o| o.get(field).and_then(Value::as_str))
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    let palettes: &[Value] = doc
        .get("palettes")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice);

    let mine = |colors: Option<&Value>| -> BTreeSet<String> {
        colors
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|c| c.keys())
            .filter(|k| k.starts_with("my-"))
            .cloned()
            .collect()
    };
    let roles = words("ColorRole");
    let base = mine(doc.get("colors"));
    let in_palettes: BTreeSet<String> = palettes
        .iter()
        .flat_map(|p| mine(p.get("colors")))
        .collect();
    let usable: BTreeSet<String> = roles
        .iter()
        .map(|r| r.to_string())
        .chain(base.iter().cloned())
        .collect();
    let known: BTreeSet<String> = usable.iter().chain(in_palettes.iter()).cloned().collect();
    let mut theme = Theme {
        sink,
        dir,
        roles,
        usable,
        known,
        options: named("options", "id"),
        boxes: doc
            .get("boxes")
            .and_then(Value::as_object)
            .map(|b| b.keys().cloned().collect())
            .unwrap_or_default(),
        fonts: named("fonts", "name"),
        parts: words("Part"),
        states: words("PartState"),
        pictures: false,
    };

    theme.colors(doc.get("colors"), palettes);
    theme.palettes(doc, palettes);
    theme.options(doc.get("options"));
    theme.boxes(doc.get("boxes"));
    theme.fonts(doc.get("fonts"));

    for (key, value) in doc.as_object().into_iter().flatten() {
        match key.as_str() {
            "format" | "title" | "about" | "colors" | "palettes" | "options" | "fonts" => {}
            "styles" => theme.styles(value),
            _ => theme.walk(value, key, false, false),
        }
    }
    if let Some(drawings) = doc
        .pointer("/elements/gauge/vary")
        .and_then(Value::as_array)
    {
        for (i, name) in drawings.iter().filter_map(Value::as_str).enumerate() {
            theme.file(
                "drawings",
                name,
                Some(".svg"),
                &format!("elements.gauge.vary[{i}]"),
            );
        }
    }
    theme.walk_effects(doc.pointer("/effects/own"));

    let has_fonts = !theme.fonts.is_empty();
    let has_images = theme.pictures
        || (real_folder(&dir.join("images"))
            && fs::read_dir(dir.join("images")).is_ok_and(|mut d| d.next().is_some()));
    if credited == Some(false) && (has_fonts || has_images) {
        let what = if has_fonts { "fonts" } else { "pictures" };
        theme.sink.warning(
            Rule::Credit,
            if has_fonts { "fonts" } else { "" },
            format!("this theme uses {what} made by others, and the package names no credits"),
            "add \"credits\" to sidegrid.json, each with its licence",
        );
    }
}

struct Theme<'a> {
    sink: &'a mut Sink,
    dir: &'a Path,
    roles: Vec<&'static str>,
    /// The roles and the names the base colors give: what a style may use.
    usable: BTreeSet<String>,
    /// Those and the names only a palette gives.
    known: BTreeSet<String>,
    options: Vec<String>,
    boxes: Vec<String>,
    fonts: Vec<String>,
    parts: Vec<&'static str>,
    states: Vec<&'static str>,
    /// Whether a fill uses a picture.
    pictures: bool,
}

impl Theme<'_> {
    /// Under colors: the four that are needed, and no colour that points at an unknown one or in a circle.
    fn colors(&mut self, colors: Option<&Value>, palettes: &[Value]) {
        let Some(base) = colors.and_then(Value::as_object) else {
            return;
        };
        for need in NEEDED {
            if !base.contains_key(need) {
                self.sink.error(
                    Rule::Complete,
                    "colors",
                    format!("colors has no \"{need}\""),
                    format!("add \"{need}\": a theme needs {}", NEEDED.join(", ")),
                );
            }
        }
        self.colour_map(base, "colors", false);
        self.circles(base, "colors");
        for (i, palette) in palettes.iter().enumerate() {
            let Some(own) = palette.get("colors").and_then(Value::as_object) else {
                continue;
            };
            let at = format!("palettes[{i}].colors");
            self.colour_map(own, &at, true);
            let mut merged = base.clone();
            merged.extend(own.iter().map(|(k, v)| (k.clone(), v.clone())));
            self.circles(&merged, &at);
        }
    }

    fn colour_map(&mut self, colors: &Map<String, Value>, at: &str, palette: bool) {
        for (key, source) in colors {
            let here = join(at, key);
            let names: Vec<(&str, String)> = match source {
                Value::String(name) => vec![(name, here.clone())],
                Value::Object(mix) => ["from", "toward"]
                    .iter()
                    .filter_map(|k| Some((mix.get(*k)?.as_str()?, join(&here, k))))
                    .collect(),
                _ => Vec::new(),
            };
            for (name, place) in names.into_iter().filter(|(n, _)| !n.starts_with('#')) {
                let allowed = if palette { &self.known } else { &self.usable };
                if !allowed.contains(name) {
                    self.unknown_colour(name, &place);
                }
            }
        }
    }

    fn circles(&mut self, colors: &Map<String, Value>, at: &str) {
        let graph: BTreeMap<String, Vec<String>> = colors
            .iter()
            .map(|(key, source)| {
                let uses = match source {
                    Value::String(name) => vec![name.clone()],
                    Value::Object(mix) => ["from", "toward"]
                        .iter()
                        .filter_map(|k| mix.get(*k)?.as_str().map(str::to_string))
                        .collect(),
                    _ => Vec::new(),
                };
                (key.clone(), uses)
            })
            .collect();
        for cycle in find_cycles(&graph) {
            self.sink.error(
                Rule::Meaning,
                &join(at, &cycle[0]),
                format!(
                    "\"{}\" ends up pointing at itself: {}",
                    cycle[0],
                    way_round(&cycle)
                ),
                "give one of them a colour of its own",
            );
        }
    }

    fn palettes(&mut self, doc: &Value, palettes: &[Value]) {
        let mut ids: Vec<&str> = doc
            .get("palette")
            .and_then(Value::as_str)
            .into_iter()
            .collect();
        for (i, palette) in palettes.iter().enumerate() {
            if let Some(id) = palette.get("id").and_then(Value::as_str) {
                if ids.contains(&id) {
                    self.sink.error(
                        Rule::Names,
                        &format!("palettes[{i}].id"),
                        format!("\"{id}\" is used for two palettes"),
                        "give each palette its own id",
                    );
                }
                ids.push(id);
            }
            for name in palette
                .get("values")
                .and_then(Value::as_object)
                .into_iter()
                .flat_map(|v| v.keys())
            {
                self.option(name, &join(&format!("palettes[{i}].values"), name));
            }
        }
    }

    fn options(&mut self, options: Option<&Value>) {
        for (i, option) in options
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            let (Some(default), Some(choices)) = (
                option.get("default"),
                option.get("choices").and_then(Value::as_array),
            ) else {
                continue;
            };
            let same =
                |a: &Value, b: &Value| a == b || a.as_f64().is_some_and(|x| b.as_f64() == Some(x));
            if !choices
                .iter()
                .filter_map(|c| c.get("value"))
                .any(|v| same(v, default))
            {
                self.sink.error(
                    Rule::Meaning,
                    &format!("options[{i}].default"),
                    format!("the default {default} is not one of the choices"),
                    "make it the value of one of them",
                );
            }
        }
    }

    fn boxes(&mut self, boxes: Option<&Value>) {
        let Some(boxes) = boxes.and_then(Value::as_object) else {
            return;
        };
        let graph: BTreeMap<String, Vec<String>> = boxes
            .iter()
            .map(|(name, def)| {
                let mut used = Vec::new();
                uses(def, &mut used);
                (name.clone(), used)
            })
            .collect();
        for cycle in find_cycles(&graph) {
            self.sink.error(
                Rule::Meaning,
                &join("boxes", &cycle[0]),
                format!(
                    "the box \"{}\" ends up using itself: {}",
                    cycle[0],
                    way_round(&cycle)
                ),
                "take \"use\" out of one of them",
            );
        }
    }

    fn fonts(&mut self, fonts: Option<&Value>) {
        for (i, font) in fonts
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            if let Some(file) = font.get("file").and_then(Value::as_str) {
                self.file("fonts", file, None, &format!("fonts[{i}].file"));
            }
        }
    }

    fn walk_effects(&mut self, own: Option<&Value>) {
        for (i, effect) in own
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            if let Some(file) = effect.get("file").and_then(Value::as_str) {
                self.file("effects", file, None, &format!("effects.own[{i}].file"));
            }
        }
    }

    /// Each key of styles is a part, with the states it counts in.
    fn styles(&mut self, styles: &Value) {
        for (key, style) in styles.as_object().into_iter().flatten() {
            let at = join("styles", key);
            let segments: Vec<&str> = key.split(':').collect();
            if segments.len() > 3 {
                self.sink.error(
                    Rule::Format,
                    &at,
                    format!("\"{key}\" names more than two states"),
                    "a style is part, part:state or part:state:state",
                );
            }
            let part = segments[0];
            if !self.parts.contains(&part) {
                let fix = suggest(part, &self.parts);
                self.sink
                    .error(Rule::Names, &at, format!("no part called \"{part}\""), fix);
            }
            for state in segments.iter().skip(1) {
                if !self.states.contains(state) {
                    let fix = suggest(state, &self.states);
                    self.sink.error(
                        Rule::Names,
                        &at,
                        format!("no state called \"{state}\""),
                        fix,
                    );
                }
            }
            if style.get("vary").is_some() && part != "card" {
                self.sink.error(
                    Rule::Meaning,
                    &join(&at, "vary"),
                    format!("only the card can vary, and this is \"{part}\""),
                    "move \"vary\" to the card's style",
                );
            }
            self.walk(style, &at, false, part == "bar-fill");
        }
    }

    /// Everything inside: colours, option names, boxes, fonts and files.
    fn walk(&mut self, value: &Value, at: &str, colour: bool, level_ok: bool) {
        match value {
            Value::Object(map) => {
                for (key, child) in map {
                    let here = join(at, key);
                    match (key.as_str(), child) {
                        ("use", Value::String(name)) => {
                            self.tokens(name, &here, false);
                            if !self.boxes.contains(name) {
                                let fix = suggest_or(name, &self.boxes, "add it under boxes");
                                self.sink.error(
                                    Rule::Names,
                                    &here,
                                    format!("no box called \"{name}\""),
                                    fix,
                                );
                            }
                        }
                        ("font", Value::String(name)) => {
                            self.tokens(name, &here, false);
                            if name != "mono" && !self.fonts.contains(name) {
                                let fix = suggest_or(
                                    name,
                                    &self.fonts,
                                    "add it under fonts, or use \"mono\"",
                                );
                                self.sink.error(
                                    Rule::Names,
                                    &here,
                                    format!("no font called \"{name}\""),
                                    fix,
                                );
                            }
                        }
                        ("drawing", Value::String(name)) => {
                            self.tokens(name, &here, false);
                            self.file("drawings", name, Some(".svg"), &here)
                        }
                        ("drawing", Value::Array(names)) => {
                            for (i, name) in names.iter().filter_map(Value::as_str).enumerate() {
                                let place = format!("{here}[{i}]");
                                self.tokens(name, &place, false);
                                self.file("drawings", name, Some(".svg"), &place);
                            }
                        }
                        ("image", Value::String(name)) => {
                            self.pictures = true;
                            self.tokens(name, &here, false);
                            self.file("images", name, None, &here);
                        }
                        // An ornament's words may name the card.
                        ("text", Value::String(text)) => self.tokens(text, &here, true),
                        _ => self.walk(child, &here, COLOUR_KEYS.contains(&key.as_str()), level_ok),
                    }
                }
            }
            Value::Array(items) => {
                for (i, item) in items.iter().enumerate() {
                    self.walk(item, &format!("{at}[{i}]"), colour, level_ok);
                }
            }
            Value::String(text) => {
                if colour {
                    self.colour(text, at, level_ok);
                }
                self.tokens(text, at, false);
            }
            _ => {}
        }
    }

    /// A role, one of your names or an option, perhaps with a share: accent/40.
    fn colour(&mut self, text: &str, at: &str, level_ok: bool) {
        if text.starts_with('#') {
            self.sink.warning(
                Rule::Roles,
                at,
                format!("\"{text}\" is a colour written out, and that belongs under colors only"),
                "name it under colors, such as \"my-brass\", and use the name here",
            );
            return;
        }
        let (base, share) = match text.rsplit_once('/') {
            Some((base, share)) => (base, Some(share)),
            None => (text, None),
        };
        // What is in braces is an option, and `tokens` says whether there is one.
        if let Some(share) =
            share.filter(|s| !s.starts_with('{') && !s.parse::<u8>().is_ok_and(|n| n <= 100))
        {
            self.sink.error(
                Rule::Roles,
                at,
                format!("the share \"{share}\" is not a number from 0 to 100"),
                "write it as accent/40",
            );
        }
        if base.starts_with('{') {
        } else if base == "level" {
            if !level_ok {
                self.sink.error(
                    Rule::Roles,
                    at,
                    "\"level\" is the colour of the reading, and only where a value is drawn",
                    "use it for bar-fill, or in a drawing; elsewhere name a role",
                );
            }
        } else if self.known.contains(base) && !self.usable.contains(base) {
            self.sink.error(
                Rule::Roles,
                at,
                format!("\"{base}\" exists only in a palette, and a palette only changes colours"),
                format!("add \"{base}\" under the theme's own colors"),
            );
        } else if !self.usable.contains(base) {
            self.unknown_colour(base, at);
        }
    }

    fn unknown_colour(&mut self, name: &str, at: &str) {
        let fix = match nearest(name, self.usable.iter().map(String::as_str)) {
            Some(near) => format!("did you mean \"{near}\"?"),
            None if name.starts_with("my-") => format!("add \"{name}\" under colors"),
            None => format!(
                "use a role ({}), or a name of your own that starts with my- and is under colors",
                list(self.roles.iter().copied())
            ),
        };
        self.sink
            .error(Rule::Roles, at, format!("\"{name}\" is not a colour"), fix);
    }

    /// Every `{name}` in a string is an option of the theme. In an ornament's words `{widget}` is the card's name.
    fn tokens(&mut self, text: &str, at: &str, widget: bool) {
        let mut rest = text;
        while let Some((_, after)) = rest.split_once('{') {
            let Some((name, next)) = after.split_once('}') else {
                break;
            };
            if !(widget && name == "widget") {
                self.option(name, at);
            }
            rest = next;
        }
    }

    fn option(&mut self, name: &str, at: &str) {
        if !self.options.iter().any(|o| o == name) {
            let fix = suggest_or(name, &self.options, "add it under options");
            self.sink
                .error(Rule::Names, at, format!("no option called \"{name}\""), fix);
        }
    }

    /// A file a theme names has to lie in its own folder `sub`.
    fn file(&mut self, sub: &str, name: &str, extension: Option<&str>, at: &str) {
        if name.contains('{') {
            return;
        }
        if name.is_empty() || name.contains(['/', '\\', ':']) || name.contains("..") {
            self.sink.error(
                Rule::Inside,
                at,
                format!("\"{name}\" is not a file name: it has to be a file in {sub}/"),
                "use the name of a file in that folder",
            );
            return;
        }
        let file = format!("{name}{}", extension.unwrap_or(""));
        let found = real_folder(&self.dir.join(sub))
            && fs::symlink_metadata(self.dir.join(sub).join(&file))
                .is_ok_and(|m| m.is_file() && !is_link(&m));
        if !found {
            self.sink.error(
                Rule::Complete,
                at,
                format!("{sub}/{file} is not in the theme's folder"),
                format!("add the file, or name another one in {sub}/"),
            );
        }
    }
}

fn suggest_or(name: &str, known: &[String], otherwise: &str) -> String {
    let known: Vec<&str> = known.iter().map(String::as_str).collect();
    match nearest(name, known.iter().copied()) {
        Some(near) => format!("did you mean \"{near}\"?"),
        None => otherwise.to_string(),
    }
}

/// Every box a box starts from, at any depth.
fn uses(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                match (key.as_str(), child) {
                    ("use", Value::String(name)) => found.push(name.clone()),
                    _ => uses(child, found),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|i| uses(i, found)),
        _ => {}
    }
}

/// Whether this is a folder and not a link to one.
fn real_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !is_link(&m))
}

/// The way round a circle, short enough to read.
fn way_round(cycle: &[String]) -> String {
    const SHOWN: usize = 8;
    let mut way = cycle
        .iter()
        .take(SHOWN)
        .cloned()
        .collect::<Vec<_>>()
        .join(" -> ");
    if cycle.len() > SHOWN {
        way.push_str(" -> ...");
    }
    way
}

/// Each circle in a graph of names that point at each other, once, as the way round it. Walks with a stack of its
/// own, so a chain of any length is fine.
fn find_cycles(graph: &BTreeMap<String, Vec<String>>) -> Vec<Vec<String>> {
    let mut found = Vec::new();
    let mut done: HashSet<&str> = HashSet::new();
    for start in graph.keys() {
        if done.contains(start.as_str()) {
            continue;
        }
        // The names on the way, each with how many of its edges are gone through, and where each lies on it.
        let mut path: Vec<(&str, usize)> = vec![(start, 0)];
        let mut place: HashMap<&str, usize> = HashMap::from([(start.as_str(), 0)]);
        while let Some(&(node, next)) = path.last() {
            let edges = graph.get(node).map_or(&[][..], Vec::as_slice);
            let Some(target) = edges.get(next) else {
                done.insert(node);
                place.remove(node);
                path.pop();
                continue;
            };
            if let Some(last) = path.last_mut() {
                last.1 += 1;
            }
            if !graph.contains_key(target) || done.contains(target.as_str()) {
                continue;
            }
            match place.get(target.as_str()) {
                Some(&at) => {
                    let mut cycle: Vec<String> =
                        path[at..].iter().map(|(n, _)| n.to_string()).collect();
                    cycle.push(target.clone());
                    found.push(cycle);
                }
                None => {
                    place.insert(target, path.len());
                    path.push((target, 0));
                }
            }
        }
    }
    found
}
