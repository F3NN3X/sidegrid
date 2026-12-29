//! What connections.json says that the schema cannot: that a connection belongs to something there is, and that nothing secret
//! is written in the file.
use super::secret::{Sign, sign};
use super::{address, items, text, unique};
use crate::explain::{join, suggest};
use crate::finding::{Level, Rule, Sink};
use crate::package::{embedded_sources, exact_file, read_json};
use crate::plugin::snmp;
use serde_json::{Value, json};
use std::path::Path;

pub(super) fn check(doc: &Value, root: &Path, sink: &mut Sink) {
    let mut ids = Vec::new();
    for (i, connection) in items(doc.get("connections")).iter().enumerate() {
        let at = format!("connections[{i}]");
        ids.push((join(&at, "id"), text(connection, "id").to_string()));
        one(connection, &at, root, sink);
    }
    unique("connection", &ids, sink);
    for (name, value) in doc
        .get("values")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        if let Some(levels) = value.get("levels") {
            crate::levels::check(levels, &join(&join("values", name), "levels"), sink);
        }
    }
}

/// What a found place has besides what is typed: where it is.
const PLACE: [&str; 3] = ["latitude", "longitude", "timezone"];

/// The virtual decks of a connection that has them, and those that were forgotten.
const DECKS: [&str; 2] = ["decks", "gone"];

/// What a connection belongs to declares: its fields, and which of them are secrets.
#[derive(Default)]
struct Declared {
    fields: Vec<String>,
    secrets: Vec<String>,
    /// Its address is a private link, so nothing but its host may be written in the file.
    link: bool,
    /// It is a plugin's: a secret it doesn't declare is a mistake.
    plugin: bool,
}

impl Declared {
    fn of(fields: &[Value]) -> Self {
        let id = |f: &Value| text(f, "id").to_string();
        let secrets = fields.iter().filter(|f| text(f, "type") == "secret");
        Self {
            fields: fields.iter().map(id).collect(),
            secrets: secrets.map(id).collect(),
            ..Self::default()
        }
    }

    /// Of a source of Sidegrid's own. One that has no connections declares nothing.
    fn by(source: &Value) -> Option<Self> {
        if let Some(connection) = source.get("connection") {
            let mut own = Self::of(items(connection.get("fields")));
            if connection.get("decks") == Some(&Value::Bool(true)) {
                own.fields.extend(DECKS.map(str::to_string));
            }
            own.link = text(connection, "address") == "link";
            return Some(own);
        }
        let mut place = Self::of(items(source.get("places")?.get("fields")));
        place.fields.extend(PLACE.map(str::to_string));
        Some(place)
    }
}

/// What the connection belongs to, when that declares fields for it. Says so, as a note, when a plugin is not there to say.
fn declared(belongs: &str, root: &Path, at: &str, sink: &mut Sink) -> Option<Declared> {
    let Some((package, kind)) = belongs.split_once('/') else {
        let all: Vec<&str> = embedded_sources()
            .iter()
            .map(|(id, _)| id.as_str())
            .collect();
        if !all.contains(&belongs) {
            sink.error(
                Rule::Names,
                at,
                format!("Sidegrid has no source called \"{belongs}\""),
                suggest(belongs, &all),
            );
        }
        let mut own = embedded_sources().iter();
        return Declared::by(&own.find(|(id, _)| id == belongs)?.1);
    };
    let relative = format!("packages/{package}/plugin/plugin.json");
    let note = |sink: &mut Sink, problem: String| {
        sink.add(
            Level::Note,
            Rule::Names,
            at,
            problem,
            "install the package to validate this connection",
        );
    };
    if !exact_file(root, &relative) {
        note(
            sink,
            format!("fields not checked. {package} is missing or has no plugin"),
        );
        return None;
    }
    let Some(plugin) = read_json(&root.join(&relative), &mut Sink::new("")) else {
        note(
            sink,
            format!("fields not checked. Cannot read plugin.json for {package}"),
        );
        return None;
    };
    let connections = items(plugin.get("connections"));
    let Some(found) = connections.iter().find(|c| text(c, "id") == kind) else {
        let all: Vec<&str> = connections.iter().map(|c| text(c, "id")).collect();
        sink.error(
            Rule::Names,
            at,
            format!("{package} has no kind of connection called \"{kind}\""),
            suggest(kind, &all),
        );
        return None;
    };
    let mut own = Declared::of(items(found.get("fields")));
    if snmp::speaks(found) {
        // The app asks for these itself.
        own.fields.extend(snmp::FIELDS.map(str::to_string));
        own.secrets.extend(snmp::SECRETS.map(str::to_string));
    }
    own.plugin = true;
    Some(own)
}

