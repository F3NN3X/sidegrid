//! What a touch does: the names and words it holds, and the commands it sends.
use super::Check;
use super::Scene;
use super::info::Kind;
use super::resolve::Frame;
use crate::explain::join;
use crate::finding::{Level, Rule};
use crate::foreign::{BACK_SCENE, START_GAME, is_gone};
use crate::names::{Slot, list, nearest, slots};
use crate::used::{Follow, Given, Next, Sent, Typed};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// The command that runs a scene.
pub(crate) const RUN: &str = "scenes.run";

impl<'a> Check<'a> {
    pub(super) fn action(&mut self, action: &Value, at: &str) {
        match action {
            Value::String(name) => {
                if let Some(info) = self.name(name, at) {
                    // Only what the user set up as an action: a value, a field of a value or whatever a person picks could
                    // be made to hold a command nobody read in this file.
                    let own = name.starts_with("set.") || name.starts_with("item.");
                    if info.kind != Kind::Action || !own {
                        self.sink.error(
                            Rule::Meaning,
                            at,
                            format!(
                                "\"{name}\" is of type {}, and a touch does an action",
                                info.kind.word()
                            ),
                            "use a setting of type action (set.<id>), or a field of a list setting that holds one (item.<field>)",
                        );
                    }
                }
            }
            Value::Array(steps) => {
                let mut done = Vec::new();
                for (i, step) in steps.iter().enumerate() {
                    let before = self.reach.sent.len();
                    self.action(step, &format!("{at}[{i}]"));
                    done.extend(match step.get("screen").and_then(Value::as_str) {
                        Some(text) => self.screen_named(text).map(Next::Screen),
                        // More keys are touched by themselves.
                        None if step.get("do").is_none() => None,
                        None => Some(Next::Sent(self.reach.sent[before..].to_vec())),
                    });
                }
                for (i, next) in done.iter().enumerate() {
                    // A scene can show one too, and so can going back from it.
                    let can = match next {
                        Next::Screen(_) => true,
                        Next::Sent(sent) => sent
                            .iter()
                            .any(|sent| [RUN, BACK_SCENE].contains(&sent.command.as_str())),
                    };
                    if can && i + 1 < done.len() {
                        self.reach.follows.push(Follow {
                            after: next.clone(),
                            then: done[i + 1..].to_vec(),
                        });
                    }
                }
            }
            Value::Object(parts) => self.step(parts, at),
            _ => {}
        }
    }

    /// What a swipe does. Of a pinned widget the word says that it is swiped in, which is no action.
    pub(super) fn swipe(&mut self, item: &Value, at: &str) {
        let Some(swipe) = item.get("swipe").filter(|swipe| swipe.is_object()) else {
            return;
        };
        let at = join(at, "swipe");
        for key in ["left", "right"] {
            if let Some(action) = swipe.get(key) {
                self.action(action, &join(&at, key));
            }
        }
        if let Some(condition) = swipe.get("if") {
            self.condition(condition, &join(&at, "if"));
        }
    }

