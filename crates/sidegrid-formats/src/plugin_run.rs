//! Runs a plugin's script on the answers saved in `dev/`, and holds what it returns against plugin.json.
use crate::explain::join;
use crate::finding::{Level, Rule, Sink};
use crate::names::nearest;
use crate::package::{entries, read_json};
use crate::widget::safe;
use serde_json::{Map, Value};
use sidegrid_scripts::{Extras, Helper, Limits, Script, Trouble};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const SCRIPT: &str = "plugin/plugin.js";
const LARGEST_SCRIPT: u64 = 1024 * 1024;
/// A time before the year 2000 or after 2100 is not in milliseconds since 1970.
const EARLIEST: f64 = 946_684_800_000.0;
const LATEST: f64 = 4_102_444_800_000.0;

/// The script, then the answers. Gives a sink for each file that has something to say.
pub fn run(root: &Path, doc: &Value, helper: &Helper) -> Vec<Sink> {
    let mut script_sink = Sink::new(SCRIPT);
    let mut sinks = Vec::new();
    let Some(mut script) = read_script(root, doc, helper, &mut script_sink) else {
        return vec![script_sink];
    };
    let answers = answer_files(root);
    if answers.is_empty() {
        let mut sink = Sink::new("dev/answer.json");
        sink.add(
            Level::Note,
            Rule::Complete,
            "",
            "there is no dev/answer.json, so the asks were not run",
            "add one with made-up answers, to try the plugin without its server",
        );
        sinks.push(sink);
    }
    let mut returned = BTreeSet::new();
    let mut ran = false;
    for (file, path) in answers {
        let mut sink = Sink::new(file);
        if let Some(answer) = read_json(&path, &mut sink) {
            crate::explain::check("Answer", &answer, &mut sink);
            if !sink.capped {
                ran |= Trial {
                    doc,
                    answer: &answer,
                    script: &mut script,
                    script_sink: &mut script_sink,
                    sink: &mut sink,
                    returned: &mut returned,
                }
                .run();
            }
        }
        sinks.push(sink);
    }
    if ran {
        let mut sink = Sink::new("plugin/plugin.json");
        for name in declared(doc)
            .keys()
            .filter(|n| !returned.contains(n.as_str()))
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
    sinks
}

/// plugin.js read, loaded, and held to the asks: one exported function for each, and nothing else.
fn read_script(root: &Path, doc: &Value, helper: &Helper, sink: &mut Sink) -> Option<Script> {
    let path = root.join(SCRIPT);
    let Ok(meta) = fs::metadata(&path) else {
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
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(why) => {
            sink.error(
                Rule::Format,
                "",
                format!("plugin.js cannot be read as text in UTF-8: {why}"),
                "save it as UTF-8",
            );
            return None;
        }
    };
    let script = match Script::load(&text, Limits::default(), helper) {
        Ok(script) => script,
        Err(why) => {
            sink.error(
                Rule::Format,
                "",
                format!("plugin.js does not load: {why}"),
                "fix it where it says; it is an ES module with no imports",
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
        if asks.contains(&name.as_str()) && *is_function {
            continue;
        }
        let (problem, fix) = if asks.contains(&name.as_str()) {
            (
                format!("\"{name}\" is exported, and is not a function"),
                "make it a function".to_string(),
            )
        } else {
            let fix = match nearest(name, asks.iter().copied()) {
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
    returned: &'a mut BTreeSet<String>,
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
        let mut ran = false;
        let mut missing = BTreeSet::new();
        let doc = self.doc;
        for name in self.order(named) {
            let ask = &doc["asks"][name.as_str()];
            let got = self.get(ask, &fields, &answers, &mut missing);
            let extras = Extras {
                last: last.clone(),
                fields: fields.clone(),
            };
            let before = missing.len();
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
                    for line in &outcome.log {
                        self.script_sink.add(
                            Level::Note,
                            Rule::Meaning,
                            &name,
                            format!("log: {line}"),
                            "",
                        );
                    }
                    self.fit(&name, &outcome.value);
                    last.insert(name, outcome.value);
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
                    .and_then(|a| a.get("needs"))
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
        ask: &Value,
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
            let template = request
                .as_str()
                .or_else(|| request.get("path").and_then(Value::as_str))
                .unwrap_or_default();
            let value = match fill(template, &Value::Object(fields.clone())) {
                Ok(path) => answer_of(answers, &path, missing).unwrap_or(Value::Null),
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

    /// What came back, held against what plugin.json declares.
    fn fit(&mut self, ask: &str, value: &Value) {
        let Some(map) = value.as_object() else {
            self.script_sink.error(
                Rule::Meaning,
                ask,
                "the function has to return an object: a value for each name",
                "return { \"cpu\": 12, … }",
            );
            return;
        };
        let values = declared(self.doc);
        for (name, got) in map {
            let found = values
                .iter()
                .find(|(pattern, _)| pattern.as_str() == name)
                .or_else(|| {
                    values
                        .iter()
                        .find(|(pattern, _)| pattern_fits(pattern, name))
                });
            let at = join(ask, name);
            match found {
                Some((pattern, def)) => {
                    self.returned.insert((*pattern).clone());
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

/// A declared name with `*` for a part fits any name that has something there.
fn pattern_fits(pattern: &str, name: &str) -> bool {
    let (p, n): (Vec<&str>, Vec<&str>) = (pattern.split('.').collect(), name.split('.').collect());
    p.len() == n.len() && p.iter().zip(&n).all(|(p, n)| *p == "*" || p == n)
}

/// What a text with names in braces comes to, with those names taken from `from`. Done in one pass over the template, so
/// what is filled in is never read as a template itself, and each part is written so it stays one part of the path.
fn fill(template: &str, from: &Value) -> Result<String, String> {
    let mut text = String::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        text.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('}') else {
            return Err(format!("\"{template}\" has a {{ that is never closed"));
        };
        let name = &rest[open + 1..open + close];
        let part = match from.get(name) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Number(n)) => n.to_string(),
            Some(Value::Bool(b)) => b.to_string(),
            _ => {
                return Err(format!(
                    "\"{template}\" needs {{{name}}}, and there is none"
                ));
            }
        };
        text.push_str(&encode(&part));
        rest = &rest[open + close + 1..];
    }
    text.push_str(rest);
    Ok(text)
}

/// One part of a path with what could end it, or change where it goes, written as %-codes.
fn encode(part: &str) -> String {
    if part == "." || part == ".." {
        return part.replace('.', "%2E");
    }
    let mut out = String::new();
    for c in part.chars() {
        if matches!(c, '/' | '?' | '#' | '%' | '@' | '\\') || c.is_control() {
            let mut bytes = [0; 4];
            for byte in c.encode_utf8(&mut bytes).bytes() {
                out.push_str(&format!("%{byte:02X}"));
            }
        } else {
            out.push(c);
        }
    }
    out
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
            Err(Trouble::Refused(format!(
                "the answers have nothing for \"{path}\""
            )))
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
                format!("is {}, and plugin.json says {kind}", describe(got)),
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
                "a percentage is 0 to 100: multiply a share by 100, or change \"min\" and \"max\"",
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
                format!("is {t}, which is not a time in milliseconds since 1970 (it is not between the years 2000 and 2100)"),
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
                format!("is \"{word}\", which has no entry under \"states\""),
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
                    format!("is {}, and a list holds objects", describe(item)),
                    "make each item an object",
                );
                continue;
            };
            match item.get(key).filter(|k| !k.is_null()) {
                None => self.sink.error(
                    Rule::Meaning,
                    &here,
                    format!("has no \"{key}\", which names each item of the list"),
                    format!("give every item a \"{key}\""),
                ),
                Some(k) => {
                    let plain = k.as_str().map_or_else(|| k.to_string(), str::to_string);
                    if let Some(first) = keys.insert(safe(&plain), i) {
                        self.sink.error(
                            Rule::Meaning,
                            &here,
                            format!("has the same \"{key}\" as item {first} once it is made safe to be a name: \"{plain}\""),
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
                            format!("is a field of the list that plugin.json does not declare: \"{name}\""),
                            fix,
                        );
                    }
                }
            }
        }
    }
}

fn describe(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "true or false",
        Value::Number(_) => "a number",
        Value::String(_) => "text",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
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
