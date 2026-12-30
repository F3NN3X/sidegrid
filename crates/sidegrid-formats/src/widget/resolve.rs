//! Names, templates and conditions: what each name stands for, where it is known, and what is said when it is not.
use super::Check;
use super::info::{Info, Kind};
use crate::bundle;
use crate::explain::{join, suggest};
use crate::finding::Rule;
use crate::names::{Scope, Slot, is_microphone, list, nearest, only_on_a_page, safe, slots};
use crate::used::Typed;
use serde_json::Value;

/// More than this many options to fill into one name are not tried one by one.
const MOST_COMBINATIONS: usize = 64;

/// The list being walked, as `item` stands for one of its items.
#[derive(Clone)]
pub(super) enum Frame {
    /// Items with fields, with the setting that has them when it is one.
    Rows(Info, Option<String>),
    /// Items that are only a picked value or word, with the setting they are picked in when it is one.
    Plain(Option<String>),
    /// A list that could be anything.
    Open,
}

impl Frame {
    pub(super) fn of(list: &Info, name: &str) -> Self {
        let setting = name.strip_prefix("set.").map(str::to_string);
        match (&list.kind, &list.fields) {
            (Kind::List, Some(_)) => Self::Rows(list.clone(), setting),
            (Kind::List, None) => Self::Plain(setting),
            _ => Self::Open,
        }
    }
}

/// Why a name is not known: it has a fix of its own, or there are names to suggest instead.
enum Miss {
    /// Said already, where the cause is.
    Silent,
    Say(String),
    Near(Vec<String>),
}

