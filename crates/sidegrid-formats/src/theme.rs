//! What a theme.json says that the schema cannot: colours that are roles, names that exist, files that are there.
use crate::bundle;
use crate::explain::{join, suggest};
use crate::finding::{Level, Rule, Sink};
use crate::known::Known;
use crate::names::{list, nearest};
use crate::package::{entries, is_link};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;

/// The colours a theme has to say; the rest comes from Classic.
const NEEDED: [&str; 4] = ["screen", "card", "text", "accent"];

/// More options-and-values than this are not tried.
const MOST_VARIANTS: usize = 200;

/// A text smaller than this against the others is only for the parts that sit beside a number.
const SMALLEST_SCALE: f64 = 0.8;

/// The longest text an option can be, as the format has it for its default and its choices.
const LONGEST_VALUE: usize = 80;

/// The folder of a theme that is about to be worn: its files are listed already, and it isn't looked at.
const WORN: &str = "";

/// What each folder of a theme holds: the names, and whether each is a plain file.
pub(crate) type Listing = BTreeMap<String, Vec<(String, bool)>>;

/// Where a colour is written, whatever the part of the theme.
const COLOUR_KEYS: [&str; 5] = ["fill", "line", "color", "off", "gradient"];

/// `dir` is the theme's folder. `credited` is whether the package's sidegrid.json lists credits, when it has one. `widgets` are
/// the packages whose widgets a theme may pick an arrangement of.
pub fn check(doc: &Value, dir: &Path, credited: Option<bool>, widgets: &[&Known], sink: &mut Sink) {
    run(doc, dir, Listing::new(), credited, widgets, sink, true);
}

fn run(
    doc: &Value,
    dir: &Path,
    listing: Listing,
    credited: Option<bool>,
    widgets: &[&Known],
    sink: &mut Sink,
    variants: bool,
) {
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

    let roles = words("ColorRole");
    let in_palettes: BTreeSet<String> = palettes
        .iter()
        .flat_map(|p| own_names(p.get("colors")))
        .collect();
    let usable = usable(doc);
    let known: BTreeSet<String> = usable.iter().chain(in_palettes.iter()).cloned().collect();
    let mut theme = Theme {
        sink,
        dir,
        roles,
        usable,
        known,
        options: named("options", "id"),
        values: option_values(doc),
        listing,
        boxes: doc
            .get("boxes")
            .and_then(Value::as_object)
            .map(|b| b.keys().cloned().collect())
            .unwrap_or_default(),
        fonts: named("fonts", "name"),
        parts: words("Part"),
        states: words("PartState"),
        pictures: false,
        is_worn: dir.as_os_str() == WORN,
    };

    theme.colors(doc.get("colors"), palettes);
    theme.palettes(doc, palettes);
    theme.options(doc.get("options"));
    theme.braces(doc);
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
    theme.layouts(doc.get("layouts"), widgets);

    if variants {
        crate::contrast::check(doc, theme.sink);
    }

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
    if variants {
        theme.variants(doc, dir, credited, widgets);
    }
}

/// The same for a theme whose options are filled in: there is nothing left to try. `listing` has all of its folders. A file that isn't
/// there is no error here but the only `Rule::Complete` warning: the rest of the theme can be worn without it.
pub(crate) fn check_filled(doc: &Value, listing: Listing, sink: &mut Sink) {
    run(doc, Path::new(WORN), listing, None, &[], sink, false);
}

/// What an option can be, one value at a time.
#[derive(Clone, Default)]
pub(crate) struct Candidates {
    pub(crate) default: Option<Value>,
    choices: Vec<Value>,
    from_palettes: Vec<Value>,
}

impl Candidates {
    /// Whether somebody may choose this: one of its choices, or any number or short text when it has none. It is put into every slot the
    /// theme has for it, so a long one would make the theme as many times longer.
    pub(crate) fn takes(&self, value: &Value) -> bool {
        let is_short = |text: &str| text.chars().count() <= LONGEST_VALUE;
        (value.is_number() || value.as_str().is_some_and(is_short))
            && (self.choices.is_empty() || self.choices.iter().any(|c| is_same(c, value)))
    }

