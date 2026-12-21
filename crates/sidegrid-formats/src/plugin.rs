//! What a plugin.json says that the schema cannot: that its fields, asks, commands and connections fit together, and
//! that no secret goes where the plugin's code or the network could read it.
use crate::explain::join;
use crate::finding::{Rule, Sink};
use crate::names::nearest;
use crate::source;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

pub fn check(doc: &Value, known: &dyn Fn(&str) -> bool, sink: &mut Sink) {
    source::check(doc, sink);
    source::bounds(doc, known, sink);
    let connections = doc
        .get("connections")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let kinds = Kinds::of(connections, sink);
    for (i, connection) in connections.iter().enumerate() {
        let at = format!("connections[{i}]");
        if connection.get("address").and_then(Value::as_str) == Some("yours")
            && connection.get("example").is_none()
        {
            sink.warning(
                Rule::Complete,
                &at,
                "a connection the user types the address of has no \"example\"",
                "add \"example\": what an address looks like",
            );
        }
        if let Some(auth) = connection.get("auth") {
            auth_fits(auth, &kinds.fields_of(connection), &join(&at, "auth"), sink);
        }
    }
    let asks = doc.get("asks").and_then(Value::as_object);
    for (name, ask) in asks.into_iter().flatten() {
        self::ask(name, ask, asks, &kinds, sink);
    }
    for (name, command) in doc
        .get("commands")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        self::command(name, command, asks, &kinds, sink);
    }
}

/// The kinds of connection the plugin has, by id, and what each has the user fill in.
struct Kinds<'a> {
    all: Vec<&'a Value>,
}

/// A field the user fills in: its type, and so whether it is a secret.
type Fields<'a> = BTreeMap<&'a str, &'a str>;

impl<'a> Kinds<'a> {
    fn of(connections: &'a [Value], sink: &mut Sink) -> Self {
        let mut seen = BTreeSet::new();
        for (i, connection) in connections.iter().enumerate() {
            let at = format!("connections[{i}]");
            if let Some(id) = connection.get("id").and_then(Value::as_str)
                && !seen.insert(id)
            {
                sink.error(
                    Rule::Names,
                    &join(&at, "id"),
                    format!("two connections are called \"{id}\""),
                    "give each kind its own id",
                );
            }
            let mut fields = BTreeSet::new();
            for (j, field) in connection
                .get("fields")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .enumerate()
            {
                if let Some(id) = field.get("id").and_then(Value::as_str)
                    && !fields.insert(id)
                {
                    sink.error(
                        Rule::Names,
                        &format!("{at}.fields[{j}].id"),
                        format!("two fields are called \"{id}\""),
                        "give each field its own id",
                    );
                }
            }
        }
        Self {
            all: connections.iter().collect(),
        }
    }

    fn fields_of(&self, connection: &'a Value) -> Fields<'a> {
        connection
            .get("fields")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|f| Some((f.get("id")?.as_str()?, f.get("type")?.as_str()?)))
            .collect()
    }

    /// The connection a thing is for: the one it names, or the only one there is. Says what is wrong when it is neither.
    fn pick(&self, named: Option<&str>, at: &str, sink: &mut Sink) -> Option<&'a Value> {
        match named {
            Some(id) => {
                let found = self
                    .all
                    .iter()
                    .copied()
                    .find(|c| c.get("id").and_then(Value::as_str) == Some(id));
                if found.is_none() {
                    let ids = self
                        .all
                        .iter()
                        .filter_map(|c| c.get("id").and_then(Value::as_str));
                    let fix = match nearest(id, ids.clone()) {
                        Some(near) => format!("did you mean \"{near}\"?"),
                        None => format!("use one of: {}", ids.collect::<Vec<_>>().join(", ")),
                    };
                    sink.error(
                        Rule::Names,
                        &join(at, "connection"),
                        format!("\"{id}\" is not one of the plugin's connections"),
                        fix,
                    );
                }
                found
            }
            None if self.all.len() == 1 => self.all.first().copied(),
            None => {
                if self.all.len() > 1 {
                    sink.error(
                        Rule::Complete,
                        at,
                        "the plugin has several kinds of connection, and this does not say which it is for",
                        "add \"connection\": the id of one",
                    );
                }
                None
            }
        }
    }
}

fn auth_fits(auth: &Value, fields: &Fields<'_>, at: &str, sink: &mut Sink) {
    let field = |name: &str, wanted: &str, key: &str, sink: &mut Sink| {
        let here = join(at, key);
        match fields.get(name) {
            None => sink.error(
                Rule::Names,
                &here,
                format!("\"{name}\" is not one of the connection's fields"),
                near_field(name, fields),
            ),
            Some(kind) if *kind != wanted => {
                let (how, fix) = if wanted == "secret" {
                    (
                        "is not a secret",
                        "make it a field of type \"secret\": a key or a password is kept sealed",
                    )
                } else {
                    ("is a secret", "use a text field for a name")
                };
                sink.error(Rule::Meaning, &here, format!("\"{name}\" {how}"), fix);
            }
            Some(_) => {}
        }
    };
    if let Some(name) = auth.get("bearer").and_then(Value::as_str) {
        field(name, "secret", "bearer", sink);
    }
    if let Some([user, password]) = auth
        .get("basic")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
    {
        if let Some(user) = user.as_str() {
            field(user, "text", "basic[0]", sink);
        }
        if let Some(password) = password.as_str() {
            field(password, "secret", "basic[1]", sink);
        }
    }
    for way in ["headers", "query"] {
        for (name, value) in auth
            .get(way)
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let here = join(&join(at, way), name);
            for field in value.as_str().map(braces).unwrap_or_default() {
                if !fields.contains_key(field) {
                    sink.error(
                        Rule::Names,
                        &here,
                        format!("\"{field}\" is not one of the connection's fields"),
                        near_field(field, fields),
                    );
                }
            }
        }
    }
}

