//! What a package may do, worked out from what the checker resolved in its files. Nothing is declared, so nothing can be hidden or
//! forgotten, and an id carries what it means: when what a thing does changes, its id changes, and it is asked about again.
use crate::foreign::{is_for_audience, may_send};
use crate::plugin::snmp;
use crate::used::{PAGES, Typed, Used};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use url::Url;

/// One thing a package may do. The id is the same every time the same thing is found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Access {
    pub id: String,
    /// A short name for it.
    pub title: String,
    /// What it means, as a sentence.
    pub detail: String,
}

/// The entries of `now` whose id is new: what the user has to be asked about again after an update.
pub fn asks_again(before: &[Access], now: &[Access]) -> Vec<Access> {
    let known: BTreeSet<&str> = before.iter().map(|a| a.id.as_str()).collect();
    now.iter()
        .filter(|a| !known.contains(a.id.as_str()))
        .cloned()
        .collect()
}

/// Letters that change when what they stand for changes. 128 bits of SHA-256: fewer, and somebody can look for two meanings that share
/// them, so that an update does something else without being asked about.
fn short_hash(what: &Value) -> String {
    Sha256::digest(what.to_string().as_bytes())
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl Access {
    fn kind(&self) -> &str {
        self.id.split(':').next().unwrap_or_default()
    }

    /// What comes first when the user is asked: code, then what is signed in to, what is done, what is private, and the rest.
    pub fn rank(&self) -> usize {
        match self.kind() {
            "code" | "script" => 0,
            "signin" | "server" | "live" => 1,
            "command" | "use" | "post" => 2,
            "private" | "watch" => 3,
            "typed" if self.id.starts_with("typed:value:") => 3,
            _ => 4,
        }
    }

    /// What a person reads: what it is, and what is said small under that. A command goes by its title.
    pub fn told(&self) -> (&str, Option<&str>) {
        match self.kind() {
            "command" => (&self.title, Some(&self.detail)),
            _ => (&self.detail, None),
        }
    }
}

/// The list for a package: its id, its manifest, its plugin file when it has one, what its widgets were found to reach, and whether
/// a widget or a theme brings a script.
pub(crate) fn list(
    package: &str,
    manifest: &Value,
    plugin: Option<&Value>,
    used: &Used,
    scripts: bool,
) -> Vec<Access> {
    let mut found: BTreeMap<String, Access> = BTreeMap::new();
    let mut add = |id: String, title: &str, detail: String| {
        found.entry(id.clone()).or_insert(Access {
            id,
            title: title.to_string(),
            detail,
        });
    };
    for id in manifest
        .pointer("/needs/packages")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(id, _)| id)
    {
        add(
            format!("package:{id}"),
            id,
            format!("Uses the package {id}."),
        );
    }
    if let Some(plugin) = plugin {
        of_plugin(plugin, &mut add);
    }
    if scripts {
        add(
            "script".into(),
            "Its own script",
            "Draws with its own script, shut in.".into(),
        );
    }
    // What it can't do, it isn't said to do.
    let lent = |command: &String| used.lent.contains(command) && !is_for_audience(command);
    let does = |command: &String| may_send(package, command) || lent(command);
    for (command, (source, title)) in used.commands.iter().filter(|(own, _)| does(own)) {
        add(
            format!("use:{command}"),
            title,
            format!("Can do this with {source}: {title}."),
        );
    }
    for (value, label) in &used.private {
        add(
            format!("private:{value}"),
            label,
            format!("Can show: {label}."),
        );
    }
    // Its own screens it brings itself, and those of Sidegrid show nothing the user didn't have.
    let others = used.screens.iter().filter(|name| {
        let from = name.split_once('/').map(|(from, _)| from);
        from.is_some_and(|from| from != package && from != "sidegrid")
    });
    for name in others {
        add(
            format!("screen:{name}"),
            name,
            format!("Can open the screen {name}."),
        );
    }
    for (id, (title, detail)) in &used.webs {
        add(id.clone(), title, detail.clone());
    }
    // Each setting by itself: what the user typed in it was for what it was then.
    for (what, setting) in &used.typed {
        let (kind, title, detail) = of_typed(*what);
        add(format!("typed:{kind}:{setting}"), title, detail.into());
    }
    found.into_values().collect()
}