    fn all(&self) -> Vec<&Value> {
        let mut all: Vec<&Value> = Vec::new();
        for v in self
            .default
            .iter()
            .chain(&self.choices)
            .chain(&self.from_palettes)
        {
            if !all.contains(&v) {
                all.push(v);
            }
        }
        all
    }
}

/// 1 and 1.0 are the same.
fn is_same(a: &Value, b: &Value) -> bool {
    a == b || a.as_f64().is_some_and(|x| b.as_f64() == Some(x))
}

pub(crate) fn option_values(doc: &Value) -> BTreeMap<String, Candidates> {
    let mut found: BTreeMap<String, Candidates> = BTreeMap::new();
    for option in doc
        .get("options")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(id) = option.get("id").and_then(Value::as_str) else {
            continue;
        };
        let entry = found.entry(id.to_string()).or_default();
        entry.default = option.get("default").cloned();
        entry.choices = option
            .get("choices")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|c| c.get("value").cloned())
            .collect();
    }
    for palette in doc
        .get("palettes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        for (id, value) in palette
            .get("values")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            if let Some(entry) = found.get_mut(id) {
                entry.from_palettes.push(value.clone());
            }
        }
    }
    found
}

/// The options a theme's texts have a slot for, apart from the options' own definitions.
fn slots_used(doc: &Value) -> BTreeSet<String> {
    fn walk(value: &Value, found: &mut BTreeSet<String>) {
        match value {
            Value::String(text) => {
                let mut rest = text.as_str();
                while let Some((_, after)) = rest.split_once('{') {
                    let Some((name, next)) = after.split_once('}') else {
                        break;
                    };
                    found.insert(name.to_string());
                    rest = next;
                }
            }
            Value::Array(items) => items.iter().for_each(|i| walk(i, found)),
            Value::Object(map) => map.values().for_each(|v| walk(v, found)),
            _ => {}
        }
    }
    let mut found = BTreeSet::new();
    for (key, value) in doc.as_object().into_iter().flatten() {
        if !matches!(key.as_str(), "options" | "palettes") {
            walk(value, &mut found);
        }
    }
    // A palette's colors and values may not hold slots either, but its own texts are looked at too.
    for palette in doc
        .get("palettes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(colors) = palette.get("colors") {
            walk(colors, &mut found);
        }
    }
    found
}

/// Every name a text can be once its slots are filled, one slot at a time. `Err` when a slot's option has no choices to try.
fn expand(values: &BTreeMap<String, Candidates>, name: &str) -> Result<Vec<String>, String> {
    let mut slots = Vec::new();
    let mut rest = name;
    while let Some((_, after)) = rest.split_once('{') {
        let Some((id, next)) = after.split_once('}') else {
            break;
        };
        slots.push(id);
        rest = next;
    }
    if slots.is_empty() {
        return Ok(vec![name.to_string()]);
    }
    let mut names = Vec::new();
    for id in slots {
        let Some(candidates) = values.get(id) else {
            continue;
        };
        if candidates.choices.is_empty() {
            return Err(format!(
                "the option \"{id}\" has no choices, so any text could end up in this name"
            ));
        }
        for value in candidates.all() {
            names.push(
                name.replace(&format!("{{{id}}}"), &as_text(value))
                    .split('{')
                    .enumerate()
                    .map(|(i, part)| match (i, part.split_once('}')) {
                        (0, _) => part.to_string(),
                        (_, Some((other, tail))) => {
                            let text = values
                                .get(other)
                                .and_then(|c| c.default.as_ref())
                                .map_or(format!("{{{other}}}"), as_text);
                            format!("{text}{tail}")
                        }
                        (_, None) => format!("{{{part}"),
                    })
                    .collect::<String>(),
            );
        }
    }
    Ok(names)
}

