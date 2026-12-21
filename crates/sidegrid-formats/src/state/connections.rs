//! What connections.json says that the schema cannot: that a connection belongs to something there is, and that nothing secret
//! is written in the file.
use super::secret::{Sign, sign};
use super::{address, items, text, unique};
use crate::explain::{join, suggest};
use crate::finding::{Level, Rule, Sink};
use crate::package::{embedded_sources, exact_file, read_json};
use serde_json::Value;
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

/// What the plugin that a connection belongs to declares: its fields, and which of them are secrets.
struct Declared {
    fields: Vec<String>,
    secrets: Vec<String>,
}

/// What the connection belongs to, when something declares fields for it. A source of Sidegrid's own declares none, and what is
/// secret is what the connection's own list says. Says so, as a note, when a plugin is not there to say.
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
        return None;
    };
    let relative = format!("packages/{package}/plugin/plugin.json");
    let note = |sink: &mut Sink, problem: String| {
        sink.add(
            Level::Note,
            Rule::Names,
            at,
            problem,
            "install the package, to have its connection checked against it",
        );
    };
    if !exact_file(root, &relative) {
        note(
            sink,
            format!("{package} is not here, or has no plugin: its fields are not checked"),
        );
        return None;
    }
    let Some(plugin) = read_json(&root.join(&relative), &mut Sink::new("")) else {
        note(
            sink,
            format!("the plugin.json of {package} cannot be read: its fields are not checked"),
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
    let fields = items(found.get("fields"));
    Some(Declared {
        fields: fields.iter().map(|f| text(f, "id").to_string()).collect(),
        secrets: fields
            .iter()
            .filter(|f| text(f, "type") == "secret")
            .map(|f| text(f, "id").to_string())
            .collect(),
    })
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
            "a certificate is for an address that starts with https, and this one starts with http",
            "use the https address, or take the certificate out",
        );
    }
    let kept: Vec<&str> = items(connection.get("secrets"))
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let declared = declared(text(connection, "for"), root, &join(at, "for"), sink);
    if let Some(declared) = &declared {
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
                "this has a name and password in front of an @, and they are written in this file",
                "take them out: secrets are kept sealed, somewhere else",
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
                format!("\"{name}\" is a secret, and its value is written in this file"),
                "take it out of the file and enter it again: secrets are kept sealed, somewhere else",
            );
        } else if guess == Sign::Maybe {
            sink.warning(
                Rule::Meaning,
                &here,
                format!("\"{name}\" may be a secret, and its value is written in this file"),
                "if it is, declare it as a secret field, and take the value out of the file",
            );
        }
    }
}
