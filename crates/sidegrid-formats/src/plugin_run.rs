//! Runs a plugin's script on the answers saved in `dev/`, and holds what it returns against plugin.json.
use crate::effect::limits;
use crate::explain::{join, kind_of};
use crate::finding::{Level, Rule, Sink};
use crate::names::{fits, nearest, safe};
use crate::package::{entries, exact_file, exact_folder, read_json};
use crate::path::{fill_path, holds};
use crate::plugin::earlier::kept;
use serde::Serialize;
use serde_json::{Map, Value};
use sidegrid_scripts::{Extras, Helper, Script, Trouble};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use url::Url;

pub(crate) const SCRIPT: &str = "plugin/plugin.js";
pub(crate) const PLUGIN: &str = "plugin/plugin.json";
const LARGEST_SCRIPT: u64 = 1024 * 1024;
/// A time before the year 2000 or after 2100 is not in milliseconds since 1970.
const EARLIEST: f64 = 946_684_800_000.0;
const LATEST: f64 = 4_102_444_800_000.0;

/// What a plugin gives for one file of saved answers.
#[derive(Debug, Clone, Serialize)]
pub struct Example {
    pub file: String,
    /// The kind of connection it is an answer of, when it says one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connection: Option<String>,
    /// By the names in plugin.json, as the functions returned them.
    pub values: Map<String, Value>,
}

/// So many rows of a list are written out.
const ROWS: usize = 3;

impl Example {
    /// A line for each value, and one for each of the first rows of a list.
    pub fn to_text(&self) -> String {
        let mut text = format!("Plugin results for {}:\n", self.file);
        if self.values.is_empty() {
            text.push_str("  nothing\n");
        }
        for (name, value) in &self.values {
            match value
                .as_array()
                .filter(|all| all.iter().any(Value::is_object))
            {
                Some(rows) => {
                    let many = rows.len();
                    let word = if many == 1 { "row" } else { "rows" };
                    text.push_str(&format!("  {name}: {many} {word}\n"));
                    for row in rows.iter().take(ROWS) {
                        text.push_str(&format!("    {row}\n"));
                    }
                    if many > ROWS {
                        text.push_str(&format!("    and {} more\n", many - ROWS));
                    }
                }
                None => text.push_str(&format!("  {name}: {value}\n")),
            }
        }
        text
    }
}

/// What the plugin in this folder gives for each file of saved answers. Empty without a plugin, or when it can't be run: the check
/// says why.
pub fn examples(root: &Path, helper: &Helper) -> Vec<Example> {
    let mut sink = Sink::new(PLUGIN);
    let doc = exact_file(root, PLUGIN).then(|| read_json(&root.join(PLUGIN), &mut sink));
    match doc.flatten() {
        Some(doc) => run(root, &doc, helper).1,
        None => Vec::new(),
    }
}

/// The script, then the answers. Gives a sink for each file that has something to say, and what came of each file of answers.
pub fn run(root: &Path, doc: &Value, helper: &Helper) -> (Vec<Sink>, Vec<Example>) {
    let mut script_sink = Sink::new(SCRIPT);
    let (mut sinks, mut examples) = (Vec::new(), Vec::new());
    let Some(mut script) = read_script(root, doc, helper, &mut script_sink) else {
        return (vec![script_sink], examples);
    };
    let answers = answer_files(root);
    if answers.is_empty() {
        let mut sink = Sink::new("dev/answer.json");
        sink.add(
            Level::Note,
            Rule::Complete,
            "",
            "checks skipped because dev/answer.json is missing",
            "add one with made-up answers, to try the plugin without its server",
        );
        sinks.push(sink);
    }
    let mut returned = BTreeMap::new();
    let mut ran = false;
    for (file, path) in answers {
        let mut sink = Sink::new(file.clone());
        if let Some(answer) = read_json(&path, &mut sink) {
            crate::explain::check("Answer", &answer, &mut sink);
            if !sink.capped {
                let mut values = Map::new();
                ran |= Trial {
                    doc,
                    answer: &answer,
                    script: &mut script,
                    script_sink: &mut script_sink,
                    sink: &mut sink,
                    returned: &mut returned,
                    values: &mut values,
                }
                .run();
                let connection = answer.get("connection").and_then(Value::as_str);
                examples.push(Example {
                    file,
                    connection: connection.map(str::to_string),
                    values,
                });
            }
        }
        sinks.push(sink);
    }
    if ran {
        let mut sink = Sink::new(PLUGIN);
        for (name, filled) in &returned {
            if !filled {
                sink.add(
                    Level::Note,
                    Rule::Complete,
                    &join("values", name),
                    format!("\"{name}\" is empty in every saved answer"),
                    "add an answer that has it, or check the function",
                );
            }
        }
        for name in declared(doc)
            .keys()
            .filter(|n| !returned.contains_key(n.as_str()))
        {
            sink.warning(
                Rule::Complete,
                &join("values", name),
                format!("nothing the plugin returns for the answers is called \"{name}\""),
                "return it, or take it away",
            );
        }
        sinks.push(sink);
    }
    sinks.push(script_sink);
    (sinks, examples)
}