/// The text a value has in a file name or a longer text.
fn as_text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// The document with every `{id}` replaced: `id` by `value`, the others by their defaults. A text that is only a slot becomes the
/// value itself, so a number stays a number.
pub(crate) fn filled(
    value: &Value,
    id: &str,
    with: &Value,
    values: &BTreeMap<String, Candidates>,
) -> Value {
    let pick = |name: &str| -> Option<&Value> {
        if name == id {
            Some(with)
        } else {
            values.get(name).and_then(|c| c.default.as_ref())
        }
    };
    match value {
        Value::String(text) => {
            if let Some(name) = text.strip_prefix('{').and_then(|t| t.strip_suffix('}'))
                && !name.contains(['{', '}'])
                && let Some(v) = pick(name)
            {
                return v.clone();
            }
            let mut out = String::new();
            let mut rest = text.as_str();
            while let Some((before, after)) = rest.split_once('{') {
                out.push_str(before);
                match after.split_once('}') {
                    Some((name, next)) => {
                        match pick(name) {
                            Some(v) => out.push_str(&as_text(v)),
                            None => out.push_str(&format!("{{{name}}}")),
                        }
                        rest = next;
                    }
                    None => {
                        out.push('{');
                        rest = after;
                    }
                }
            }
            out.push_str(rest);
            Value::String(out)
        }
        Value::Array(items) => {
            Value::Array(items.iter().map(|i| filled(i, id, with, values)).collect())
        }
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), filled(v, id, with, values)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The names of its own colours that a colors map holds: they start with my-.
fn own_names(colors: Option<&Value>) -> BTreeSet<String> {
    colors
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|c| c.keys())
        .filter(|k| k.starts_with("my-"))
        .cloned()
        .collect()
}