    fn step(&mut self, parts: &Map<String, Value>, at: &str) {
        // In a widget a target without braces is not checked: it is a page or a screen of the user's.
        for key in ["page", "screen"] {
            let Some(text) = parts.get(key).and_then(Value::as_str) else {
                continue;
            };
            if key == "screen" {
                if names_what_runs(text) {
                    self.sink.error(
                        Rule::Meaning,
                        &join(at, key),
                        "a display may not open a screen that is named while the widget runs",
                        "name the screen outright, or let the user choose it in a setting ({set.<id>})",
                    );
                }
                self.typed_in(text, Typed::Screen);
                let known = self.screen_named(text);
                let setting = text.strip_prefix("{set.").and_then(|t| t.strip_suffix('}'));
                match setting.filter(|_| self.chosen.is_none()) {
                    // What it is unless the user chooses another.
                    Some(id) => {
                        let can_be = self.set_values.get(id).into_iter().flatten();
                        self.reach.screens.extend(can_be.cloned());
                    }
                    None => self.reach.screens.extend(known),
                }
            }
            if text.contains('{') {
                self.template(text, &join(at, key));
            } else if let Some(scene) = self.scene {
                let (found, level) = if key == "page" {
                    (scene.page(text), Level::Error)
                } else {
                    (scene.screen(text), scene.without(text))
                };
                if let Err((problem, fix)) = found {
                    self.sink
                        .add(level, Rule::Names, &join(at, key), problem, fix);
                }
            }
        }
        for (id, value) in parts
            .get("remember")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            if !self.my.contains_key(id) {
                let known: Vec<&str> = self.my.keys().map(String::as_str).collect();
                self.sink.error(
                    Rule::Names,
                    &join(&join(at, "remember"), id),
                    format!("the widget remembers nothing called \"{id}\""),
                    Self::fix_for(id, &known),
                );
            }
            if let Some(text) = value.as_str().filter(|t| t.contains('{')) {
                self.template(text, &join(&join(at, "remember"), id));
            }
            // What it remembers keeps its type. A text that is one whole name brings that value's own.
            let whole = value.as_str().is_some_and(|t| {
                t.starts_with('{') && t.ends_with('}') && t.matches('{').count() == 1
            });
            if let Some(kept) = self.my.get(id).map(|m| m.kind).filter(|_| !whole) {
                let given = match value {
                    Value::Bool(_) => Kind::Bool,
                    Value::Number(_) => Kind::Number,
                    _ => Kind::Text,
                };
                if given != kept {
                    self.sink.error(
                        Rule::Meaning,
                        &join(&join(at, "remember"), id),
                        format!(
                            "\"my.{id}\" holds {}, and this sets it to {}",
                            kept.word(),
                            given.word()
                        ),
                        "write it as the memory starts out",
                    );
                }
            }
        }
        if let Some(name) = parts.get("do").and_then(Value::as_str) {
            let with = parts.get("with").and_then(Value::as_object);
            self.command(name, with, at, false);
        }
        for (i, key) in parts
            .get("keys")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            let here = format!("{}[{i}]", join(at, "keys"));
            if let Some(text) = key.get("title").and_then(Value::as_str) {
                self.template(text, &join(&here, "title"));
            }
            if let Some(text) = key
                .get("icon")
                .and_then(Value::as_str)
                .filter(|t| t.contains('{'))
            {
                self.template(text, &join(&here, "icon"));
            }
            if let Some(tap) = key.get("tap") {
                self.action(tap, &join(&here, "tap"));
            }
        }
    }

    /// The command an element sends when it is moved. The app adds the new value.
    pub(super) fn sends(&mut self, object: &Map<String, Value>, at: &str) {
        let with = object.get("with").and_then(Value::as_object);
        match object.get("do").and_then(Value::as_str) {
            Some(name) => self.command(name, with, at, true),
            None if with.is_some() => self.sink.error(
                Rule::Complete,
                &join(at, "with"),
                "\"with\" requires a command in \"do\"",
                "add \"do\": the command",
            ),
            None => {}
        }
    }

    /// The screen that is shown, when that is known before it runs.
    fn screen_named(&self, text: &str) -> Option<String> {
        let whole = self.whole_setting(text).map(super::plain);
        whole.or_else(|| (!text.contains('{')).then(|| text.to_string()))
    }

    /// The setting that a text is as a whole, when the card's settings are known. Which row Auto is, only shows while it runs, and a chosen
    /// row that is gone is Auto too.
    fn whole_setting(&self, text: &str) -> Option<&Value> {
        let id = text.strip_prefix("{set.")?.strip_suffix('}')?;
        let chosen = self.chosen.as_ref()?;
        chosen.get(id).filter(|_| !self.autos.contains(id))
    }

    /// The one word that a text can be when it is a value as a whole: that of a value with only one, once the settings in its name are
    /// known, as in {onair.{set.program}.program}. Not of a package's own values: their script can say words that the map doesn't have.
    fn only_word(&self, text: &str) -> Option<Value> {
        let mut name = text.strip_prefix('{')?.strip_suffix('}')?.to_string();
        while let Some(start) = name.find("{set.") {
            let end = start + name[start..].find('}')?;
            let words = self.filled_in(&name[start + 5..end])?;
            let [word] = words.as_slice() else {
                return None;
            };
            name.replace_range(start..=end, word);
        }
        if name.starts_with("this.") {
            return None;
        }
        let (_, _, def) = self.scope.entry(&name)?;
        let words = def.get("map").filter(|_| def["type"] == "word")?;
        let mut words = words.as_object()?.keys();
        let word = words.next()?;
        words.next().is_none().then(|| word.as_str().into())
    }

    /// The game that a card was set to, where a widget names it by its setting: {games.{set.game}.id}. On Auto it can be any. When
    /// the chosen one is gone, a page whose setting doesn't stay shows another, and that one isn't started: nobody chose it.
    fn chosen_game(&self, text: &str) -> Option<Value> {
        let id = text
            .strip_prefix("{games.{set.")?
            .strip_suffix("}.id}")
            .filter(|id| !id.contains(['{', '}']))?;
        let chosen = self.chosen.as_ref()?.get(id)?.as_str()?;
        (!["", "auto"].contains(&chosen)).then(|| chosen.into())
    }

    /// What `{item}` can be here, when it is one of those that are picked in a setting of the card. With nothing picked it is nothing.
    /// None: it is something else, or nobody knows yet what is picked.
    pub(super) fn picked_items(&self) -> Option<Vec<String>> {
        match self.frames.last() {
            Some(Frame::Plain(Some(id))) if self.chosen.is_some() && !self.autos.contains(id) => {
                let words = self.picked(id).into_iter();
                Some(words.filter(|word| !word.is_empty()).collect())
            }
            _ => None,
        }
    }

    /// The rows that `{item.…}` can be of here, when they are those of a setting of the card.
    fn chosen_rows(&self) -> &[Value] {
        let Some(Frame::Rows(_, Some(id))) = self.frames.last() else {
            return &[];
        };
        let rows = self.chosen.as_ref().and_then(|chosen| chosen.get(id));
        rows.and_then(Value::as_array).map_or(&[], Vec::as_slice)
    }

    /// The command as it is sent from here, once for each `{item}` or row it can be sent with. What else is filled in while it runs can be
    /// anything.
    fn sent(
        &self,
        command: &str,
        with: Option<&Map<String, Value>>,
        adds_value: bool,
    ) -> Vec<Sent> {
        let field = |value: &Value| {
            Some(
                value
                    .as_str()?
                    .strip_prefix("{item.")?
                    .strip_suffix('}')?
                    .to_string(),
            )
        };
        let with_fields = with.into_iter().flatten();
        let fields: Vec<_> = with_fields
            .filter_map(|(key, value)| Some((key, field(value)?)))
            .collect();
        let rows = self.chosen_rows();
        if !fields.is_empty() && !rows.is_empty() {
            let any = self.sent_with(command, with, adds_value, None);
            let of = |row: &Value| {
                let mut sent = any.clone();
                for (key, field) in &fields {
                    // What a row doesn't have stays open.
                    if let Some(own) = row.get(field) {
                        sent.with.insert((*key).clone(), Given::This(own.clone()));
                    }
                }
                sent
            };
            return rows.iter().map(of).collect();
        }
        let has_item = |value: &Value| value.as_str() == Some("{item}");
        let of_items = with.is_some_and(|with| with.values().any(has_item));
        let Some(items) = self.picked_items().filter(|_| of_items) else {
            return vec![self.sent_with(command, with, adds_value, None)];
        };
        let one = |item: &String| self.sent_with(command, with, adds_value, Some(item));
        items.iter().map(one).collect()
    }

    fn sent_with(
        &self,
        command: &str,
        with: Option<&Map<String, Value>>,
        adds_value: bool,
        item: Option<&String>,
    ) -> Sent {
        let given = |value: &Value| match value.as_str().filter(|t| t.contains('{')) {
            Some("{item}") if item.is_some() => {
                Given::This(item.map_or(Value::Null, |item| item.as_str().into()))
            }
            Some(text) => self
                .whole_setting(text)
                .cloned()
                .or_else(|| self.only_word(text))
                .or_else(|| self.chosen_game(text).filter(|_| command == START_GAME))
                .map_or(Given::Any, Given::This),
            None => Given::This(value.clone()),
        };
        let with = with.into_iter().flatten();
        let mut with: BTreeMap<String, Given> = with
            .map(|(key, value)| (key.clone(), given(value)))
            .collect();
        if adds_value {
            with.insert("value".to_string(), Given::Any);
        }
        Sent {
            command: command.to_string(),
            with,
            card: None,
            of_row: self.several && self.of_one > 0 && command.starts_with("this."),
        }
    }

    /// A command of a source, with what it needs to know and nothing it doesn't.
    fn command(
        &mut self,
        name: &str,
        with: Option<&Map<String, Value>>,
        at: &str,
        adds_value: bool,
    ) {
        let here = join(at, "do");
        // What a widget can do has to be readable from its file, so a command is never put together from values.
        if name.contains('{') {
            self.sink.error(
                Rule::Names,
                &here,
                "a command has to be named outright",
                "write its name without braces; for an action the user picks, use \"tap\": \"set.action\" or \"item.action\"",
            );
            return;
        }
        // Its source can't be read, or isn't there, which has been said.
        if self.source_missing && name.starts_with("this.") {
            return;
        }
        if name.starts_with("pkg.")
            && let Some(scene) = self.scene
        {
            if let Some((key, title, def)) = self.plugin_command(scene, name, &here) {
                self.reach.command(("", &key, def), title);
                self.known_command(name, name, def, with, at, adds_value);
            }
            return;
        }
        if self.is_kept_back(name, &here) {
            return;
        }
        if is_gone(name) {
            self.sink.error(
                Rule::Meaning,
                &here,
                format!(
                    "\"{name}\" is gone: Sidegrid no longer changes the wallpaper or the monitors"
                ),
                "take this action away",
            );
            return;
        }
        let Some(def) = self.scope.command(name) else {
            let mut names: Vec<String> = self.scope.command_names().map(str::to_string).collect();
            if name.starts_with("this.") {
                names = self
                    .scope
                    .command_names()
                    .map(|n| format!("this.{n}"))
                    .collect();
            }
            let wanted: Vec<&str> = names.iter().map(String::as_str).collect();
            let fix = match nearest(name, wanted.iter().copied()) {
                Some(near) => format!("did you mean \"{near}\"?"),
                None if wanted.is_empty() => "no source brings a command yet".to_string(),
                None => format!("use one of: {}", list(wanted.iter().copied())),
            };
            self.sink.error(
                Rule::Names,
                &here,
                format!("no command called \"{name}\""),
                fix,
            );
            return;
        };
        if let Some(found) = self.scope.command_entry(name) {
            self.reach.command(found, &self.scope.source_title(found.0));
            self.known_command(name, found.1, def, with, at, adds_value);
        }
    }

    /// A command of a package's plugin, as a screen names it: the name it is declared under, what its package is called, and what it is.
    /// None: it isn't there, which was said, or its package isn't here. Then it is kept: it works again when the package is back.
    fn plugin_command(
        &mut self,
        scene: &'a Scene<'a>,
        name: &str,
        at: &str,
    ) -> Option<(String, &'a str, &'a Value)> {
        let parts: Vec<&str> = name.splitn(5, '.').collect();
        let [_, publisher, short, connection, own] = parts[..] else {
            let fix = "a plugin's command is pkg.publisher.name.connection.command";
            let problem = format!("no command called \"{name}\"");
            self.sink.error(Rule::Names, at, problem, fix);
            return None;
        };
        if scene.around.in_package && connection != "*" {
            self.sink.error(
                Rule::Names,
                at,
                format!("\"{name}\" names a connection"),
                "replace the connection name with * in a screen template",
            );
            return None;
        }
        let package = format!("{publisher}.{short}");
        let known = scene.uses(&package)?;
        let Some((_, def)) = known.commands().find(|(id, _)| *id == own) else {
            let all: Vec<&str> = known.commands().map(|(id, _)| id.as_str()).collect();
            self.sink.error(
                Rule::Names,
                at,
                format!("{package} has no command called \"{own}\""),
                crate::explain::suggest(own, &all),
            );
            return None;
        };
        Some((format!("pkg.{package}.{own}"), known.id.as_str(), def))
    }

    /// Notes a command that there is as it is sent from here, and holds what it is given to what it takes. `sent`: the name it is noted by.
    fn known_command(
        &mut self,
        name: &str,
        sent: &str,
        def: &Value,
        with: Option<&Map<String, Value>>,
        at: &str,
        adds_value: bool,
    ) {
        let here = join(at, "do");
        // A switch can have a command that only turns it round, which takes no value.
        let takes = def.get("with").and_then(|with| with.get("value")).is_some();
        let sent = self.sent(sent, with, adds_value && takes);
        self.reach.sent.extend(sent);
        let needs = def.get("with").and_then(Value::as_object);
        let known: Vec<&str> = needs
            .into_iter()
            .flatten()
            .map(|(k, _)| k.as_str())
            .collect();
        let given = with.map_or_else(Vec::new, |w| w.keys().map(String::as_str).collect());
        let with_at = join(at, "with");
        for key in &given {
            if !known.contains(key) {
                let fix = if known.is_empty() {
                    format!("\"{name}\" needs nothing to know: remove \"with\"")
                } else {
                    Self::fix_for(key, &known)
                };
                self.sink.error(
                    Rule::Names,
                    &join(&with_at, key),
                    format!("\"{name}\" does not take \"{key}\""),
                    fix,
                );
            }
        }
        for key in known {
            let optional = needs
                .and_then(|n| n.get(key))
                .and_then(|p| p.get("required"))
                != Some(&Value::Bool(true));
            let added = (adds_value && key == "value") || optional;
            if !added && !given.contains(&key) {
                self.sink.error(
                    Rule::Complete,
                    &if with.is_some() {
                        with_at.clone()
                    } else {
                        here.clone()
                    },
                    format!("\"{name}\" needs \"{key}\""),
                    format!("add \"with\": {{ \"{key}\": ... }}"),
                );
            }
        }
        for (key, value) in with.into_iter().flatten() {
            let param = needs.and_then(|n| n.get(key));
            let wanted = param
                .and_then(|p| p.get("type").or(Some(p)))
                .and_then(Value::as_str);
            let here = join(&with_at, key);
            if let Some(text) = value.as_str().filter(|t| t.contains('{')) {
                self.template(text, &here);
                continue;
            }
            let fits = match wanted {
                Some("text") => value.is_string(),
                Some("number") => value.is_number(),
                Some("bool") => value.is_boolean(),
                _ => true,
            };
            if !fits {
                self.sink.error(
                    Rule::Meaning,
                    &here,
                    format!(
                        "\"{key}\" is {}, and \"{name}\" wants it as {}",
                        what(value),
                        wanted.unwrap_or_default()
                    ),
                    "write it as the command wants it",
                );
            }
        }
    }
}

/// Whether it is filled in from what the widget remembers or from a list, which the server can't know beforehand.
fn names_what_runs(text: &str) -> bool {
    let own = |name: &str| name.starts_with("my.") || name.starts_with("item.");
    // Also inside: {set.rooms.{item.id}.screen}.
    let runs = |name: &str| name.split('{').any(own);
    slots(text).into_iter().flatten().any(|slot| match slot {
        Slot::Value { name, .. } => runs(&name),
        Slot::Of(a, b) => runs(&a) || runs(&b),
    })
}

fn what(value: &Value) -> &'static str {
    match value {
        Value::String(_) => "text",
        Value::Number(_) => "a number",
        Value::Bool(_) => "true or false",
        _ => "something else",
    }
}
