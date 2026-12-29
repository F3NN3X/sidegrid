//! What a widget.json says that the schema cannot: that every name is a value there is, and the element can use it.
mod actions;
mod card;
mod details;
mod elements;
mod info;
mod resolve;
mod settings;
mod typed;
mod uses;
mod web;
mod zones;

use crate::explain::join;
use crate::finding::{Level, Rule, Sink};
use crate::names::{PLUGIN, Scope, nearest};
use crate::package::embedded_known;
use crate::screen::Scene;
use crate::used::Used;
pub(crate) use actions::RUN;
pub(crate) use card::{
    action, alert_condition, alert_template, card, condition, element, island_value,
    moment_condition, rule_condition, swipe, template, value_name,
};
use info::Info;
use resolve::Frame;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::Path;
pub(crate) use uses::{given, uses};

/// `plugin`: the package has a plugin, whose values a widget without a `source` reads as `this.`.
pub fn check(
    doc: &Value,
    dir: &Path,
    scope: &Scope<'_>,
    plugin: bool,
    used: &mut Used,
    sink: &mut Sink,
) {
    let named = doc.get("source").and_then(Value::as_str);
    let source = named.or(plugin.then_some(PLUGIN));
    if let Some(id) = named.filter(|id| scope.is_absent(id)) {
        sink.add(
            Level::Note,
            Rule::Names,
            "source",
            format!("cannot validate readings from unavailable source {id}"),
            "reinstall the package or choose another source",
        );
    } else if let Some(id) = named.filter(|id| !scope.has_source(id)) {
        sink.error(
            Rule::Names,
            "source",
            format!("Sidegrid has no source called \"{id}\""),
            "name one of Sidegrid's own sources, such as weather",
        );
    }
    let source_missing = named.is_some_and(|id| !scope.has_source(id));
    let scope = scope.with_source(source);
    let mut check = Check::start(
        &scope,
        sink,
        used,
        doc,
        source_missing,
        plugin && named.is_none(),
    );
    check.declare(doc);
    let name = dir.file_name().unwrap_or_default();
    check.widget = Some(name.to_string_lossy().to_string());
    check.typed_by_type(doc, "");
    check.condition_slot(doc, "needs");
    if doc.get("needs").is_some() && doc.get("idle").is_none() {
        check.sink.error(
            Rule::Complete,
            "needs",
            "add content to show when the \"needs\" condition is false",
            "add \"idle\": what to say then",
        );
    }
    for key in ["idle", "hint"] {
        if let Some(text) = doc.get(key).and_then(Value::as_str) {
            check.template(text, key);
        }
    }
    check.decides(doc);
    check.counts(doc);
    check.size(doc);
    check.settings(doc);
    check.presets(doc);
    check.script(doc, dir);
    if let Some(backdrop) = doc.get("backdrop") {
        check.backdrop(backdrop, "backdrop");
    }
    if let Some(sky) = doc.get("sky") {
        check.sky(sky, "sky");
    }
    if let Some(view) = doc.get("view") {
        check.arrangement(view, "view");
    }
    for (name, layout) in doc
        .get("layouts")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        check.arrangement(layout, &join("layouts", name));
    }
    check.picks(doc);
    check.details(doc);
    if let Some(whole) = doc.as_object() {
        let words = ["capsule", "flush"];
        check.word_or_name(
            whole,
            "shape",
            &words,
            "is a word for the shape of a card",
            "",
        );
    }
    uses::kept(&mut check, doc);
    if !check.script {
        check.unused(doc);
    }
}

impl Check<'_> {
    /// The size it looks its best in is never less than the least it is made for.
    fn size(&mut self, doc: &Value) {
        for side in ["width", "height"] {
            let of = |which: &str| {
                doc.pointer(&format!("/size/{which}/{side}"))
                    .and_then(Value::as_f64)
            };
            if let (Some(min), Some(usual)) = (of("min"), of("usual"))
                && usual < min
            {
                self.sink.error(
                    Rule::Meaning,
                    &format!("size.usual.{side}"),
                    format!("the usual {side} ({usual}) is less than the least ({min})"),
                    "make \"usual\" at least as large as \"min\"",
                );
            }
        }
    }
}

/// Whether this is Sidegrid's own Web page widget, and nothing that only looks like it.
fn is_web_page(doc: &Value) -> bool {
    let own = || embedded_known().widgets.get("web-page");
    doc.pointer("/view/keep").is_some() && own() == Some(doc)
}