impl Check<'_> {
    /// The value a name stands for, or none after saying there is no such value.
    pub(super) fn name(&mut self, raw: &str, at: &str) -> Option<Info> {
        self.name_in(raw, at, &[])
    }

    /// As `name`, where a few other words are also fine and are suggested too.
    pub(super) fn name_in(&mut self, raw: &str, at: &str, words: &[&str]) -> Option<Info> {
        let (name, summary) = split_summary(raw);
        if is_microphone(name) && (self.decides || self.is_beside || self.alerts.is_some()) {
            self.sink.error(
                Rule::Meaning,
                at,
                "microphone audio is available only on cards. Rules, alerts, badges and the island cannot use it",
                "show it in a widget on a page",
            );
            return None;
        }
        if name.contains(['{', '}']) {
            return self.filled(name, summary, at);
        }
        if self.is_kept_back(name, at) {
            return None;
        }
        let info = match self.lookup(name) {
            Ok(info) => info,
            Err(miss) => {
                let fix = match miss {
                    Miss::Silent => return None,
                    Miss::Say(fix) => fix,
                    Miss::Near(mut wanted) => {
                        wanted.extend(words.iter().map(|w| w.to_string()));
                        let wanted: Vec<&str> = wanted.iter().map(String::as_str).collect();
                        match nearest(name, wanted.iter().copied()) {
                            Some(near) => format!("did you mean \"{near}\"?"),
                            None if words.is_empty() => {
                                format!("use one of: {}", list(wanted.iter().copied()))
                            }
                            None => format!(
                                "use a word for a state ({}), or one of: {}",
                                list(words.iter().copied()),
                                list(wanted.iter().copied().filter(|w| !words.contains(w)))
                            ),
                        }
                    }
                };
                self.sink
                    .error(Rule::Names, at, format!("no value called \"{name}\""), fix);
                return None;
            }
        };
        if self.summary_word(summary, at) {
            self.summary_history(&info, name, summary, at);
        }
        self.joined(&info, name, at);
        self.record(name);
        Some(info)
    }

    /// Says so when this is only for the widgets of Sidegrid and those of the user.
    pub(super) fn is_kept_back(&mut self, name: &str, at: &str) -> bool {
        let is_so = self.scope.is_kept_back(name);
        if is_so {
            self.sink.error(
                Rule::Meaning,
                at,
                format!("\"{name}\" is only for the user's own widgets and those of Sidegrid: no package gets it"),
                "put a widget of Sidegrid that shows it on the screen, such as sidegrid/call",
            );
        }
        is_so
    }

    /// As `name`, for one that is chosen or kept, and so isn't what the widget's file itself reads.
    pub(super) fn chosen_name(&mut self, name: &str, at: &str) -> Option<Info> {
        if !is_microphone(name) {
            return self.name(name, at);
        }
        self.sink.error(
            Rule::Meaning,
            at,
            "microphone audio is unavailable as a value",
            "choose another one, or a widget that is made for a microphone",
        );
        None
    }

    /// Notes a value that was read, for the access list.
    fn record(&mut self, name: &str) {
        self.record_of(name, None);
    }

    /// `items`: what a `*` in it comes out as, when that is known.
    fn record_of(&mut self, name: &str, items: Option<Vec<String>>) {
        let parts: Vec<&str> = name.split('.').collect();
        let mut found = self.scope.entry(name);
        // One item of a list by its key and then a field: the list is what was read.
        if found.is_none() && parts.len() > 2 {
            found = self.scope.entry(&parts[..parts.len() - 2].join("."));
        }
        if let Some(found) = found {
            self.reach.value(found);
            self.bounds(found.2);
        }
        let whole = self.scope.real(name);
        self.reach.wholes.extend(whole.clone());
        let real = whole.or_else(|| {
            let list = parts.len().checked_sub(2).filter(|n| *n > 0)?;
            let real = self.scope.real(&parts[..list].join("."))?;
            let keys = match (parts[list], items) {
                ("*", Some(items)) => items,
                (key, _) => vec![key.to_string()],
            };
            let rows = keys.into_iter().map(|key| (real.clone(), key));
            self.reach.rows.extend(rows);
            Some(real)
        });
        // A plugin's value has its whole name wherever it is read.
        let real = real.or_else(|| name.starts_with("pkg.").then(|| name.to_string()));
        self.reach.names.extend(real);
    }

    /// The ends of a value's scale and its step that are values themselves: who shows it needs those too.
    fn bounds(&mut self, def: &Value) {
        let fields = def.get("fields").and_then(Value::as_object);
        let fields = fields.into_iter().flat_map(|fields| fields.values());
        for def in [def].into_iter().chain(fields) {
            let ends = ["min", "max", "step"].map(|key| def.get(key).and_then(Value::as_str));
            for end in ends.into_iter().flatten().filter(|end| *end != "auto") {
                if let Some(found) = self.scope.entry(end) {
                    self.reach.value(found);
                }
                self.reach.names.insert(end.to_string());
            }
        }
    }

    /// What a setting that is filled into a name comes out as, when the card's settings are known.
    pub(super) fn filled_in(&self, id: &str) -> Option<Vec<String>> {
        if self.autos.contains(id) {
            return None;
        }
        let value = self.chosen.as_ref()?.get(id)?;
        let is_name = self.settings.get(id).is_some_and(|(_, _, k)| k == "value");
        let one = |value: &Value| {
            let text = super::plain(value);
            if is_name { text } else { safe(&text) }
        };
        let words: Vec<String> = match value {
            Value::Array(all) => all.iter().map(one).collect(),
            value => vec![one(value)],
        };
        Some(words.into_iter().filter(|w| !w.is_empty()).collect())
    }

    /// The words that are chosen in a setting, just as they are written there.
    pub(super) fn picked(&self, id: &str) -> Vec<String> {
        let value = self.chosen.as_ref().and_then(|chosen| chosen.get(id));
        match value.filter(|_| !self.autos.contains(id)) {
            Some(Value::Array(all)) => all.iter().map(super::plain).collect(),
            Some(value) => vec![super::plain(value)],
            None => Vec::new(),
        }
    }

    /// A value of the plugin is one for each connection. A card that shows several says how they are joined, or draws one for each.
    fn joined(&mut self, info: &Info, name: &str, at: &str) {
        let one_each = self.own_plugin
            && self.several
            && self.per_connection == 0
            && name.starts_with("this.")
            && !info.together;
        if !one_each {
            return;
        }
        let fix = match info.kind {
            Kind::Number => {
                "add \"together\": \"sum\", \"max\", \"min\" or \"mean\" to the value in plugin.json, or show it inside \"repeat\": \"connections\""
            }
            Kind::Text | Kind::Word | Kind::Bool => {
                "show it inside \"repeat\": \"connections\", where each connection has its own"
            }
            _ => return,
        };
        self.sink.error(
            Rule::Meaning,
            at,
            format!("\"{name}\" is one for each connection, and this widget shows several"),
            fix,
        );
    }

    /// Whether what follows @ is a summary there is. Says so when not.
    fn summary_word(&mut self, summary: Option<&str>, at: &str) -> bool {
        match summary {
            Some(word) if !matches!(word, "min" | "mean" | "max") => {
                self.sink.error(
                    Rule::Names,
                    at,
                    format!("\"@{word}\" is not a summary of the readings"),
                    "use @min, @mean or @max",
                );
                false
            }
            _ => true,
        }
    }

    /// A summary of the readings needs readings kept.
    fn summary_history(&mut self, info: &Info, name: &str, summary: Option<&str>, at: &str) {
        if let Some(summary) = summary
            && !info.history
            && info.kind != Kind::Any
        {
            self.sink.error(
                Rule::Meaning,
                at,
                format!("\"{name}@{summary}\" needs readings kept, and \"{name}\" keeps none"),
                "add \"history\": true to the value in its source",
            );
        }
    }

    /// What a name stands for. The first word says where it comes from.
    fn lookup(&mut self, name: &str) -> Result<Info, Miss> {
        let (first, rest) = name.split_once('.').unwrap_or((name, ""));
        match first {
            "set" | "my" => {
                let known: Vec<String> = if first == "set" {
                    self.settings.keys().map(|k| format!("set.{k}")).collect()
                } else {
                    self.my.keys().map(|k| format!("my.{k}")).collect()
                };
                if first == "set"
                    && let Some((id, row)) = rest.split_once('.')
                    && let Some((list, _, _)) = self.settings.get(id)
                {
                    if row == "auto" && self.autos.contains(id) {
                        self.lookup(&format!("set.{id}"))?;
                        return Ok(Info::new(Kind::Bool));
                    }
                    let found = in_setting(id, list, row)?;
                    // How long ago it was is worked out from the time it is.
                    let is_ago = list.kind == Kind::Time;
                    self.used.insert(format!("set.{id}"));
                    if is_ago {
                        self.record("now");
                    }
                    return Ok(found);
                }
                let found = if first == "set" {
                    self.settings.get(rest).map(|(i, _, _)| i.clone())
                } else {
                    self.my.get(rest).cloned()
                };
                match found {
                    Some(info) => {
                        self.used.insert(name.to_string());
                        Ok(info)
                    }
                    None if known.is_empty() => Err(Miss::Say(match first {
                        "set" => "the widget has no settings: add one under \"settings\"".into(),
                        _ => "the widget remembers nothing: declare it under \"my\"".into(),
                    })),
                    None => Err(Miss::Near(known)),
                }
            }
            "item" | "up" | "n" => self.in_list(first, rest),
            "alert" | "notice" => self.in_alert(first, rest),
            "pkg" if self.scene.is_some() => self.plugin_value(name),
            "pages" | "connections" => {
                if first == "connections" && !self.several {
                    return Err(Miss::Say("connections need \"several\": true".into()));
                }
                let fields: &[(&str, Kind)] = if first == "pages" {
                    &[
                        ("id", Kind::Id),
                        ("title", Kind::Text),
                        ("icon", Kind::Text),
                        ("state", Kind::Word),
                    ]
                } else {
                    &[
                        ("id", Kind::Id),
                        ("name", Kind::Text),
                        ("state", Kind::Word),
                    ]
                };
                let all = Info::list_of(fields);
                if rest.is_empty() {
                    return Ok(all);
                }
                // One of them by its id, then a field.
                match rest.split_once('.').and_then(|(_, f)| all.field(f)) {
                    Some(info) => Ok(info.clone()),
                    None => Err(Miss::Say(format!(
                        "use {first} alone, or {first}.<id>.<field>"
                    ))),
                }
            }
            _ => self.known(name),
        }
    }

    /// A value of Sidegrid's sources: by its name, or one item of a list by its key and then a field.
    fn known(&self, name: &str) -> Result<Info, Miss> {
        if let Some(found) = find(self.scope, name) {
            return found;
        }
        let this = name.starts_with("this.");
        if this && self.source_missing {
            return Err(Miss::Silent);
        }
        let wanted: Vec<String> = if this {
            if self.scope.this_names().is_empty() {
                return Err(Miss::Say(
                    "this. is for a widget that names its \"source\"".into(),
                ));
            }
            self.scope
                .this_names()
                .iter()
                .map(|n| format!("this.{n}"))
                .collect()
        } else {
            self.scope.names().map(str::to_string).collect()
        };
        Err(Miss::Near(wanted))
    }

    /// A value of a package's plugin, as a screen reads it: `pkg.publisher.name.connection.path`.
    fn plugin_value(&mut self, name: &str) -> Result<Info, Miss> {
        let Some(scene) = self.scene else {
            return Err(Miss::Silent);
        };
        let parts: Vec<&str> = name.splitn(5, '.').collect();
        let [_, publisher, short, connection, path] = parts[..] else {
            return Err(Miss::Say(
                "a plugin's value is pkg.publisher.name.connection.path".into(),
            ));
        };
        let names_one = scene.around.in_package && connection != "*";
        let names_one = names_one
            .then(|| Miss::Say("replace the connection name with * in a screen template".into()));
        let package = format!("{publisher}.{short}");
        let Some(known) = scene.uses(&package) else {
            return match names_one {
                Some(why) => Err(why),
                None if scene.around.is_all => Err(Miss::Silent),
                None => Ok(Info::any()),
            };
        };
        let Some(values) = &known.values else {
            return Err(Miss::Say(
                known
                    .plugin_problem
                    .clone()
                    .unwrap_or_else(|| format!("{package} has no plugin")),
            ));
        };
        let inner = Scope::new(values);
        let prefix = format!("pkg.{package}.{connection}.");
        let list = path.rsplitn(3, '.').nth(2);
        let found = inner.entry(path).or_else(|| inner.entry(list?));
        if let Some((_, key, def)) = found {
            self.reach
                .value(("", &format!("{}.{key}", known.source()), def));
        }
        // Not before the value was noted: where nobody hears what is wrong, a display would still be told it.
        if let Some(why) = names_one {
            return Err(why);
        }
        match find(&inner, path) {
            Some(Err(Miss::Near(wanted))) => Err(Miss::Near(
                wanted.into_iter().map(|w| format!("{prefix}{w}")).collect(),
            )),
            Some(found) => found,
            None => Err(Miss::Near(
                inner.names().map(|n| format!("{prefix}{n}")).collect(),
            )),
        }
    }

    /// `alert.value` and the like: known only in the text of an alert.
    fn in_alert(&self, first: &str, rest: &str) -> Result<Info, Miss> {
        let Some(notice) = self.alerts else {
            return Err(Miss::Say(format!(
                "{{{first}.…}} is known only in the text of an alert"
            )));
        };
        if first == "notice" && !notice {
            return Err(Miss::Say(
                "{notice.…} is for an alert with \"notice\"; this one has \"when\"".into(),
            ));
        }
        if first == "alert" && matches!(rest, "value" | "cause") && notice {
            return Err(Miss::Say(format!(
                "{{alert.{rest}}} is for an alert about a value: a notification has {{notice.title}} and {{notice.text}}"
            )));
        }
        let fields: &[&str] = if first == "alert" {
            &["value", "cause", "title"]
        } else {
            &["app", "title", "text"]
        };
        if fields.contains(&rest) {
            Ok(Info::any())
        } else {
            Err(Miss::Near(
                fields.iter().map(|f| format!("{first}.{f}")).collect(),
            ))
        }
    }

    /// `item`, `up` and `n`: known only inside a list.
    fn in_list(&self, first: &str, rest: &str) -> Result<Info, Miss> {
        let inside = "known only inside a repeat, a table, a timeline or the details of a list";
        let level = match first {
            "up" => self.frames.len().checked_sub(2),
            _ => self.frames.len().checked_sub(1),
        };
        let Some(frame) = level.map(|l| &self.frames[l]) else {
            return Err(Miss::Say(match first {
                "up" => "up. is the list around this one, and there is none".to_string(),
                _ => format!("\"{first}\" is {inside}"),
            }));
        };
        if first == "n" {
            return if rest.is_empty() {
                Ok(Info::new(Kind::Number))
            } else {
                Err(Miss::Say("n is a number and has no parts".into()))
            };
        }
        if rest.is_empty() {
            return match frame {
                Frame::Rows(..) => Err(Miss::Say(format!(
                    "{first} is a whole row: use {first}.<field>"
                ))),
                _ => Ok(Info::any()),
            };
        }
        match (rest, frame) {
            ("key", _) => Ok(Info::new(Kind::Id)),
            ("from", _) if self.several => Ok(Info::new(Kind::Id)),
            ("from", _) => Err(Miss::Say("item.from needs \"several\": true".into())),
            (_, Frame::Open) => Ok(Info::any()),
            (field, Frame::Rows(list, _)) => match list.field(field) {
                Some(info) => Ok(info.clone()),
                None => Err(Miss::Near(
                    list.field_names().map(|f| format!("{first}.{f}")).collect(),
                )),
            },
            (_, Frame::Plain(_)) => Err(Miss::Say(format!(
                "the items of this list are plain values: use {{{first}}} for one"
            ))),
        }
    }

    /// A name with something filled in, as in this.games.{set.league}: it is only known when it runs, unless the choice
    /// is written out here, and then each way it can come out has to be a name.
    fn filled(&mut self, raw: &str, summary: Option<&str>, at: &str) -> Option<Info> {
        let mut parts: Vec<(usize, usize)> = Vec::new();
        let mut depth = 0usize;
        let mut start = 0usize;
        for (i, c) in raw.char_indices() {
            match c {
                '{' => {
                    if depth == 0 {
                        start = i;
                    }
                    depth += 1;
                }
                '}' => {
                    let Some(open) = depth.checked_sub(1) else {
                        self.sink.error(
                            Rule::Format,
                            at,
                            "the braces of this name don't fit: a } without a { before it",
                            "a part filled in goes in braces, as in this.games.{set.league}",
                        );
                        return None;
                    };
                    depth = open;
                    if depth == 0 {
                        parts.push((start, i + 1));
                    }
                }
                _ => {}
            }
        }
        if depth > 0 {
            self.sink.error(
                Rule::Format,
                at,
                "the braces of this name don't fit: a { that is never closed",
                "a part filled in goes in braces, as in this.games.{set.league}",
            );
            return None;
        }
        // What each brace can come out as: the words of a written-out choice, or anything.
        let mut ways: Vec<Option<Vec<String>>> = Vec::new();
        let mut known = true;
        for (from, to) in &parts {
            let inner = &raw[from + 1..to - 1];
            known &= self.name(inner, at).is_some();
            let set = inner.strip_prefix("set.");
            // The words that were picked in a setting, once the card is known: then only what is of those is read.
            if let Some(picked) = self.picked_items().filter(|_| inner == "item") {
                let words = picked.iter().map(|word| safe(word));
                ways.push(Some(words.filter(|word| !word.is_empty()).collect()));
                continue;
            }
            ways.push(set.and_then(|id| self.filled_in(id)).or_else(|| {
                set.and_then(|id| self.settings.get(id))
                    .and_then(|(_, options, _)| options.clone())
            }));
        }
        if !known {
            return None;
        }
        if parts.as_slice() == [(0, raw.len())] {
            // The name of a value that was picked: it is noted where it is picked.
            self.whole.insert(raw[1..raw.len() - 1].to_string());
            self.typed_in(raw, Typed::Value);
        }
        if self.chosen.is_some() {
            if parts.as_slice() == [(0, raw.len())] {
                // A choice can be the name of a value too, such as a colour that follows the music.
                let set = raw[1..raw.len() - 1].strip_prefix("set.");
                let picked = set.map(|id| self.picked(id)).unwrap_or_default();
                for name in picked.iter().filter(|name| !name.contains(['{', '}'])) {
                    // Looked up like any other: a plugin's only where that is allowed.
                    self.chosen_name(name, at);
                }
                return Some(Info::any());
            }
            if ways.iter().flatten().any(Vec::is_empty) {
                return Some(Info::any());
            }
        }
        let mut names = vec![String::new()];
        let mut at_end = 0usize;
        for ((from, to), way) in parts.iter().zip(&ways) {
            let literal = &raw[at_end..*from];
            at_end = *to;
            let words: Vec<String> = match way {
                // One list alone makes no more names than it has words, and what was picked is never anything else.
                Some(options)
                    if names.len() == 1 || names.len() * options.len() <= MOST_COMBINATIONS =>
                {
                    options.clone()
                }
                _ => vec!["*".to_string()],
            };
            names = names
                .iter()
                .flat_map(|n| words.iter().map(move |w| format!("{n}{literal}{w}")))
                .collect();
        }
        for name in &mut names {
            name.push_str(&raw[at_end..]);
        }
        // A choice of whole names is taken as it is written, and one of them can stand for no value.
        if parts.as_slice() == [(0, raw.len())]
            && let Some(options) = raw[1..raw.len() - 1]
                .strip_prefix("set.")
                .and_then(|id| self.choices.get(id))
        {
            names = options.iter().filter(|o| *o != "none").cloned().collect();
        }
        if !is_microphone(raw) && names.iter().any(|name| is_microphone(name)) {
            self.sink.error(
                Rule::Meaning,
                at,
                format!("\"{raw}\" can come out as the sound of a microphone, and never stands for it"),
                "write audio.microphone. in front of the braces, as in audio.microphone.{set.input}",
            );
            names.retain(|name| !is_microphone(name));
            if names.is_empty() {
                return None;
            }
        }
        if !self.summary_word(summary, at) {
            return None;
        }
        // An unknown source has been said once already.
        if raw.starts_with("this.") && matches!(self.lookup(&names[0]), Err(Miss::Silent)) {
            return None;
        }
        let mut result = None;
        for name in &names {
            let found = if name.contains('*') {
                let matching = self.scope.matching(name);
                for one in &matching {
                    self.reach.value(*one);
                    self.bounds(one.2);
                }
                let real = self.scope.real_matching(name, &matching);
                self.reach.wholes.extend(real.clone());
                self.reach.names.extend(real);
                (!matching.is_empty()).then(Info::any)
            } else {
                None
            };
            // Also one row of a list, by a key that is only known while it runs.
            let mut why = None;
            let found = found.or_else(|| match self.lookup(name) {
                Ok(found) => {
                    let is_item = raw[parts[0].0..parts[0].1] == *"{item}" && parts.len() == 1;
                    let items = self.picked_items().filter(|_| is_item);
                    let items = items.map(|all| all.iter().map(|item| safe(item)).collect());
                    self.record_of(name, items);
                    Some(found)
                }
                Err(miss) => {
                    why = match miss {
                        Miss::Say(fix) => Some(fix),
                        _ => None,
                    };
                    None
                }
            });
            if let Some(info) = &found {
                self.summary_history(info, name, summary, at);
            }
            match found {
                Some(info) => result = Some(if names.len() == 1 { info } else { Info::any() }),
                None => {
                    let how = if name.contains('*') {
                        "no value fits"
                    } else {
                        "no value called"
                    };
                    let fix = if names.len() > 1 {
                        "every choice has to make the name of a value"
                    } else {
                        "check the part around the braces"
                    };
                    let fix = why.unwrap_or_else(|| fix.to_string());
                    self.sink
                        .error(Rule::Names, at, format!("{how} \"{name}\""), fix);
                    return None;
                }
            }
        }
        result
    }

    /// The words in a text that are in braces.
    pub(super) fn template(&mut self, text: &str, at: &str) {
        let found = match slots(text) {
            Ok(found) => found,
            Err(why) => {
                self.sink.error(
                    Rule::Format,
                    at,
                    format!("the braces of this text don't fit: {why}"),
                    "a value goes in braces as {name}, {name:format} or {a of b}",
                );
                return;
            }
        };
        let formats: Vec<&str> = bundle::at("/$defs/ValueFormat/enum")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .chain(["count", "label"])
                    .collect()
            })
            .unwrap_or_default();
        for found in found {
            match found {
                Slot::Value {
                    name,
                    format: Some(format),
                } if format == "left" && !self.decides => {
                    if let Some(info) = self.name(&name, at)
                        && !(info.kind == Kind::Any || info.kind == Kind::Number && info.top)
                    {
                        self.sink.error(
                            Rule::Meaning,
                            at,
                            format!("\"left\" is what a number still has to its top, and \"{name}\" has none"),
                            "add \"max\" to the value in its source",
                        );
                    }
                }
                Slot::Value { name, format } => {
                    self.name(&name, at);
                    if let Some(format) = format.filter(|f| !formats.contains(&f.as_str())) {
                        self.sink.error(
                            Rule::Format,
                            at,
                            format!("\"{format}\" is not a way to write a value"),
                            suggest(&format, &formats),
                        );
                    }
                }
                Slot::Of(a, b) => {
                    self.name(&a, at);
                    self.name(&b, at);
                }
            }
        }
    }

    /// The templates among some fields of an element, when they hold braces.
    pub(super) fn templates(
        &mut self,
        object: &serde_json::Map<String, Value>,
        keys: &[&str],
        at: &str,
    ) {
        for key in keys {
            if let Some(text) = object
                .get(*key)
                .and_then(Value::as_str)
                .filter(|t| t.contains('{'))
            {
                self.template(text, &join(at, key));
            }
        }
    }

    pub(super) fn bound(&mut self, bound: &Value, at: &str) {
        if let Some(name) = bound.as_str().filter(|n| *n != "auto") {
            self.number_name(name, at);
        }
    }

    /// Whether a name is of a setting, or of a row in a list that is one.
    pub(super) fn is_setting(&self, name: &str) -> bool {
        let of_list = name.starts_with("item.")
            && matches!(self.frames.last(), Some(Frame::Rows(list, _)) if list.by_key);
        of_list || name.starts_with("set.")
    }

    /// A name that has to be a number, a setting of type number or a picked value.
    pub(super) fn number_name(&mut self, name: &str, at: &str) {
        let word = at.rsplit('.').next().unwrap_or(at);
        if let Some(info) = self.name(name, at) {
            self.require(&info, &[Kind::Number], "is a number", word, name, at);
        }
    }

    pub(super) fn condition_slot(&mut self, parent: &Value, key: &str) {
        if let Some(condition) = parent.get(key) {
            self.condition(condition, key);
        }
    }

    /// A rule, an alert and the island are decided where there is no page: what only a page knows would never hold there.
    fn decided_by(&mut self, name: &str, at: &str) {
        if !self.decides || !only_on_a_page(name) {
            return;
        }
        let (problem, fix) = if let Some((whole, _)) = name.split_once('@') {
            (
                format!(
                    "\"{name}\" is a summary of the readings, and rules, alerts and the island can only ask what a value is now"
                ),
                format!("ask for {whole}, with \"for\" to say how long it has to be so"),
            )
        } else {
            (
                format!(
                    "\"{name}\" is display-specific. Rules, alerts and the island cannot use it"
                ),
                "ask for another value, or ask for this one in a card".to_string(),
            )
        };
        self.sink.error(Rule::Meaning, at, problem, fix);
    }

    pub(super) fn condition(&mut self, condition: &Value, at: &str) {
        match condition {
            Value::String(name) => {
                let name = name.strip_prefix('!').unwrap_or(name);
                self.name(name, at);
                self.decided_by(name, at);
            }
            Value::Object(parts) => {
                let mut wanted: &[Kind] = &[Kind::Number];
                if let Some(name) = parts.get("value").and_then(Value::as_str) {
                    // A moment comes before or after another one.
                    if let Some(info) = self.name(name, &join(at, "value")) {
                        wanted = match info.kind {
                            Kind::Time => &[Kind::Time],
                            Kind::Any => &[Kind::Number, Kind::Time],
                            _ => wanted,
                        };
                    }
                    self.decided_by(name, &join(at, "value"));
                }
                if parts.contains_key("changes") && !self.happens {
                    self.sink.error(
                        Rule::Meaning,
                        &join(at, "changes"),
                        "\"changes\" is for alerts and the island: it says what has just happened, and a card or a rule asks what is true now",
                        "ask what the value is with \"is\", \"not\", \"above\" or \"below\", or make an alert",
                    );
                }
                if let (Some(above), Some(below)) = (
                    parts.get("above").and_then(Value::as_f64),
                    parts.get("below").and_then(Value::as_f64),
                ) && above >= below
                {
                    self.sink.error(
                        Rule::Meaning,
                        at,
                        format!("\"above\" ({above}) is not below \"below\" ({below}), so nothing is both"),
                        "make \"above\" the lower of the two, or ask with \"above\" or \"below\" alone",
                    );
                }
                for key in ["above", "below"] {
                    if let Some(bound) = parts.get(key) {
                        let here = join(at, key);
                        if let Some(name) = bound.as_str().filter(|n| *n != "auto")
                            && let Some(info) = self.name(name, &here)
                        {
                            let what = "is held against a value of its own type";
                            self.require(&info, wanted, what, key, name, &here);
                        }
                        self.decided_by(bound.as_str().unwrap_or_default(), &join(at, key));
                    }
                }
                // What it is compared with may have a value written into it.
                for key in ["is", "not", "has"] {
                    let compared = match parts.get(key) {
                        Some(Value::Array(items)) => items.iter().collect(),
                        Some(one) => vec![one],
                        None => Vec::new(),
                    };
                    for text in compared.into_iter().filter_map(Value::as_str) {
                        if text.contains('{') {
                            self.template(text, &join(at, key));
                            let name = text.strip_prefix('{').and_then(|t| t.strip_suffix('}'));
                            if let Some(name) = name.filter(|name| !name.contains(['{', '}'])) {
                                self.decided_by(name, &join(at, key));
                            }
                        }
                    }
                }
                for key in ["all", "any"] {
                    for (i, part) in parts
                        .get(key)
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .enumerate()
                    {
                        self.condition(part, &format!("{}[{i}]", join(at, key)));
                    }
                }
            }
            _ => {}
        }
    }

    /// What a state says: a word, a value that holds one, or a condition per word.
    pub(super) fn state(&mut self, object: &serde_json::Map<String, Value>, at: &str) {
        match object.get("state") {
            Some(Value::String(word)) if !states().contains(&word.as_str()) => {
                self.name_in(word, &join(at, "state"), &states());
            }
            _ => {}
        }
        // What blocks say of the time that went by has the same shape.
        for field in ["state", "held"] {
            let by_word = object.get(field).and_then(Value::as_object);
            for (word, condition) in by_word.into_iter().flatten() {
                self.condition(condition, &join(&join(at, field), word));
            }
        }
    }
}