fn one(connection: &Value, at: &str, root: &Path, sink: &mut Sink) {
    let address = connection.get("address").and_then(Value::as_str);
    if let Some(found) = address {
        address::check(found, &join(at, "address"), sink);
    }
    if connection.get("certificate").is_some()
        && address.is_some_and(|a| a.to_ascii_lowercase().starts_with("http://"))
    {
        sink.error(
            Rule::Meaning,
            &join(at, "certificate"),
            "certificates require HTTPS. This address uses HTTP",
            "use the https address, or take the certificate out",
        );
    }
    let kept: Vec<&str> = items(connection.get("secrets"))
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let declared = declared(text(connection, "for"), root, &join(at, "for"), sink);
    if declared.as_ref().is_some_and(|d| d.link) && address.is_some_and(|a| !is_host(a)) {
        sink.error(
            Rule::Meaning,
            &join(at, "address"),
            "this file contains a link that grants access",
            "keep only the host here. Re-enter the link in Sidegrid to store it securely",
        );
    }
    if let Some(declared) = declared.as_ref().filter(|d| d.plugin) {
        for (i, name) in kept.iter().enumerate() {
            if !declared.fields.iter().any(|f| f == name) {
                let all: Vec<&str> = declared.fields.iter().map(String::as_str).collect();
                sink.error(
                    Rule::Names,
                    &format!("{}[{i}]", join(at, "secrets")),
                    format!("the plugin has no field called \"{name}\""),
                    suggest(name, &all),
                );
            }
        }
    }
    let Some(fields) = connection.get("fields").and_then(Value::as_object) else {
        return;
    };
    for (name, value) in fields {
        let here = join(&join(at, "fields"), name);
        let empty = value.as_str().is_some_and(str::is_empty) || value.is_null();
        let secret = kept.contains(&name.as_str())
            || declared
                .as_ref()
                .is_some_and(|d| d.secrets.iter().any(|s| s == name));
        if value.as_str().is_some_and(super::address::has_login) {
            sink.error(
                Rule::Meaning,
                &here,
                "username and password are visible before @ in the saved address",
                "remove the credentials. Sidegrid stores them separately",
            );
        }
        if empty {
            continue;
        }
        let guess = sign(name);
        if secret || guess == Sign::Secret {
            sink.error(
                Rule::Meaning,
                &here,
                format!("this file contains the secret value of \"{name}\""),
                "remove the value from the file and re-enter it in Sidegrid for separate storage",
            );
        } else if guess == Sign::Maybe {
            sink.warning(
                Rule::Meaning,
                &here,
                format!("this file may expose a secret in \"{name}\""),
                "if it is, declare it as a secret field, and take the value out of the file",
            );
        }
    }
}

/// Whether an address is only how and to which host, and nothing behind it.
fn is_host(address: &str) -> bool {
    url::Url::parse(address)
        .is_ok_and(|u| u.as_str() == format!("{}/", u.origin().ascii_serialization()))
}

/// What stands in the place of something that is kept and not shown.
fn is_kept(value: &Value) -> bool {
    value.get("kept") == Some(&Value::Bool(true))
}