fn strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect()
}

/// What a widget has declared, and where the walk through it has got to.
struct Check<'a> {
    scope: &'a Scope<'a>,
    sink: &'a mut Sink,
    reach: &'a mut Used,
    /// The text settings that start empty, which is how a web address is left to the user.
    empty_text: HashSet<String>,
    /// The values of each choice setting that has its options written out.
    choices: HashMap<String, Vec<String>>,
    /// What a text setting is set to by its default and by each preset, which a page it shows can come from.
    set_values: HashMap<String, Vec<String>>,
    several: bool,
    /// `this.` is the package's plugin.
    own_plugin: bool,
    /// How many repeats over `connections` the walk is inside.
    per_connection: usize,
    /// The same with those over a list of the widget's source: each of its rows is from one connection too.
    of_one: usize,
    /// The source the widget names is not one there is, which has been said.
    source_missing: bool,
    script: bool,
    draws: Vec<String>,
    /// Settings by id, with the words of a choice written out, made safe to build a name from.
    settings: HashMap<String, (Info, Option<Vec<String>>, String)>,
    /// The choices whose Auto is the row that a value names: what they come out as is another one when that changes.
    autos: HashSet<String>,
    /// The choices whose options come from a list.
    of_lists: HashSet<String>,
    my: HashMap<String, Info>,
    /// The lists being walked, the innermost last.
    frames: Vec<Frame>,
    /// `set.id` and `my.id` read anywhere.
    used: HashSet<String>,
    /// Where each element id and each optional name was first used in the arrangement being walked.
    ids: HashMap<String, String>,
    optional: HashMap<String, String>,
    /// Set when the walk is over what an alert says: its conditions may ask for a change, and its text may use `alert.` and,
    /// when the alert is for a notification (the value), `notice.`.
    alerts: Option<bool>,
    /// It may ask what has just changed: an alert, or a rule of the island that shows for some seconds.
    happens: bool,
    /// The server decides by it: a rule, an alert or a rule of the island.
    decides: bool,
    /// It is outside any card: a badge, a key of the rail or the island, which are there on every page.
    is_beside: bool,
    /// Set when the widget is a card on a screen: what the screen holds, and where it is.
    scene: Option<&'a Scene<'a>>,
    /// Set when the walk is over a card with its settings filled in, to know what it uses: what each setting is.
    chosen: Option<HashMap<String, Value>>,
    /// What a name stands for as a whole, as in `{my.shown}`.
    whole: HashSet<String>,
    /// The widget's name, when it is one of the package being checked and not a card's.
    widget: Option<String>,
    /// The settings of it that can hold any text.
    open: HashSet<String>,
    /// It is the one widget that may keep the user signed in to a site.
    keeps: bool,
}

impl<'a> Check<'a> {
    /// A walk through a widget that has not started: nothing declared yet.
    fn start(
        scope: &'a Scope<'a>,
        sink: &'a mut Sink,
        reach: &'a mut Used,
        doc: &Value,
        source_missing: bool,
        own_plugin: bool,
    ) -> Self {
        Self {
            scope,
            sink,
            reach,
            empty_text: HashSet::new(),
            choices: HashMap::new(),
            set_values: HashMap::new(),
            source_missing,
            several: doc.get("several") == Some(&Value::Bool(true)),
            own_plugin,
            per_connection: 0,
            of_one: 0,
            script: doc.get("script").is_some(),
            draws: strings(doc.get("draws")),
            settings: HashMap::new(),
            autos: HashSet::new(),
            of_lists: HashSet::new(),
            my: HashMap::new(),
            frames: Vec::new(),
            used: HashSet::new(),
            ids: HashMap::new(),
            optional: HashMap::new(),
            alerts: None,
            happens: false,
            decides: false,
            is_beside: false,
            scene: None,
            chosen: None,
            whole: HashSet::new(),
            widget: None,
            open: HashSet::new(),
            keeps: is_web_page(doc),
        }
    }
}