/// A field of one row of a list setting, by the row's key: `icons.main.icon`. Of a moment: how many seconds ago it was.
fn in_setting(id: &str, list: &Info, row: &str) -> Result<Info, Miss> {
    if list.kind == Kind::Time {
        return match row {
            "ago" => Ok(Info::new(Kind::Number)),
            _ => Err(Miss::Near(vec![format!("set.{id}.ago")])),
        };
    }
    if !list.by_key {
        return Err(Miss::Say(match list.kind {
            Kind::List if list.fields.is_some() => {
                format!("give the setting \"{id}\" a \"key\": the field that its rows are found by")
            }
            _ => format!("\"{id}\" is not a list with fields: use set.{id} alone"),
        }));
    }
    let Some((_, field)) = row.split_once('.') else {
        return Err(Miss::Say(format!("use set.{id}.<key>.<field>")));
    };
    list.field(field).cloned().ok_or_else(|| {
        let all = list.field_names();
        Miss::Near(all.map(|f| format!("set.{id}.<key>.{f}")).collect())
    })
}

/// What a name stands for in the values of a scope: the value itself, or a field of one item of a list.
fn find(scope: &Scope<'_>, name: &str) -> Option<Result<Info, Miss>> {
    if let Some(def) = scope.resolve(name) {
        return Some(Ok(Info::of(def)));
    }
    let parts: Vec<&str> = name.split('.').collect();
    for cut in (1..parts.len().saturating_sub(1)).rev() {
        if parts.len() - cut != 2 {
            continue;
        }
        let list = parts[..cut].join(".");
        if let Some(def) = scope.resolve(&list) {
            let info = Info::of(def);
            if info.kind == Kind::List {
                return Some(match info.field(parts[cut + 1]) {
                    Some(field) => Ok(field.clone()),
                    None => Err(Miss::Near(
                        info.field_names()
                            .map(|f| format!("{list}.{}.{f}", parts[cut]))
                            .collect(),
                    )),
                });
            }
        }
    }
    None
}

/// The split of a name at the @ that starts a summary, outside any braces.
fn split_summary(raw: &str) -> (&str, Option<&str>) {
    let mut depth = 0usize;
    let mut at = None;
    for (i, c) in raw.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            '@' if depth == 0 => at = Some(i),
            _ => {}
        }
    }
    match at {
        Some(i) => (&raw[..i], Some(&raw[i + 1..])),
        None => (raw, None),
    }
}

/// The words a state can be, as the schema has them.
fn states() -> Vec<&'static str> {
    super::elements::words_of("/$defs/StateWord/enum")
}