/// Puts `{ "kept": true }` in the place of everything in a connections.json that is not known to be harmless, and says where. A
/// file changed by hand can hold a password anywhere. A field is shown when what it belongs to says that it is no secret, or when it
/// is a number or on or off and doesn't look like one.
pub fn hide_secrets(doc: &mut Value, root: &Path) -> Vec<String> {
    let mut hidden = Vec::new();
    let all = doc.get_mut("connections").and_then(Value::as_array_mut);
    for (i, connection) in all.into_iter().flatten().enumerate() {
        let at = format!("connections[{i}]");
        let listed: Vec<String> = items(connection.get("secrets"))
            .iter()
            .filter_map(|s| s.as_str().map(str::to_string))
            .collect();
        let declared = declared(text(connection, "for"), root, "", &mut Sink::new(""));
        let link = declared.as_ref().is_some_and(|d| d.link);
        let fields = connection.get_mut("fields").and_then(Value::as_object_mut);
        for (name, value) in fields.into_iter().flatten() {
            let shown = match &declared {
                _ if listed.contains(name) => false,
                Some(d) if d.fields.contains(name) => {
                    !d.secrets.contains(name) && sign(name) != Sign::Secret
                }
                _ => (value.is_number() || value.is_boolean()) && sign(name) == Sign::No,
            };
            let empty = value.as_str() == Some("") || value.is_null();
            if !shown && !empty {
                *value = json!({ "kept": true });
                hidden.push(join(&join(&at, "fields"), name));
            }
        }
        if let Some(address) = connection.get_mut("address") {
            let plain = address
                .as_str()
                .and_then(|a| url::Url::parse(a).ok())
                .is_some_and(|u| {
                    let login = !u.username().is_empty() || u.password().is_some();
                    // A key is often written behind the address.
                    !login && u.query().is_none() && u.fragment().is_none()
                })
                && (!link || address.as_str().is_some_and(is_host));
            if !plain {
                *address = json!({ "kept": true });
                hidden.push(join(&at, "address"));
            }
        }
    }
    hidden
}

/// Where a connection leads: how, to which host and which port.
fn leads_to(connection: &Value) -> Option<(String, String, Option<u16>)> {
    let url = url::Url::parse(text(connection, "address")).ok()?;
    let host = url.host_str().unwrap_or_default().to_string();
    Some((url.scheme().to_string(), host, url.port_or_known_default()))
}

/// Whether what is kept for the one may go where the other leads.
fn is_same_place(one: &Value, other: &Value) -> bool {
    let has_address = |c: &Value| c.get("address").is_some();
    text(one, "for") == text(other, "for")
        && match (leads_to(one), leads_to(other)) {
            (Some(one), Some(other)) => one == other,
            (None, None) => !has_address(one) && !has_address(other),
            _ => false,
        }
}

/// Puts back what [`hide_secrets`] took out, from the file as it is now, and says where. An error is a place that says something
/// is kept when nothing is, or when it was kept for somewhere else: a secret never goes to another place than it was entered for.
pub fn keep_secrets(doc: &mut Value, now: &Value) -> Result<Vec<String>, String> {
    let mut kept = Vec::new();
    let all = doc.get_mut("connections").and_then(Value::as_array_mut);
    for (i, connection) in all.into_iter().flatten().enumerate() {
        let id = text(connection, "id").to_string();
        let old = items(now.get("connections"))
            .iter()
            .find(|c| text(c, "id") == id);
        let mut put = |value: &mut Value, old: Option<&Value>, same: bool, at: String| {
            if is_kept(value) {
                if !same {
                    return Err(format!(
                        "{at} was saved for a different address. Enter it again for this address"
                    ));
                }
                *value = old.cloned().ok_or_else(|| {
                    format!("{at} is marked as saved but no stored value was found")
                })?;
                kept.push(at);
            }
            Ok::<(), String>(())
        };
        let at = format!("connections[{i}]");
        let same_kind = old.is_none_or(|o| text(o, "for") == text(connection, "for"));
        if let Some(address) = connection.get_mut("address") {
            let old = old.and_then(|o| o.get("address"));
            put(address, old, same_kind, join(&at, "address"))?;
        }
        let same = old.is_none_or(|old| is_same_place(connection, old));
        let fields = connection.get_mut("fields").and_then(Value::as_object_mut);
        for (name, value) in fields.into_iter().flatten() {
            let old = old.and_then(|o| o.get("fields")?.get(name));
            put(value, old, same, join(&join(&at, "fields"), name))?;
        }
    }
    Ok(kept)
}