fn near_field(name: &str, fields: &Fields<'_>) -> String {
    match nearest(name, fields.keys().copied()) {
        Some(near) => format!("did you mean \"{near}\"?"),
        None if fields.is_empty() => {
            "the connection has no fields: add one under \"fields\"".into()
        }
        None => format!(
            "use one of: {}",
            fields.keys().copied().collect::<Vec<_>>().join(", ")
        ),
    }
}

/// What is in braces in a text.
pub fn braces(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        found.push(&rest[open + 1..open + close]);
        rest = &rest[open + close + 1..];
    }
    found
}

/// A path or body the app sends: what is in braces is a field, or something the command is given. A secret is neither:
/// a path or a body can be read by the server's logs and by anyone who sees the traffic.
fn filled(text: &str, fields: &Fields<'_>, given: &BTreeSet<&str>, at: &str, sink: &mut Sink) {
    for name in braces(text) {
        if given.contains(name) {
            continue;
        }
        match fields.get(name) {
            Some(&"secret") => sink.error(
                Rule::Meaning,
                at,
                format!("\"{name}\" is a secret, and a secret is only for signing in"),
                "sign in with \"auth\" instead",
            ),
            Some(_) => {}
            None => sink.error(
                Rule::Names,
                at,
                format!(
                    "{{{name}}} is not one of the connection's fields{}",
                    if given.is_empty() {
                        ""
                    } else {
                        " or of what the command is given"
                    }
                ),
                near_field(name, fields),
            ),
        }
    }
}

fn strings<'a>(value: &'a Value, found: &mut Vec<(String, &'a str)>, at: &str) {
    match value {
        Value::String(text) => found.push((at.to_string(), text)),
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                strings(item, found, &format!("{at}[{i}]"));
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                strings(item, found, &join(at, key));
            }
        }
        _ => {}
    }
}

fn ask(
    name: &str,
    ask: &Value,
    asks: Option<&Map<String, Value>>,
    kinds: &Kinds<'_>,
    sink: &mut Sink,
) {
    let at = join("asks", name);
    let connection = kinds.pick(ask.get("connection").and_then(Value::as_str), &at, sink);
    let fields = connection.map(|c| kinds.fields_of(c));
    if let (Some(fields), Some(gets)) = (&fields, ask.get("get").and_then(Value::as_object)) {
        for (key, request) in gets {
            let path = request
                .as_str()
                .or_else(|| request.get("path").and_then(Value::as_str));
            if let Some(path) = path {
                filled(
                    path,
                    fields,
                    &BTreeSet::new(),
                    &format!("{at}.get.{key}"),
                    sink,
                );
            }
        }
    }
    if let Some(needs) = ask.get("needs").and_then(Value::as_str) {
        match asks.and_then(|a| a.get(needs)) {
            None => sink.error(
                Rule::Names,
                &join(&at, "needs"),
                format!("\"{needs}\" is not one of the asks"),
                ask_fix(needs, asks),
            ),
            Some(_) if circle(name, asks) => sink.error(
                Rule::Meaning,
                &join(&at, "needs"),
                format!("\"{name}\" needs itself, through the asks it needs"),
                "an ask can only need one that comes before it",
            ),
            Some(_) => {}
        }
    }
}

/// Whether following `needs` from an ask leads back to it.
fn circle(start: &str, asks: Option<&Map<String, Value>>) -> bool {
    let mut at = start;
    for _ in 0..=asks.map_or(0, Map::len) {
        let Some(next) = asks
            .and_then(|a| a.get(at))
            .and_then(|a| a.get("needs"))
            .and_then(Value::as_str)
        else {
            return false;
        };
        if next == start {
            return true;
        }
        at = next;
    }
    false
}

fn ask_fix(name: &str, asks: Option<&Map<String, Value>>) -> String {
    let names = asks.into_iter().flat_map(|a| a.keys().map(String::as_str));
    match nearest(name, names.clone()) {
        Some(near) => format!("did you mean \"{near}\"?"),
        None => format!("use one of: {}", names.collect::<Vec<_>>().join(", ")),
    }
}

fn command(
    name: &str,
    command: &Value,
    asks: Option<&Map<String, Value>>,
    kinds: &Kinds<'_>,
    sink: &mut Sink,
) {
    let at = join("commands", name);
    let connection = kinds.pick(command.get("connection").and_then(Value::as_str), &at, sink);
    if let Some(then) = command.get("then").and_then(Value::as_str)
        && !asks.is_some_and(|a| a.contains_key(then))
    {
        sink.error(
            Rule::Names,
            &join(&at, "then"),
            format!("\"{then}\" is not one of the asks"),
            ask_fix(then, asks),
        );
    }
    let (Some(connection), Some(send)) = (connection, command.get("send")) else {
        return;
    };
    let fields = kinds.fields_of(connection);
    let given: BTreeSet<&str> = command
        .get("with")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|w| w.keys().map(String::as_str))
        .collect();
    let mut texts = Vec::new();
    if let Some(path) = send.get("path").and_then(Value::as_str) {
        texts.push((join(&at, "send.path"), path));
    }
    if let Some(body) = send.get("body") {
        strings(body, &mut texts, &join(&at, "send.body"));
    }
    for (here, text) in texts {
        filled(text, &fields, &given, &here, sink);
    }
}
