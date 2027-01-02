//! What a plugin.json says that the schema cannot: that its fields, asks, commands and connections fit together, and
//! that no secret goes where the plugin's code or the network could read it.
use crate::explain::join;
use crate::finding::{Rule, Sink};
use crate::names::nearest;
use crate::source;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use url::{Host, Url};

pub mod earlier;
pub mod live;
pub mod snmp;

/// Headers that say who is being talked to, or how: a sign-in can't change them.
const FORBIDDEN_HEADERS: [&str; 5] = [
    "host",
    "content-length",
    "transfer-encoding",
    "connection",
    "cookie",
];

/// What is wrong with a path under a connection, or none. A path is only ever a place under the connection's own address, so
/// nothing in it may say another place, or hide where it goes.
pub fn path_problem(path: &str) -> Option<&'static str> {
    let lower = path.to_ascii_lowercase();
    let scheme = path.split_once(':').is_some_and(|(s, _)| {
        s.starts_with(|c: char| c.is_ascii_alphabetic()) && !s.contains(['/', '?', '#'])
    });
    if scheme {
        Some("starts with a scheme: a path stays under the connection's own address")
    } else if path.starts_with('/') || path.contains("//") {
        Some("has a // or starts with a /: it would not stay under the connection's address")
    } else if path.contains('@') {
        Some("has an @, which can send it to another host")
    } else if path.starts_with(['.', '{']) {
        Some("starts with a . or a {: start it with a name")
    } else if path.contains('\\') {
        Some("has a backslash")
    } else if path
        .split(['/', '?', '#'])
        .any(|part| part == ".." || part == ".")
    {
        Some("has a . or .. part, which leaves the connection's address")
    } else if ["%2e", "%2f", "%5c"]
        .iter()
        .any(|code| lower.contains(code))
    {
        Some("hides a . / or backslash behind a %: write it out")
    } else {
        None
    }
}

/// What is wrong with the address of a server on the internet, or none: it has to be a public name over https.
pub fn public_problem(address: &str) -> Option<String> {
    let Ok(url) = Url::parse(address) else {
        return Some(format!("\"{address}\" is not an address"));
    };
    let name = match url.host() {
        // A name may end in a dot, and then it is the same name.
        Some(Host::Domain(name)) => name.trim_end_matches('.').to_ascii_lowercase(),
        Some(_) => return Some("an address of numbers is not a public name".into()),
        None => return Some(format!("\"{address}\" has no name")),
    };
    let private = ["localhost", "local", "lan", "internal", "home.arpa", "box"];
    if private
        .iter()
        .any(|p| name == *p || name.ends_with(&format!(".{p}")))
    {
        Some(format!(
            "\"{name}\" is on this computer or on a network of the user's own"
        ))
    } else if !name.contains('.') {
        Some(format!("\"{name}\" has no dot: it is not a public name"))
    } else if url.port().is_some_and(|p| p != 443) {
        Some("only port 443 is used for a fixed address".into())
    } else {
        None
    }
}

/// Whether a sign-in has several cookies.
pub fn has_cookies(doc: &Value) -> bool {
    let all = doc.get("connections").and_then(Value::as_array);
    let mut all = all.into_iter().flatten();
    all.any(|one| {
        let cookie = one.pointer("/auth/session/cookie");
        cookie.is_some_and(Value::is_array)
    })
}