/// How a setting is said that whatever is typed in is read from: the word in its id, a short name and a sentence.
fn of_typed(what: Typed) -> (&'static str, &'static str, &'static str) {
    match what {
        Typed::Value => (
            "value",
            "Any value",
            "Can show any value that is typed in its settings.",
        ),
        Typed::Picture => (
            "picture",
            "Any picture",
            "Can show any picture that is typed in its settings.",
        ),
        Typed::Screen => (
            "screen",
            "Any screen",
            "Can open any screen that is typed in its settings.",
        ),
        Typed::Page => ("page", "Web pages you choose", PAGES),
        Typed::Address => (
            "address",
            "Text in a web address",
            "Puts what is typed in its settings in a web address.",
        ),
    }
}

fn of_plugin(plugin: &Value, add: &mut impl FnMut(String, &str, String)) {
    add(
        "code".into(),
        "Its own code",
        "Runs isolated code with access only to the resources listed here.".into(),
    );
    let connections: Vec<&Value> = plugin
        .get("connections")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .collect();
    let pictures = plugin
        .get("pictures")
        .and_then(Value::as_array)
        .is_some_and(|p| !p.is_empty());
    for connection in plugin
        .get("connections")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let id = connection
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let title = connection
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or(id);
        let auth = connection.get("auth");
        // What the user fills in is part of what a connection can do with it: a secret that becomes text, and is then put in a
        // path, would show in logs. So each field's id and type is in the hash.
        let fields = fields_of(connection);
        match connection.get("address").and_then(Value::as_str) {
            // The app asks for what signs in, so nothing of that is in the file.
            Some("yours") if snmp::speaks(connection) => {
                let hash = short_hash(&json!([id, title, "snmp", fields]));
                add(
                    format!("server:{id}#{hash}"),
                    title,
                    format!(
                        "Connects to the {title} you add, and signs in with what you give it. It asks over SNMP and can only read there."
                    ),
                );
            }
            Some("yours") => {
                let hash = short_hash(&json!([id, title, auth, fields]));
                let signs = if auth.is_some() {
                    format!(", and signs in {}with what you give it", by_session(auth))
                } else {
                    String::new()
                };
                add(
                    format!("server:{id}#{hash}"),
                    title,
                    format!("Connects to the {title} you add{signs}."),
                );
            }
            Some(address) => {
                let host = host_of(address);
                // The connection's id is in it: with two connections to swap, a saved key would go to the other host.
                let hash = short_hash(&json!([id, address, auth, fields]));
                if auth.is_some() {
                    add(
                        format!("signin:{id}@{host}#{hash}"),
                        &host,
                        format!(
                            "Connects to {host} and signs in there {}with what you give it.",
                            by_session(auth)
                        ),
                    );
                } else {
                    add(
                        format!("host:{id}@{host}#{hash}"),
                        &host,
                        format!("Connects to {host}."),
                    );
                }
                if pictures {
                    add(
                        format!("pictures:{host}"),
                        &host,
                        format!("Shows pictures from {host}."),
                    );
                }
            }
            None => {}
        }
    }
    for address in plugin
        .get("hosts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        let host = host_of(address);
        add(
            format!("host:{host}"),
            &host,
            format!("Connects to {host}."),
        );
    }
    for (name, command) in plugin
        .get("commands")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let title = command.get("title").and_then(Value::as_str).unwrap_or(name);
        let send = command.get("send").cloned().unwrap_or(Value::Null);
        let connection = to_which(command, &connections);
        let mut means = json!([
            connection.map(|c| (c.get("id"), c.get("address"))),
            send.get("method"),
            send.get("path"),
            send.get("body"),
            command.get("with"),
            command.get("confirm"),
            title,
        ]);
        // Only when there is one: the ids of the others stay what they were.
        if let (Some(form), Some(means)) = (send.get("form"), means.as_array_mut()) {
            means.push(form.clone());
        }
        let hash = short_hash(&means);
        let method = send
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let path = send.get("path").and_then(Value::as_str).unwrap_or_default();
        add(
            format!("command:{name}#{hash}"),
            title,
            format!("Sends {method} {path}{}.", with_data(&send)),
        );
    }
    let whose = |c: &Value| c.get("title").and_then(Value::as_str).map(str::to_string);
    let all = plugin.get("pictures").and_then(Value::as_array);
    let all = all.into_iter().flatten().filter_map(Value::as_str);
    // One without a star is one picture. With one it is any that the plugin names.
    for path in all.filter(|p| p.split(['?', '#']).next().is_some_and(|p| p.contains('*'))) {
        let to: Vec<_> = connections
            .iter()
            .map(|c| (c.get("id"), c.get("address")))
            .collect();
        let hash = short_hash(&json!([to, path]));
        let titles: Vec<_> = connections.iter().filter_map(|c| whose(c)).collect();
        add(
            format!("pattern:{path}#{hash}"),
            "Pictures it chooses",
            format!(
                "Can load any picture at {path} from {}. The package chooses the part marked *.",
                titles.join(" or ")
            ),
        );
    }
    let live = plugin.get("live").and_then(Value::as_object);
    for (name, live) in live.into_iter().flatten() {
        let connection = to_which(live, &connections);
        // The names of the fields are in it, and never what somebody filled in.
        let hash = short_hash(&json!([
            connection.map(|c| (c.get("id"), c.get("address"))),
            live.get("kind"),
            live.get("path"),
            live.get("signIn"),
            live.get("start"),
        ]));
        let to = connection.and_then(whose).unwrap_or_default();
        let send = live.pointer("/signIn/send").into_iter();
        let start = live.get("start").and_then(Value::as_array);
        // Word for word: what is sent can also be an order, and it is given again each time.
        let sent: Vec<_> = send.chain(start.into_iter().flatten()).map(shown).collect();
        let does = match sent.is_empty() {
            true => ".".into(),
            false => format!(" and sends it this each time it opens: {}", sent.join(" ")),
        };
        add(
            format!("live:{name}#{hash}"),
            "An open connection",
            format!("Keeps a connection open to {to}{does}"),
        );
    }
    // A question that is sent looks to the server like a command, so it is told like one.
    let asks = plugin.get("asks").and_then(Value::as_object);
    let mut watched = BTreeSet::new();
    for (name, ask) in asks.into_iter().flatten().chain(live.into_iter().flatten()) {
        if let Some(watches) = ask.get("watches") {
            let to = to_which(ask, &connections);
            let hash = short_hash(&json!([
                to.map(|c| (c.get("id"), c.get("address"))),
                watches
            ]));
            let names = watches.as_array().into_iter().flatten();
            let names: Vec<_> = names.filter_map(Value::as_str).collect();
            // An ask that stands in for a connection is told the same, and that is said once.
            let is_live = live.is_some_and(|live| live.contains_key(name));
            if watched.insert(hash.clone()) || !is_live {
                add(
                    format!("watch:{name}#{hash}"),
                    "Page contents",
                    format!(
                        "Is told which of its own values your pages show now: {}.",
                        names.join(", ")
                    ),
                );
            }
        }
        let gets = ask.get("get").and_then(Value::as_object);
        for (key, request) in gets.into_iter().flatten() {
            let Some((what, words)) = snmp::reads(&format!("{name}.{key}"), request) else {
                continue;
            };
            let connection = to_which(ask, &connections);
            let hash = short_hash(&json!([
                connection.map(|c| c.get("id")),
                snmp::means(request)
            ]));
            let from = connection.and_then(whose).unwrap_or_default();
            add(
                format!("snmp:{what}#{hash}"),
                "What it reads",
                format!("Reads from the {from}: {words}."),
            );
        }
        let sent = gets.into_iter().flatten();
        for (key, request) in sent.filter(|(_, r)| r.get("method").is_some()) {
            let path = request.get("path").and_then(Value::as_str);
            let path = path.unwrap_or_default();
            let hash = short_hash(&json!([
                to_which(ask, &connections).map(|c| (c.get("id"), c.get("address"))),
                request.get("method"),
                path,
                request.get("body"),
                request.get("form"),
            ]));
            add(
                format!("post:{name}.{key}#{hash}"),
                "A question that is sent",
                format!(
                    "Sends POST requests to {path}{}. The publisher says this won't change server data.",
                    with_data(request)
                ),
            );
        }
    }
}