/// Whether there is a plugin.js.
pub fn is_there(root: &Path) -> bool {
    exact_file(root, SCRIPT)
}

/// What can be said of plugin.js without running it.
pub fn look(root: &Path) -> Sink {
    let mut sink = Sink::new(SCRIPT);
    script_text(root, &mut sink);
    sink
}

/// What is written in plugin.js.
fn script_text(root: &Path, sink: &mut Sink) -> Option<String> {
    let path = root.join(SCRIPT);
    let Some(meta) = fs::metadata(&path)
        .ok()
        .filter(|_| exact_file(root, SCRIPT))
    else {
        sink.error(
            Rule::Complete,
            "",
            "the plugin has no plugin.js",
            "add it: one exported function for each ask",
        );
        return None;
    };
    if meta.len() > LARGEST_SCRIPT {
        sink.error(
            Rule::Format,
            "",
            "plugin.js is larger than 1 MB",
            "split it up",
        );
        return None;
    }
    match fs::read_to_string(&path) {
        Ok(text) => Some(text),
        Err(why) => {
            sink.error(
                Rule::Format,
                "",
                format!("plugin.js cannot be read as text in UTF-8: {why}"),
                "save it as UTF-8",
            );
            None
        }
    }
}

/// plugin.js read, loaded, and held to the asks and the connections that stay open: one exported function for each, and nothing else.
fn read_script(root: &Path, doc: &Value, helper: &Helper, sink: &mut Sink) -> Option<Script> {
    let text = script_text(root, sink)?;
    let script = match Script::load(&text, limits(), helper) {
        Ok(script) => script,
        Err(why) => {
            sink.error(
                Rule::Format,
                "",
                format!("plugin.js does not load: {why}"),
                "fix the reported line. Use an ES module without imports",
            );
            return None;
        }
    };
    let asks: Vec<&str> = doc
        .get("asks")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|a| a.keys().map(String::as_str))
        .collect();
    let live = doc.get("live").and_then(Value::as_object);
    let live: Vec<(&str, bool)> = live
        .into_iter()
        .flatten()
        .map(|(name, one)| (name.as_str(), one.get("refresh").is_none()))
        .collect();
    for (name, needed) in &live {
        if *needed && !script.exports().iter().any(|(n, f)| n == name && *f) {
            sink.error(
                Rule::Complete,
                name,
                format!("plugin.js has no exported function called \"{name}\", and the connection under \"live\" has to have one"),
                format!("add: export function {name}({{ messages }}, {{ kept }}) {{ … }}, or say with \"refresh\" which ask is done again"),
            );
        }
    }
    let known: Vec<&str> = asks
        .iter()
        .copied()
        .chain(live.iter().map(|(name, _)| *name))
        .collect();
    for ask in &asks {
        if !script.exports().iter().any(|(n, f)| n == ask && *f) {
            sink.error(
                Rule::Complete,
                ask,
                format!("plugin.js has no exported function called \"{ask}\", and the ask has to have one"),
                format!("add: export function {ask}(answers, {{ ask }}) {{ … }}"),
            );
        }
    }
    for (name, is_function) in script.exports() {
        if known.contains(&name.as_str()) && *is_function {
            continue;
        }
        let (problem, fix) = if known.contains(&name.as_str()) {
            (
                format!("\"{name}\" is exported, and is not a function"),
                "make it a function".to_string(),
            )
        } else {
            let fix = match nearest(name, known.iter().copied()) {
                Some(near) => format!("did you mean \"{near}\"? Otherwise do not export it"),
                None => "do not export it: only an ask's function is exported".to_string(),
            };
            (
                format!("plugin.js exports \"{name}\", which is not an ask"),
                fix,
            )
        };
        sink.error(Rule::Meaning, name, problem, fix);
    }
    Some(script)
}