pub fn check(doc: &Value, known: &dyn Fn(&str) -> bool, sink: &mut Sink) {
    source::check(doc, sink);
    source::bounds(doc, known, sink);
    let connections = doc
        .get("connections")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let kinds = Kinds::of(connections, sink);
    short_fits(doc, sink);
    if !connections.is_empty() {
        joined_fit(doc, sink);
    }
    for (i, address) in doc
        .get("hosts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .enumerate()
    {
        if let Some(why) = public_problem(address) {
            sink.error(
                Rule::Meaning,
                &format!("hosts[{i}]"),
                why,
                "name a server on the internet, over https, on the usual port",
            );
        }
    }
    let every: Vec<Fields<'_>> = connections.iter().map(|c| kinds.fields_of(c)).collect();
    for (i, path) in doc
        .get("pictures")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .enumerate()
    {
        let at = format!("pictures[{i}]");
        path_fits(path, &at, sink);
        stars_fit(path, &at, sink);
        for name in braces(path) {
            let all: Vec<&&str> = every.iter().filter_map(|f| f.get(name)).collect();
            if all.contains(&&"secret") {
                secret_in_path(name, &at, sink);
            } else if all.is_empty() {
                sink.error(
                    Rule::Names,
                    &at,
                    format!("{{{name}}} is not a field of any connection"),
                    "name a field the user fills in",
                );
            }
        }
    }
    for (i, connection) in connections.iter().enumerate() {
        let at = format!("connections[{i}]");
        if let Some(address) = connection
            .get("address")
            .and_then(Value::as_str)
            .filter(|a| *a != "yours")
            && let Some(why) = public_problem(address)
        {
            sink.error(
                Rule::Meaning,
                &join(&at, "address"),
                why,
                "a fixed address is a server on the internet; for one on the user's own network use \"yours\"",
            );
        }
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
        snmp::connection(connection, &at, sink);
    }
    let asks = doc.get("asks").and_then(Value::as_object);
    let open = doc.get("live").and_then(Value::as_object);
    let values = doc.get("values").and_then(Value::as_object);
    for (name, ask) in asks.into_iter().flatten() {
        self::ask(name, ask, asks, &kinds, sink);
        live::stands_in(name, ask, open, sink);
        watches_fit(ask, values, &join("asks", name), sink);
    }
    for (name, one) in open.into_iter().flatten() {
        live::check(name, one, asks, &kinds, sink);
        watches_fit(one, values, &join("live", name), sink);
    }
    for (name, command) in doc
        .get("commands")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        self::command(name, command, asks, &kinds, sink);
    }
    snmp::no_web(doc, connections, &kinds, sink);
    earlier::check(doc, sink);
}

/// An alert names a row of a list by the row, so a field has no use for a short name.
fn short_fits(doc: &Value, sink: &mut Sink) {
    let values = doc.get("values").and_then(Value::as_object);
    for (name, value) in values.into_iter().flatten() {
        let fields = value.get("fields").and_then(Value::as_object);
        for (field, _) in fields
            .into_iter()
            .flatten()
            .filter(|(_, def)| def.get("short").is_some())
        {
            sink.warning(
                Rule::Meaning,
                &join(
                    &join(&join(&join("values", name), "fields"), field),
                    "short",
                ),
                "the short name of a field in a list isn't shown: alerts use the name of the row",
                "leave it out",
            );
        }
    }
}

