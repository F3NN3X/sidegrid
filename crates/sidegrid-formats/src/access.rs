//! What a package may do, worked out from what the checker resolved in its files. Nothing is declared, so nothing can be hidden or
//! forgotten, and an id carries what it means: when what a thing does changes, its id changes, and it is asked about again.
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

/// Twelve letters that change when what they stand for changes. SHA-256, so nobody can make two meanings share them.
fn short_hash(what: &Value) -> String {
    Sha256::digest(what.to_string().as_bytes())
        .iter()
        .take(6)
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
            "signin" | "server" => 1,
            "command" | "use" => 2,
            "private" => 3,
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
    for (command, (source, title)) in &used.commands {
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
        "Runs its own code, shut in. It reaches nothing but what is listed here.".into(),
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
            Some("yours") => {
                let hash = short_hash(&json!([id, title, auth, fields]));
                let signs = if auth.is_some() {
                    ", and signs in with what you give it"
                } else {
                    ""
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
                        format!("Connects to {host} and signs in there with what you give it."),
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
        let connection = command
            .get("connection")
            .and_then(Value::as_str)
            .or_else(|| match connections.as_slice() {
                [only] => only.get("id").and_then(Value::as_str),
                _ => None,
            })
            .and_then(|id| {
                connections
                    .iter()
                    .find(|c| c.get("id").and_then(Value::as_str) == Some(id))
            });
        let hash = short_hash(&json!([
            connection.map(|c| (c.get("id"), c.get("address"))),
            send.get("method"),
            send.get("path"),
            send.get("body"),
            command.get("with"),
            command.get("confirm"),
            title,
        ]));
        let body = if send.get("body").is_some() {
            " with data"
        } else {
            ""
        };
        let method = send
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let path = send.get("path").and_then(Value::as_str).unwrap_or_default();
        add(
            format!("command:{name}#{hash}"),
            title,
            format!("Sends {method} {path}{body}."),
        );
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