/// `dev/answer.json` and `dev/answer-<name>.json`, by file name.
fn answer_files(root: &Path) -> Vec<(String, std::path::PathBuf)> {
    let Ok(found) = entries(&root.join("dev")) else {
        return Vec::new();
    };
    // `DEV/` is not `dev/`: Windows opens it as that, and nothing else lists it so.
    if !exact_folder(root, "dev") {
        return Vec::new();
    }
    found
        .into_iter()
        .filter(|e| !e.folder && !e.link)
        .filter(|e| {
            e.name == "answer.json" || (e.name.starts_with("answer-") && e.name.ends_with(".json"))
        })
        .map(|e| (format!("dev/{}", e.name), e.path))
        .collect()
}

/// What plugin.json declares, by name.
fn declared(doc: &Value) -> BTreeMap<&String, &Value> {
    doc.get("values")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .collect()
}

/// One answer file: every ask run in order, and what each returned held against the values.
struct Trial<'a> {
    doc: &'a Value,
    answer: &'a Value,
    script: &'a mut Script,
    script_sink: &'a mut Sink,
    sink: &'a mut Sink,
    /// The declared names something returned.
    returned: &'a mut BTreeMap<String, bool>,
    /// What the declared ones are.
    values: &'a mut Map<String, Value>,
}