/// A card can show several connections, and then each row of a list says which one it is from.
fn joined_fit(doc: &Value, sink: &mut Sink) {
    let values = doc.get("values").and_then(Value::as_object);
    for (name, value) in values.into_iter().flatten() {
        let fields = value.get("fields").and_then(Value::as_object);
        for field in ["key", "from"] {
            if fields.is_some_and(|fields| fields.contains_key(field)) {
                sink.error(
                    Rule::Meaning,
                    &join(&join(&join("values", name), "fields"), field),
                    format!("on a card with several connections Sidegrid writes its own \"{field}\" in every row, over this one"),
                    "call the field something else",
                );
            }
        }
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
                        "specify which connection type this plugin uses",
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
    if let Some(session) = auth.get("session") {
        session_fits(session, fields, &join(at, "session"), sink);
    }
    let mut secret_used = false;
    for way in ["headers", "query"] {
        for (name, value) in auth
            .get(way)
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let here = join(&join(at, way), name);
            held_fits(way, name, value, &here, sink);
            for field in value.as_str().map(braces).unwrap_or_default() {
                secret_used |= fields.get(field) == Some(&"secret");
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
    if (auth.get("headers").is_some() || auth.get("query").is_some()) && !secret_used {
        no_secret(
            at,
            "put a field of type \"secret\" in braces in a header or the query",
            sink,
        );
    }
}

fn path_fits(path: &str, at: &str, sink: &mut Sink) {
    if let Some(why) = path_problem(path) {
        sink.error(
            Rule::Meaning,
            at,
            format!("\"{path}\" {why}"),
            "write a path such as api/nodes",
        );
    }
}

/// In a picture's path a `*` stands for a whole part, below one with a name. After the `?` it is only a letter.
fn stars_fit(path: &str, at: &str, sink: &mut Sink) {
    let before = path.split(['?', '#']).next().unwrap_or_default();
    let mut parts = before.split('/');
    let is_first = parts.next().is_some_and(|part| part.contains('*'));
    if is_first || parts.any(|part| part.contains('*') && part != "*") {
        sink.error(
            Rule::Meaning,
            at,
            format!("\"{path}\" has a * that is not a whole part of the path, or is its first"),
            "write a path such as Items/*/Images/Primary",
        );
    }
}

/// What is sent is JSON or a form, and a form always goes with POST.
fn sent_fits(send: &Value, at: &str, sink: &mut Sink) {
    let has = |key: &str| send.get(key).is_some();
    let is_post = send.get("method").and_then(Value::as_str) == Some("POST");
    if has("body") && has("form") {
        sink.error(
            Rule::Meaning,
            at,
            "choose a request body or a form, not both",
            "take one of them away",
        );
    }
    if has("form") && !is_post {
        sink.error(
            Rule::Meaning,
            &join(at, "form"),
            "a form is only sent with POST",
            "say \"method\": \"POST\", or send a \"body\"",
        );
    }
}

/// The texts of what is sent, with where each stands.
fn texts_of<'a>(send: &'a Value, at: &str) -> Vec<(String, &'a str)> {
    let mut texts = Vec::new();
    for key in ["body", "form"] {
        if let Some(part) = send.get(key) {
            strings(part, &mut texts, &join(at, key));
        }
    }
    texts
}

/// A sign-in by a session: what is sent for it has a secret, and what comes back has one way to be sent along.
fn session_fits(session: &Value, fields: &Fields<'_>, at: &str, sink: &mut Sink) {
    if let Some(path) = session.get("path").and_then(Value::as_str) {
        let here = join(at, "path");
        path_fits(path, &here, sink);
        filled(path, fields, &BTreeSet::new(), &here, sink);
    }
    let has = |key: &str| session.get(key).is_some();
    if has("body") == has("form") {
        sink.error(
            Rule::Complete,
            at,
            "a sign-in by a session sends a \"form\" or a \"body\", and one of them",
            "add \"form\": { \"username\": \"{user}\", \"password\": \"{password}\" }",
        );
    }
    let mut secret_used = false;
    for (here, text) in texts_of(session, at) {
        for name in braces(text) {
            secret_used |= fields.get(name) == Some(&"secret");
            if !fields.contains_key(name) {
                sink.error(
                    Rule::Names,
                    &here,
                    format!("\"{name}\" is not one of the connection's fields"),
                    near_field(name, fields),
                );
            }
        }
    }
    if !secret_used {
        no_secret(
            at,
            "put a field of type \"secret\" in braces in what is sent",
            sink,
        );
    }
    let ways = has("headers") || has("query");
    if has("cookie") == has("at") || has("at") != ways {
        sink.error(
            Rule::Complete,
            at,
            "it doesn't say in one way what comes back and how that is sent along",
            "add \"cookie\" with its name or a list of names, or \"at\" with \"headers\" or \"query\" that hold {session}",
        );
    }
    let cookies = session.get("cookie").and_then(Value::as_array);
    let mut seen = BTreeSet::new();
    for (i, name) in cookies.into_iter().flatten().enumerate() {
        if let Some(name) = name.as_str().filter(|name| !seen.insert(*name)) {
            sink.error(
                Rule::Names,
                &format!("{}[{i}]", join(at, "cookie")),
                format!("the cookie \"{name}\" is named twice"),
                "take one of them away",
            );
        }
    }
    for way in ["headers", "query"] {
        let all = session.get(way).and_then(Value::as_object);
        for (name, value) in all.into_iter().flatten() {
            let here = join(&join(at, way), name);
            held_fits(way, name, value, &here, sink);
            let all = value.as_str().map(braces).unwrap_or_default();
            if all.is_empty() || all.iter().any(|name| *name != "session") {
                sink.error(
                    Rule::Names,
                    &here,
                    "it holds the session, and nothing else in braces",
                    "write {session} in it",
                );
            }
        }
    }
}

fn no_secret(at: &str, fix: &str, sink: &mut Sink) {
    sink.error(
        Rule::Meaning,
        at,
        "this sign-in uses no secret field, so it signs in with nothing the user keeps sealed",
        fix,
    );
}

/// A header or a word in the address that signs in: its name is one it may have, and it stands on one line.
fn held_fits(way: &str, name: &str, value: &Value, here: &str, sink: &mut Sink) {
    if way == "headers" && FORBIDDEN_HEADERS.contains(&name.to_ascii_lowercase().as_str()) {
        sink.error(
            Rule::Meaning,
            here,
            format!("a sign-in can't set the header \"{name}\""),
            "use Authorization, or a header of your own such as X-Api-Key",
        );
    }
    if value
        .as_str()
        .is_some_and(|v| v.chars().any(char::is_control))
    {
        sink.error(
            Rule::Meaning,
            here,
            "a header or a query holds no line break or other control character",
            "write it on one line",
        );
    }
}

fn secret_in_path(name: &str, at: &str, sink: &mut Sink) {
    sink.error(
        Rule::Meaning,
        at,
        format!("\"{name}\" is a secret, and a secret is only for signing in"),
        "sign in with \"auth\" instead",
    );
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
            Some(&"secret") => secret_in_path(name, at, sink),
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
    if let Some(connection) = connection {
        snmp::ask(ask, connection, &at, sink);
    }
    if let (Some(fields), Some(gets)) = (&fields, ask.get("get").and_then(Value::as_object)) {
        for (key, request) in gets {
            let path = request
                .as_str()
                .or_else(|| request.get("path").and_then(Value::as_str));
            if let Some(path) = path {
                let here = format!("{at}.get.{key}");
                path_fits(path, &here, sink);
                filled(path, fields, &BTreeSet::new(), &here, sink);
                question_fits(request, fields, &here, sink);
            }
        }
    }
    // What the function fills in is its own, but a secret is no more welcome in these paths than in the others.
    for (key, path) in ask
        .get("then")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(k, v)| Some((k, v.as_str()?)))
    {
        let here = format!("{at}.then.{key}");
        path_fits(path, &here, sink);
        for name in braces(path) {
            if fields.as_ref().and_then(|f| f.get(name)) == Some(&"secret") {
                secret_in_path(name, &here, sink);
            }
        }
    }
    if let Some(before) = ask.get("after").and_then(Value::as_str) {
        match asks.and_then(|a| a.get(before)) {
            None => sink.error(
                Rule::Names,
                &join(&at, "after"),
                format!("\"{before}\" is not one of the asks"),
                ask_fix(before, asks),
            ),
            Some(_) if circle(name, asks) => sink.error(
                Rule::Meaning,
                &join(&at, "after"),
                format!("\"{name}\" comes after itself, through the asks it comes after"),
                "an ask can only come after one that does not wait for it",
            ),
            Some(_) => {}
        }
    }
}

/// What is sent with a question: only with POST, which is how plugin.json says that it changes nothing.
fn question_fits(request: &Value, fields: &Fields<'_>, at: &str, sink: &mut Sink) {
    sent_fits(request, at, sink);
    if request.get("body").is_some() && request.get("method").is_none() {
        sink.error(
            Rule::Meaning,
            at,
            "a question with a \"body\" is sent with POST",
            "say \"method\": \"POST\", when it changes nothing on the server",
        );
    }
    for (here, text) in texts_of(request, at) {
        filled(text, fields, &BTreeSet::new(), &here, sink);
    }
}

/// The names an ask watches are of values the plugin brings.
fn watches_fit(ask: &Value, values: Option<&Map<String, Value>>, at: &str, sink: &mut Sink) {
    let all = ask.get("watches").and_then(Value::as_array);
    for (i, name) in all.into_iter().flatten().enumerate() {
        let Some(name) = name.as_str() else { continue };
        if values.is_some_and(|values| values.contains_key(name)) {
            continue;
        }
        let names = values.into_iter().flatten().map(|(name, _)| name.as_str());
        let fix = match nearest(name, names.filter(|name| name.contains('*'))) {
            Some(near) => format!("did you mean \"{near}\"?"),
            None => "name one with a * in it, as it stands under \"values\"".into(),
        };
        sink.error(
            Rule::Names,
            &format!("{at}.watches[{i}]"),
            format!("\"{name}\" is not one of the values"),
            fix,
        );
    }
}

/// Whether following `after` from an ask leads back to it.
fn circle(start: &str, asks: Option<&Map<String, Value>>) -> bool {
    let mut at = start;
    for _ in 0..=asks.map_or(0, Map::len) {
        let Some(next) = asks
            .and_then(|a| a.get(at))
            .and_then(|a| a.get("after"))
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
    if let Some(again) = command.get("refresh").and_then(Value::as_str)
        && !asks.is_some_and(|a| a.contains_key(again))
    {
        sink.error(
            Rule::Names,
            &join(&at, "refresh"),
            format!("\"{again}\" is not one of the asks"),
            ask_fix(again, asks),
        );
    }
    let (Some(connection), Some(send)) = (connection, command.get("send")) else {
        return;
    };
    let fields = kinds.fields_of(connection);
    let with = command.get("with").and_then(Value::as_object);
    let given: BTreeSet<&str> = with
        .into_iter()
        .flat_map(|w| w.keys().map(String::as_str))
        .collect();
    let mut texts = Vec::new();
    sent_fits(send, &join(&at, "send"), sink);
    if let Some(path) = send.get("path").and_then(Value::as_str) {
        path_fits(path, &join(&at, "send.path"), sink);
        texts.push((join(&at, "send.path"), path));
    }
    texts.extend(texts_of(send, &join(&at, "send")));
    // A name the command is given that is also a field would let a widget pick what the user filled in.
    for name in given.iter().filter(|g| fields.contains_key(*g)) {
        sink.error(
            Rule::Names,
            &join(&join(&at, "with"), name),
            format!("\"{name}\" is also a field of the connection"),
            "give it another name",
        );
    }
    // A field of a body or a form that has nothing to say is left out, and in a longer text nothing is written there. Whether the server
    // still does what was meant only its author knows, so they say it.
    let unsaid: BTreeSet<&str> = with
        .into_iter()
        .flatten()
        .filter(|(_, parameter)| parameter.get("required").is_none())
        .map(|(name, _)| name.as_str())
        .collect();
    // Nothing in an address can be left out, also after its ?: without it the command isn't sent, whatever the parameter says.
    let path = send.get("path").and_then(Value::as_str).unwrap_or_default();
    let needed: BTreeSet<&str> = braces(path).into_iter().collect();
    for (name, parameter) in with.into_iter().flatten() {
        if needed.contains(name.as_str()) && parameter.get("required") != Some(&Value::Bool(true)) {
            sink.warning(
                Rule::Meaning,
                &join(&at, "send.path"),
                format!("the address needs \"{name}\", so the command isn't sent without it"),
                format!("give \"{name}\" \"required\": true, so that a widget without it is told"),
            );
        }
    }
    for (here, text) in texts {
        filled(text, &fields, &given, &here, sink);
        let is_unsaid = |name: &&str| unsaid.contains(name) && !needed.contains(name);
        for name in braces(text).into_iter().filter(is_unsaid) {
            sink.warning(
                Rule::Meaning,
                &here,
                format!("\"{name}\" doesn't say whether the command can do without it, so it is also sent with nothing there"),
                format!("give \"{name}\" \"required\": true, or false when the server does the right thing without it"),
            );
        }
    }
}