/// What is sent, as it is, with the names of fields in braces. What nobody can see is written as a code.
fn shown(message: &Value) -> String {
    let text = message.to_string();
    let one = |c: char| match sidegrid_scripts::clean(c.encode_utf8(&mut [0; 4])).is_empty() {
        true => format!("\\u{:04x}", u32::from(c)),
        false => c.to_string(),
    };
    text.chars().map(one).collect()
}

/// A session is given for a request that is sent, so it is said where that goes.
fn by_session(auth: Option<&Value>) -> String {
    let path = auth.and_then(|auth| auth.pointer("/session/path"));
    let path = path.and_then(Value::as_str);
    path.map(|path| format!("by POST {path} "))
        .unwrap_or_default()
}

fn with_data(send: &Value) -> &'static str {
    match send.get("body").or_else(|| send.get("form")) {
        Some(_) => " with data",
        None => "",
    }
}

/// The connection that a command or an ask is for: the one it names, or the only one there is.
fn to_which<'a>(what: &Value, connections: &[&'a Value]) -> Option<&'a Value> {
    let id = |c: &'a Value| c.get("id").and_then(Value::as_str);
    match (what.get("connection").and_then(Value::as_str), connections) {
        (Some(named), all) => all.iter().copied().find(|c| id(c) == Some(named)),
        (None, [only]) => Some(only),
        _ => None,
    }
}