impl Trial<'_> {
    /// Whether any ask ran.
    fn run(&mut self) -> bool {
        let connections = self
            .doc
            .get("connections")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let named = self.answer.get("connection").and_then(Value::as_str);
        let connection = match named {
            Some(id) => connections
                .iter()
                .find(|c| c.get("id").and_then(Value::as_str) == Some(id)),
            None => connections.first().filter(|_| connections.len() == 1),
        };
        if named.is_some() && connection.is_none() {
            self.sink.error(
                Rule::Names,
                "connection",
                format!(
                    "\"{}\" is not one of the plugin's connections",
                    named.unwrap_or_default()
                ),
                "name the id of one",
            );
            return false;
        }
        let fields = self.fields(connection);
        let answers = self
            .answer
            .get("answers")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut last = Map::new();
        // The older readings, and which ask brought them.
        let mut brought = BTreeMap::new();
        let mut ran = false;
        let mut missing = BTreeSet::new();
        let doc = self.doc;
        for name in self.order(named) {
            let ask = &doc["asks"][name.as_str()];
            let before = missing.len();
            let got = self.get((&name, ask), &fields, &answers, &mut missing);
            let extras = Extras {
                last: last.clone(),
                fields: fields.clone(),
                watched: self.watched(ask),
                ..Extras::default()
            };
            let mut asker = |what: &str, params: &Value| {
                let path = ask
                    .get("then")
                    .and_then(|t| t.get(what))
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        Trouble::Refused(format!("\"{what}\" is not one of this ask's \"then\""))
                    })
                    .and_then(|template| fill(template, params).map_err(Trouble::Refused))?;
                answer_of(&answers, &path, &mut missing)
            };
            match self.script.call(&name, &got, &extras, &mut asker) {
                Ok(outcome) => {
                    ran = true;
                    self.logged(&name, &outcome.log);
                    match ask.get("earlier") {
                        Some(_) => self.earlier(&name, &outcome.value, &mut brought),
                        None => self.fit(&name, &outcome.value),
                    }
                    // What `last` holds is the answer as the server sent it, not what the function made of it. An ask whose
                    // answer is missing has none.
                    if missing.len() == before {
                        last.insert(name, got);
                    }
                }
                // What the answers lack is said already, where it is.
                Err(_) if missing.len() > before => {}
                Err(why) => {
                    self.script_sink.error(
                        Rule::Meaning,
                        &name,
                        format!("running it on {} fails: {why}", self.sink.file),
                        "fix the function, or the answers",
                    );
                }
            }
        }
        ran |= self.live(named, &fields, &last);
        for path in &missing {
            self.sink.error(
                Rule::Complete,
                &join("answers", path),
                format!("the plugin asks \"{path}\", and the answers have nothing for it"),
                "add it under \"answers\", or null when it is not there",
            );
        }
        ran
    }

    fn logged(&mut self, name: &str, lines: &[String]) {
        for line in lines {
            let line = format!("log: {line}");
            self.script_sink
                .add(Level::Note, Rule::Meaning, name, line, "");
        }
    }

    /// The function of each connection that stays open, on the messages saved for it, one after the other. Whether any ran.
    fn live(
        &mut self,
        kind: Option<&str>,
        fields: &Map<String, Value>,
        last: &Map<String, Value>,
    ) -> bool {
        let doc = self.doc;
        let saved = self.answer.get("live").and_then(Value::as_object);
        let all = doc.get("live").and_then(Value::as_object);
        for name in saved.into_iter().flatten().map(|(name, _)| name) {
            if !all.is_some_and(|all| all.contains_key(name)) {
                self.sink.error(
                    Rule::Names,
                    &join("live", name),
                    format!(
                        "\"{name}\" is not one of the connections under \"live\" in plugin.json"
                    ),
                    "write its name as it stands there",
                );
            }
        }
        let mut ran = false;
        for (name, one) in all.into_iter().flatten() {
            let own = one.get("connection").and_then(Value::as_str);
            let is_other = own.is_some_and(|own| kind.is_some_and(|kind| kind != own));
            if is_other || !self.script.exports().iter().any(|(n, _)| n == name) {
                continue;
            }
            let Some(messages) = saved
                .and_then(|all| all.get(name))
                .and_then(Value::as_array)
            else {
                self.sink.add(
                    Level::Note,
                    Rule::Complete,
                    &join("live", name),
                    format!("\"{name}\" wasn't tried: there are no messages for it"),
                    "add some under \"live\", as the server sends them after signing in",
                );
                continue;
            };
            let after = one.get("after").and_then(Value::as_str);
            let before = after.and_then(|after| last.get_key_value(after));
            let mut extras = Extras {
                last: before
                    .into_iter()
                    .map(|(name, got)| (name.clone(), got.clone()))
                    .collect(),
                fields: fields.clone(),
                watched: self.watched(one),
                kept: Value::Object(Map::new()),
            };
            let only = one.get("only");
            let mut asker = |_: &str, _: &Value| {
                Err(Trouble::Refused(
                    "a connection that stays open can't ask".into(),
                ))
            };
            for (i, message) in messages.iter().enumerate() {
                if only.is_some_and(|only| !holds(only, message)) {
                    continue;
                }
                let given = serde_json::json!({ "messages": [message] });
                match self.script.call(name, &given, &extras, &mut asker) {
                    Ok(outcome) => {
                        ran = true;
                        self.logged(name, &outcome.log);
                        self.fit(name, &outcome.value);
                        extras.kept = outcome.kept;
                    }
                    Err(why) => {
                        let file = &self.sink.file;
                        let problem =
                            format!("running it on message {} of {file} fails: {why}", i + 1);
                        self.script_sink.error(
                            Rule::Meaning,
                            name,
                            problem,
                            "fix the function, or the message",
                        );
                        break;
                    }
                }
            }
        }
        ran
    }

    /// What the answer says that pages show, for each name the ask watches.
    fn watched(&self, ask: &Value) -> BTreeMap<String, Vec<String>> {
        let texts = |all: &Value| -> Vec<String> {
            let all = all.as_array().into_iter().flatten();
            all.filter_map(Value::as_str).map(str::to_string).collect()
        };
        let names = ask.get("watches").map(texts).unwrap_or_default();
        let shown = |name: &String| self.answer.get("watched")?.get(name).map(texts);
        let one = |name: String| (name.clone(), shown(&name).unwrap_or_default());
        names.into_iter().map(one).collect()
    }

    /// What the user filled in, without the secrets.
    fn fields(&self, connection: Option<&Value>) -> Map<String, Value> {
        let secrets: BTreeSet<&str> = connection
            .and_then(|c| c.get("fields"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|f| f.get("type").and_then(Value::as_str) == Some("secret"))
            .filter_map(|f| f.get("id").and_then(Value::as_str))
            .collect();
        self.answer
            .get("fields")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter(|(k, _)| !secrets.contains(k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }

    /// The asks this answer is for, each after the one it needs.
    fn order(&self, kind: Option<&str>) -> Vec<String> {
        let Some(asks) = self.doc.get("asks").and_then(Value::as_object) else {
            return Vec::new();
        };
        let wanted = |ask: &Value| match (kind, ask.get("connection").and_then(Value::as_str)) {
            (Some(kind), Some(own)) => kind == own,
            _ => true,
        };
        let mut done: Vec<String> = Vec::new();
        for name in asks.keys() {
            let mut chain = Vec::new();
            let mut at = Some(name.as_str());
            while let Some(current) = at {
                if done.iter().any(|d| d == current) || chain.contains(&current) {
                    break;
                }
                chain.push(current);
                at = asks
                    .get(current)
                    .and_then(|a| a.get("after"))
                    .and_then(Value::as_str)
                    .filter(|n| asks.contains_key(*n));
            }
            for current in chain.into_iter().rev() {
                if asks.get(current).is_some_and(wanted) {
                    done.push(current.to_string());
                }
            }
        }
        done
    }

    /// What an ask is given: the answer to each of its `get`s.
    fn get(
        &mut self,
        (name, ask): (&str, &Value),
        fields: &Map<String, Value>,
        answers: &Map<String, Value>,
        missing: &mut BTreeSet<String>,
    ) -> Value {
        let mut got = Map::new();
        for (key, request) in ask
            .get("get")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            if crate::plugin::snmp::reads("", request).is_some() {
                // A device has no paths, so its answers go by their own names.
                let own = format!("{name}.{key}");
                let value = answer_of(answers, &own, missing).unwrap_or(Value::Null);
                got.insert(key.clone(), value);
                continue;
            }
            let template = request
                .as_str()
                .or_else(|| request.get("path").and_then(Value::as_str))
                .unwrap_or_default();
            let value = match fill(template, &Value::Object(fields.clone())) {
                Ok(path) => {
                    // Two that are sent to one path can each have an answer, by their own names.
                    let own = format!("{name}.{key}");
                    let is_own = request.get("method").is_some() && answers.contains_key(&own);
                    let path = if is_own { own } else { path };
                    answer_of(answers, &path, missing).unwrap_or(Value::Null)
                }
                Err(why) => {
                    self.sink.error(
                        Rule::Complete,
                        "fields",
                        why,
                        "add what the user would fill in under \"fields\"",
                    );
                    Value::Null
                }
            };
            got.insert(key.clone(), value);
        }
        Value::Object(got)
    }

    /// The same of older readings: for each name a list of a time and a number. Of one name only the first mistake is said.
    fn earlier(&mut self, ask: &str, value: &Value, brought: &mut BTreeMap<String, String>) {
        let Some(all) = value.as_object() else {
            self.script_sink.error(
                Rule::Meaning,
                ask,
                "return an object with a list of readings per name",
                "return { \"cpu\": [[1767225600000, 12], …] }",
            );
            return;
        };
        for (name, readings) in all {
            let at = join(ask, name);
            let Some(def) = kept(&self.doc["values"], name) else {
                self.script_sink.error(
                    Rule::Names,
                    &at,
                    format!("brings older readings of \"{name}\", which keeps none"),
                    "give it \"history\": true under \"values\", and take the name as it stands there. In a list it is <list>.<key>.<field>",
                );
                continue;
            };
            let kind = |ask: &str| self.doc["asks"][ask].get("connection");
            let is_empty = readings.as_array().is_some_and(Vec::is_empty);
            let other = (!is_empty).then(|| brought.insert(name.clone(), ask.to_string()));
            let other = other.flatten();
            if let Some(other) = other.filter(|other| kind(other) == kind(ask)) {
                self.script_sink.error(
                    Rule::Meaning,
                    &at,
                    format!("\"{other}\" brings older readings of \"{name}\" too, and only the first to come are kept"),
                    "bring all older readings of a value with one ask",
                );
            }
            let pair = |one: &'_ Value| match one.as_array().map(Vec::as_slice) {
                Some([when, number]) if when.is_number() => Some((when.clone(), number.clone())),
                _ => None,
            };
            let pairs = readings.as_array().map(|all| all.iter().map(pair));
            let Some(pairs) = pairs.and_then(|all| all.collect::<Option<Vec<_>>>()) else {
                self.script_sink.error(
                    Rule::Meaning,
                    &at,
                    "isn't a list of [time, number]",
                    "return [[1767225600000, 12], …], with the time in milliseconds since 1970",
                );
                continue;
            };
            let before = self.script_sink.findings.len();
            let mut fit = Fit {
                sink: self.script_sink,
            };
            for (i, (when, number)) in pairs.iter().enumerate() {
                let here = format!("{at}[{i}]");
                fit.time(when, &here);
                fit.value(number, def, &here);
                if fit.sink.findings.len() > before {
                    break;
                }
            }
        }
    }

    /// What came back, held against what plugin.json declares.
    fn fit(&mut self, ask: &str, value: &Value) {
        let Some(map) = value.as_object() else {
            self.script_sink.error(
                Rule::Meaning,
                ask,
                "return an object with one value per name",
                "return { \"cpu\": 12, … }",
            );
            return;
        };
        let values = declared(self.doc);
        for (name, got) in map {
            let found = values
                .iter()
                .find(|(pattern, _)| pattern.as_str() == name)
                .or_else(|| values.iter().find(|(pattern, _)| fits(pattern, name)));
            let at = join(ask, name);
            match found {
                Some((pattern, def)) => {
                    let filled = !matches!(got, Value::Null)
                        && got.as_str().is_none_or(|t| !t.is_empty())
                        && got.as_array().is_none_or(|a| !a.is_empty())
                        && got.as_object().is_none_or(|o| !o.is_empty());
                    *self.returned.entry((*pattern).clone()).or_insert(false) |= filled;
                    self.values.insert(name.clone(), got.clone());
                    Fit {
                        sink: self.script_sink,
                    }
                    .value(got, def, &at);
                }
                None => {
                    let fix = match nearest(name, values.keys().map(|k| k.as_str())) {
                        Some(near) => format!("did you mean \"{near}\"?"),
                        None => "declare it under \"values\" in plugin.json".to_string(),
                    };
                    self.script_sink.error(
                        Rule::Names,
                        &at,
                        format!("returns \"{name}\", which plugin.json does not declare"),
                        fix,
                    );
                }
            }
        }
    }
}