/// What a style, a drawing or an effect may use as a colour: the roles and the names the theme's own colors give.
pub(crate) fn usable(doc: &Value) -> BTreeSet<String> {
    let roles = bundle::definition("ColorRole")
        .and_then(|d| d.get("enum"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string);
    roles.chain(own_names(doc.get("colors"))).collect()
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
    /// What each option can be: its default, its choices, and what palettes set it to.
    values: BTreeMap<String, Candidates>,
    /// What each folder of the theme holds, listed once: the name and whether it is a plain file.
    listing: Listing,
    boxes: BTreeSet<String>,
    fonts: Vec<String>,
    parts: Vec<&'static str>,
    states: Vec<&'static str>,
    /// Whether a fill uses a picture.
    pictures: bool,
    /// Whether it is checked for a page that is about to wear it, and not for who makes it.
    is_worn: bool,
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

    /// No value an option takes holds a brace: it would be a slot in what it is put into.
    fn braces(&mut self, doc: &Value) {
        let bad = |v: &Value| v.as_str().is_some_and(|t| t.contains(['{', '}']));
        for (i, option) in doc
            .get("options")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            let at = format!("options[{i}]");
            if option.get("default").is_some_and(bad) {
                self.sink.error(
                    Rule::Names,
                    &join(&at, "default"),
                    "an option's value holds a brace",
                    "write the value without { and }",
                );
            }
            for (j, choice) in option
                .get("choices")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .enumerate()
            {
                if choice.get("value").is_some_and(bad) {
                    self.sink.error(
                        Rule::Names,
                        &format!("{at}.choices[{j}].value"),
                        "an option's value holds a brace",
                        "write the value without { and }",
                    );
                }
            }
        }
        for (i, palette) in doc
            .get("palettes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            for (id, value) in palette
                .get("values")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
            {
                if bad(value) {
                    self.sink.error(
                        Rule::Names,
                        &format!("palettes[{i}].values.{id}"),
                        "a palette's value holds a brace",
                        "write the value without { and }",
                    );
                }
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
            if !choices
                .iter()
                .filter_map(|c| c.get("value"))
                .any(|v| is_same(v, default))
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
                let at = format!("fonts[{i}].file");
                if self
                    .expand(file)
                    .unwrap_or_default()
                    .iter()
                    .any(|n| !n.ends_with(".woff2"))
                {
                    self.sink.error(
                        Rule::Inside,
                        &at,
                        format!("\"{file}\" is not a .woff2 file, and a font is one"),
                        "convert the font to woff2: a .txt is its notice, not a font",
                    );
                }
                self.file("fonts", file, None, &at);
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

    /// The theme again with each option set to each of its values, one at a time: what that makes has to be as valid as what is written.
    fn variants(&mut self, doc: &Value, dir: &Path, credited: Option<bool>, widgets: &[&Known]) {
        let mut seen: BTreeSet<(String, String)> = self
            .sink
            .findings
            .iter()
            .map(|f| (f.at.clone(), f.problem.clone()))
            .collect();
        // Only an option that is used somewhere is tried, and each of its values once.
        let used = slots_used(doc);
        let tries: Vec<(&String, &Value)> = self
            .values
            .iter()
            .filter(|(id, _)| used.contains(*id))
            .flat_map(|(id, c)| c.all().into_iter().map(move |v| (id, v)))
            .collect();
        if tries.len() > MOST_VARIANTS {
            self.sink.error(
                Rule::Meaning,
                "options",
                format!(
                    "the options in use have {} values to try, and a theme may have {MOST_VARIANTS}",
                    tries.len()
                ),
                "take choices away, or use fewer options in the theme",
            );
        }
        // What the options at their defaults already get wrong is not the fault of the option being tried.
        let mut baseline: BTreeSet<(String, String)> = BTreeSet::new();
        let defaults = filled(doc, "", &Value::Null, &self.values);
        let mut tmp = Sink::new(self.sink.file.clone());
        crate::explain::check("Theme", &defaults, &mut tmp);
        let none = Listing::new();
        run(&defaults, dir, none, credited, widgets, &mut tmp, false);
        for f in tmp.findings {
            baseline.insert((f.at.clone(), f.problem.clone()));
            if seen.insert((f.at.clone(), f.problem.clone())) {
                let problem = format!("{} (with the options at their defaults)", f.problem);
                self.sink.add(f.level, f.rule, &f.at, problem, f.fix);
            }
        }
        for (id, value) in tries.into_iter().take(MOST_VARIANTS) {
            let other = filled(doc, id, value, &self.values);
            let mut tmp = Sink::new(self.sink.file.clone());
            crate::explain::check("Theme", &other, &mut tmp);
            let none = Listing::new();
            run(&other, dir, none, credited, widgets, &mut tmp, false);
            for f in tmp.findings {
                let key = (f.at.clone(), f.problem.clone());
                if !baseline.contains(&key) && seen.insert(key) {
                    let problem = format!("{} (when {id} is {})", f.problem, as_text(value));
                    self.sink.add(f.level, f.rule, &f.at, problem, f.fix);
                }
            }
        }
    }

    /// Every name a text can be once its slots are filled, one slot at a time. `Err` when a slot's option has no choices to try.
    fn expand(&self, name: &str) -> Result<Vec<String>, String> {
        expand(&self.values, name)
    }

    /// Each widget a theme picks an arrangement of: it has to be one that is known, and offer that arrangement.
    fn layouts(&mut self, layouts: Option<&Value>, widgets: &[&Known]) {
        for (widget, arrangement) in layouts.and_then(Value::as_object).into_iter().flatten() {
            let at = join("layouts", widget);
            let Some(found) = widgets.iter().find_map(|k| k.widgets.get(widget)) else {
                let ids: Vec<&str> = widgets
                    .iter()
                    .flat_map(|k| k.widgets.keys().map(String::as_str))
                    .collect();
                self.sink.warning(
                    Rule::Names,
                    &at,
                    format!("no widget called \"{widget}\" is known, so its arrangement cannot be picked"),
                    suggest(widget, &ids),
                );
                continue;
            };
            let Some(name) = arrangement.as_str().filter(|n| !n.contains('{')) else {
                continue;
            };
            let offered: Vec<&str> = found
                .get("layouts")
                .and_then(Value::as_object)
                .map(|l| l.keys().map(String::as_str).collect())
                .unwrap_or_default();
            if !offered.contains(&name) {
                let fix = if offered.is_empty() {
                    "this widget offers no other arrangement: take it away".to_string()
                } else {
                    suggest(name, &offered)
                };
                self.sink.warning(
                    Rule::Names,
                    &at,
                    format!("the widget \"{widget}\" has no arrangement called \"{name}\""),
                    fix,
                );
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
            if !matches!(part, "decimals" | "unit")
                && style
                    .pointer("/text/scale")
                    .and_then(Value::as_f64)
                    .is_some_and(|scale| scale < SMALLEST_SCALE)
            {
                self.sink.warning(
                    Rule::Readable,
                    &join(&at, "text.scale"),
                    format!("a scale under {SMALLEST_SCALE} is only for the parts decimals and unit, and this is \"{part}\""),
                    format!("use {SMALLEST_SCALE} or more"),
                );
            }
            self.walk(style, &at, false, part == "bar-fill");
        }
    }

    /// Everything inside: colours, option names, boxes, fonts and files.
    fn walk(&mut self, value: &Value, at: &str, colour: bool, level_ok: bool) {
        if self.sink.stopped() {
            return;
        }
        match value {
            Value::Object(map) => {
                for (key, child) in map {
                    let here = join(at, key);
                    match (key.as_str(), child) {
                        ("use", Value::String(name)) => {
                            self.tokens(name, &here, false);
                            if !self.boxes.contains(name) {
                                let all: Vec<String> = self.boxes.iter().cloned().collect();
                                let fix = suggest_or(name, &all, "add it under boxes");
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
                            let all = self.expand(name).unwrap_or_default();
                            let missing = all.iter().find(|n| {
                                *n != "mono" && !n.contains('{') && !self.fonts.contains(n)
                            });
                            if !name.contains('{') && name != "mono" && !self.fonts.contains(name)
                                || missing.is_some()
                            {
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

    /// Every `{name}` in a string is an option of the theme. In an ornament's words `{widget}` is the card's name and `{n}` its number.
    fn tokens(&mut self, text: &str, at: &str, widget: bool) {
        let mut rest = text;
        while let Some((_, after)) = rest.split_once('{') {
            let Some((name, next)) = after.split_once('}') else {
                break;
            };
            if !(widget && matches!(name, "widget" | "n")) {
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

    /// A file a theme names has to lie in its own folder `sub`, by exactly that name. A slot in the name is allowed when every
    /// value it can have names a file that is there.
    fn file(&mut self, sub: &str, name: &str, extension: Option<&str>, at: &str) {
        if name.contains('{') {
            match self.expand(name) {
                Ok(names) => {
                    for each in names.iter().filter(|n| !n.contains('{')) {
                        self.file(sub, each, extension, at);
                    }
                }
                Err(why) => self.sink.error(
                    Rule::Complete,
                    at,
                    why,
                    "give the option choices, each the name of a file that is there",
                ),
            }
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
        // A folder is listed once for the whole theme.
        if !self.listing.contains_key(sub) {
            let path = self.dir.join(sub);
            let names = if real_folder(&path) {
                entries(&path)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|e| (e.name, !e.folder && !e.link))
                    .collect()
            } else {
                Vec::new()
            };
            self.listing.insert(sub.to_string(), names);
        }
        let found = self.listing[sub]
            .iter()
            .any(|(name, plain)| *name == file && *plain);
        if !found {
            let level = if self.is_worn {
                Level::Warning
            } else {
                Level::Error
            };
            self.sink.add(
                level,
                Rule::Complete,
                at,
                format!("{sub}/{file} is not in the theme's folder, by exactly that name"),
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
pub(crate) fn real_folder(path: &Path) -> bool {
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

/// The drawings a theme names, and those it deals out as gauges.
pub(crate) fn drawings_named(doc: &Value) -> (BTreeSet<String>, BTreeSet<String>) {
    fn collect(value: &Value, found: &mut BTreeSet<String>) {
        match value {
            Value::Object(map) => {
                for (key, child) in map {
                    match (key.as_str(), child) {
                        ("drawing", Value::String(name)) => {
                            found.insert(name.clone());
                        }
                        ("drawing", Value::Array(names)) => {
                            found
                                .extend(names.iter().filter_map(Value::as_str).map(str::to_string));
                        }
                        _ => collect(child, found),
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|i| collect(i, found)),
            _ => {}
        }
    }
    let gauges: BTreeSet<String> = doc
        .pointer("/elements/gauge/vary")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    let mut used = gauges.clone();
    collect(doc, &mut used);
    // A name with a slot in it names every drawing the option can make of it.
    let values = option_values(doc);
    let slotted: Vec<String> = used.iter().filter(|n| n.contains('{')).cloned().collect();
    for name in slotted {
        used.extend(expand(&values, &name).unwrap_or_default());
    }
    (used, gauges)
}