/// Each field's id and type, as the user is asked for them.
fn fields_of(connection: &Value) -> Vec<(Option<&str>, Option<&str>)> {
    connection
        .get("fields")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|f| {
            (
                f.get("id").and_then(Value::as_str),
                f.get("type").and_then(Value::as_str),
            )
        })
        .collect()
}

fn host_of(address: &str) -> String {
    Url::parse(address)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_else(|| address.trim_start_matches("https://").to_string())
}

/// Themely asks a person by what is said here, and holds what one version of the checker said against what another one says.
#[test]
fn other_rules_have_another_number() {
    let plugin = json!({
        "connections": [
            { "id": "own", "title": "My NAS", "address": "yours", "fields": [{ "id": "key", "type": "secret" }],
              "auth": { "session": { "path": "api/login" } } },
            { "id": "open", "title": "A server", "address": "yours" },
            { "id": "in", "title": "A service", "address": "https://in.example", "auth": { "header": "x" } },
            { "id": "out", "title": "Another", "address": "https://out.example" },
        ],
        "hosts": ["https://host.example/a"],
        "pictures": ["art/*.png", "art/one.png"],
        "commands": {
            "restart": { "title": "Restart", "connection": "own", "send": { "method": "POST", "path": "a", "body": {} } },
            "stop": { "title": "Stop", "connection": "own", "confirm": "Sure?", "send": { "method": "PUT", "path": "b", "form": {} } },
        },
        "live": {
            "events": { "kind": "websocket", "connection": "own", "path": "api/ws", "signIn": { "send": { "key": "{key}" } },
                "start": [{ "subscribe": "all" }], "watches": ["load"] },
            "quiet": { "kind": "events", "connection": "open", "path": "api/events" },
        },
        "asks": {
            "status": { "connection": "own", "get": { "load": { "method": "POST", "path": "q", "body": {} } }, "watches": ["load"] },
        },
    });
    let manifest = json!({ "needs": { "packages": { "acme.other": "1.0.0" } } });
    let both = |a: &str, b: &str| (a.to_string(), b.to_string());
    let used = Used {
        private: [both("calendar.next", "Next appointment")].into(),
        commands: [
            "obs.stream",
            "programs.start",
            "games.start",
            "pkg.acme.other.go",
        ]
        .map(|own| (own.to_string(), both("A source", "Does something")))
        .into(),
        lent: ["programs.start".to_string()].into(),
        webs: [(
            "web:page.example".to_string(),
            both("page.example", "Shows page.example."),
        )]
        .into(),
        screens: ["acme.other/desk", "acme.box/desk", "sidegrid/desk"]
            .map(str::to_string)
            .into(),
        typed: [
            Typed::Value,
            Typed::Picture,
            Typed::Screen,
            Typed::Page,
            Typed::Address,
        ]
        .map(|what| (what, "box/what".to_string()))
        .into(),
        ..Used::default()
    };
    let all = list("acme.box", &manifest, Some(&plugin), &used, true);
    let kinds: BTreeSet<&str> = all.iter().map(Access::kind).collect();
    let every = "code command host live package pattern pictures post private screen script server signin typed use watch web";
    assert_eq!(kinds, every.split(' ').collect(), "one of each is in it");
    let said = short_hash(&json!(all));
    // By the number of the checks. When this fails, raise CHECKS and add a line. A line that is there never changes.
    let known = [(5, "8d869a4776f790273824379f7b45f47a")];
    assert_eq!(
        known.last(),
        Some(&(crate::CHECKS, said.as_str())),
        "the rules or the words of access.rs changed: raise CHECKS in reading.rs"
    );
}