/// A path as the checker fills it in: under an address nobody will ever have.
fn fill(template: &str, from: &Value) -> Result<String, String> {
    let base = Url::parse("https://base.invalid/api/").map_err(|e| e.to_string())?;
    fill_path(template, from, &base).map(|(path, _)| path)
}

/// The saved answer for a path, or the path noted as one the answers lack.
fn answer_of(
    answers: &Map<String, Value>,
    path: &str,
    missing: &mut BTreeSet<String>,
) -> Result<Value, Trouble> {
    match answers.get(path) {
        Some(value) => Ok(value.clone()),
        None => {
            missing.insert(path.to_string());
            Err(Trouble::Refused(format!("no result for \"{path}\"")))
        }
    }
}

/// One returned value held against its declaration.
struct Fit<'a> {
    sink: &'a mut Sink,
}

impl Fit<'_> {
    fn value(&mut self, got: &Value, def: &Value, at: &str) {
        if got.is_null() {
            return;
        }
        let kind = def.get("type").and_then(Value::as_str).unwrap_or("number");
        let is = match kind {
            "number" | "meter" | "time" => got.is_number(),
            "bool" => got.is_boolean(),
            "list" => got.is_array(),
            "series" => got
                .as_array()
                .is_some_and(|a| a.iter().all(Value::is_number)),
            "id" => got.is_string() || got.is_number(),
            _ => got.is_string(),
        };
        if !is {
            self.sink.error(
                Rule::Meaning,
                at,
                format!(
                    "expected {kind} as declared in plugin.json, got {}",
                    kind_of(got)
                ),
                format!("return {} here", wanted(kind)),
            );
            return;
        }
        match kind {
            "number" => self.number(got, def, at),
            "time" => self.time(got, at),
            "word" => self.word(got, def, at),
            "list" => self.list(got, def, at),
            _ => {}
        }
    }

    fn number(&mut self, got: &Value, def: &Value, at: &str) {
        let (Some(n), Some(min), Some(max)) = (
            got.as_f64(),
            def.get("min").and_then(Value::as_f64).or(Some(0.0)),
            def.get("max").and_then(Value::as_f64),
        ) else {
            return;
        };
        if def.get("unit").and_then(Value::as_str) != Some("%") {
            return;
        }
        let slack = (max - min).abs() / 100.0;
        if n < min - slack || n > max + slack {
            self.sink.error(
                Rule::Meaning,
                at,
                format!("is {n}%, outside {min} to {max}"),
                "percentages range from 0 to 100. Multiply fractions by 100 or adjust \"min\" and \"max\"",
            );
        }
    }

    fn time(&mut self, got: &Value, at: &str) {
        if let Some(t) = got.as_f64()
            && !(EARLIEST..=LATEST).contains(&t)
        {
            self.sink.error(
                Rule::Meaning,
                at,
                format!("invalid timestamp {t}. Expected milliseconds since 1970 for a date between 2000 and 2100"),
                "multiply seconds by 1000",
            );
        }
    }

    fn word(&mut self, got: &Value, def: &Value, at: &str) {
        let (Some(word), Some(states)) =
            (got.as_str(), def.get("states").and_then(Value::as_object))
        else {
            return;
        };
        if !states.contains_key(word) {
            self.sink.warning(
                Rule::Meaning,
                at,
                format!("unknown state \"{word}\""),
                "add it to \"states\", so it has a colour",
            );
        }
    }

    fn list(&mut self, got: &Value, def: &Value, at: &str) {
        let key = def.get("key").and_then(Value::as_str).unwrap_or_default();
        let fields = def.get("fields").and_then(Value::as_object);
        let mut keys: BTreeMap<String, usize> = BTreeMap::new();
        for (i, item) in got.as_array().into_iter().flatten().enumerate() {
            let here = format!("{at}[{i}]");
            let Some(item) = item.as_object() else {
                self.sink.error(
                    Rule::Meaning,
                    &here,
                    format!("expected a list item object, got {}", kind_of(item)),
                    "make each item an object",
                );
                continue;
            };
            match item.get(key).filter(|k| !k.is_null()) {
                None => self.sink.error(
                    Rule::Meaning,
                    &here,
                    format!("missing item identifier \"{key}\""),
                    format!("give every item a \"{key}\""),
                ),
                Some(k) => {
                    let plain = k.as_str().map_or_else(|| k.to_string(), str::to_string);
                    if let Some(first) = keys.insert(safe(&plain), i) {
                        self.sink.error(
                            Rule::Meaning,
                            &here,
                            format!("duplicate \"{key}\" after formatting. Item {first} also uses \"{plain}\""),
                            format!("make each \"{key}\" different"),
                        );
                    }
                }
            }
            for (name, part) in item {
                match fields.and_then(|f| f.get(name)) {
                    Some(field) => self.value(part, field, &join(&here, name)),
                    None => {
                        let names = fields
                            .into_iter()
                            .flat_map(|f| f.keys().map(String::as_str));
                        let fix = match nearest(name, names) {
                            Some(near) => format!("did you mean \"{near}\"?"),
                            None => {
                                "declare it under \"fields\" of the list in plugin.json".to_string()
                            }
                        };
                        self.sink.error(
                            Rule::Names,
                            &join(&here, name),
                            format!("undeclared list field \"{name}\" in plugin.json"),
                            fix,
                        );
                    }
                }
            }
        }
    }
}

fn wanted(kind: &str) -> &'static str {
    match kind {
        "number" | "meter" | "time" => "a number",
        "bool" => "true or false",
        "list" => "an array of objects",
        "series" => "an array of numbers",
        _ => "text",
    }
}