impl Check<'_> {
    /// The settings and what `my` holds, so every name can be looked up.
    fn declare(&mut self, doc: &Value) {
        for setting in doc
            .get("settings")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(id) = setting.get("id").and_then(Value::as_str) else {
                continue;
            };
            if let Some(text) = setting
                .get("default")
                .and_then(Value::as_str)
                .filter(|t| !t.is_empty())
            {
                self.set_values
                    .entry(id.to_string())
                    .or_default()
                    .push(text.to_string());
            }
            if setting.get("type").and_then(Value::as_str) == Some("text")
                && setting
                    .get("default")
                    .and_then(Value::as_str)
                    .is_none_or(str::is_empty)
            {
                self.empty_text.insert(id.to_string());
            }
            // Every option is something the setting can be. Options from a list can be anything, which the empty text says.
            let options = setting.get("options").and_then(Value::as_array);
            let mut can_be: Vec<String> = options
                .into_iter()
                .flatten()
                .filter_map(|o| o.get("value"))
                .map(plain)
                .filter(|t| !t.is_empty())
                .collect();
            if setting.get("auto").is_some_and(Value::is_string) {
                self.autos.insert(id.to_string());
            }
            if setting.get("from").is_some() {
                self.of_lists.insert(id.to_string());
                can_be.push(String::new());
            }
            if !can_be.is_empty() {
                self.set_values
                    .entry(id.to_string())
                    .or_default()
                    .extend(can_be);
            }
            if let Some(all) = options {
                self.choices.insert(
                    id.to_string(),
                    all.iter()
                        .filter_map(|o| o.get("value"))
                        .map(plain)
                        .collect(),
                );
            }
            let options = setting.get("options").and_then(Value::as_array).map(|all| {
                all.iter()
                    .filter_map(|o| o.get("value"))
                    .map(|v| safe(&plain(v)))
                    .collect()
            });
            self.settings.entry(id.to_string()).or_insert((
                Info::of_setting(setting),
                options,
                setting
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            ));
        }
        for preset in doc
            .get("presets")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            for (id, value) in preset
                .get("settings")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
            {
                if let Some(text) = value.as_str().filter(|t| !t.is_empty()) {
                    self.set_values
                        .entry(id.clone())
                        .or_default()
                        .push(text.to_string());
                }
            }
        }
        for (id, start) in doc
            .get("my")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            self.my.insert(id.clone(), Info::of_memory(start));
        }
        let counts = doc.get("counts").and_then(Value::as_object);
        for id in counts.into_iter().flat_map(|counts| counts.keys()) {
            self.my.insert(id.clone(), Info::new(info::Kind::Number));
        }
    }

    /// An arrangement of elements: ids and optional names are unique inside it.
    fn arrangement(&mut self, element: &Value, at: &str) {
        self.ids.clear();
        self.optional.clear();
        self.element(element, at);
    }

    /// A warning for what is declared and never read.
    fn unused(&mut self, doc: &Value) {
        let mut said = Vec::new();
        for (i, setting) in doc
            .get("settings")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            if let Some(id) = setting.get("id").and_then(Value::as_str)
                && !self.used.contains(&format!("set.{id}"))
            {
                said.push((
                    format!("settings[{i}]"),
                    format!("the setting \"{id}\" is never used"),
                    format!("read it as set.{id}, or remove it"),
                ));
            }
        }
        for id in self.my.keys() {
            if !self.used.contains(&format!("my.{id}")) {
                said.push((
                    join("my", id),
                    format!("\"my.{id}\" is never read"),
                    "read it somewhere, or remove it".to_string(),
                ));
            }
        }
        let picked: Vec<&str> = doc
            .get("pick")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|p| p.get("use").and_then(Value::as_str))
            .collect();
        for name in doc
            .get("layouts")
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|l| l.keys())
        {
            if !picked.contains(&name.as_str()) {
                said.push((
                    join("layouts", name),
                    format!("the layout \"{name}\" is never picked"),
                    "add it to \"pick\", or remove it".to_string(),
                ));
            }
        }
        said.sort();
        for (at, problem, fix) in said {
            self.sink.warning(Rule::Meaning, &at, problem, fix);
        }
    }

    /// The nearest of some words as the fix for one that is not among them.
    fn fix_for(word: &str, words: &[&str]) -> String {
        match nearest(word, words.iter().copied()) {
            Some(near) => format!("did you mean \"{near}\"?"),
            None if words.is_empty() => "there are none yet".to_string(),
            None => format!("use one of: {}", crate::names::list(words.iter().copied())),
        }
    }
}

/// A value as the words it is written with: a choice may have numbers.
pub(crate) fn plain(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// A word made safe to be one part of a name: small letters and digits, every other character a dash.
pub(crate) fn safe(word: &str) -> String {
    word.to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() {
                c
            } else {
                '-'
            }
        })
        .collect()
}
