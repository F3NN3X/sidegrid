//! What a connection to a device that speaks SNMP says that the schema cannot: that it asks for nothing of the web and the others for nothing
//! of a device, and that nothing it reads is the device's own list of users. And what the user reads of it before a package is installed.
use super::Kinds;
use crate::explain::join;
use crate::finding::{Rule, Sink};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

/// What the app asks the user itself for such a connection, by the ids of its fields.
pub const FIELDS: [&str; 7] = [
    "version",
    "user",
    "sign",
    "password",
    "seal",
    "seal-password",
    "community",
];
/// Those of them that are secrets.
pub const SECRETS: [&str; 3] = ["password", "seal-password", "community"];
/// The users, the words and what each may do on the device.
const OWN_USERS: &str = "1.3.6.1.6.3.";
/// Seconds between two questions, at least. Devices with little room for it get slow otherwise.
const SELDOM: f64 = 5.0;

pub fn speaks(connection: &Value) -> bool {
    connection.get("speaks").and_then(Value::as_str) == Some("snmp")
}

fn all<'a>(of: &'a Value, key: &str) -> impl Iterator<Item = (&'a String, &'a Value)> {
    of.get(key).and_then(Value::as_object).into_iter().flatten()
}

fn is_of_device(request: &Value) -> bool {
    request.get("oids").is_some() || request.get("table").is_some()
}

/// Whether this plugin.json has something that came with devices.
pub fn is_used(doc: &Value) -> bool {
    let connections = doc.get("connections").and_then(Value::as_array);
    let asks_one = |(_, ask): (&String, &Value)| all(ask, "get").any(|(_, r)| is_of_device(r));
    connections.into_iter().flatten().any(speaks) || all(doc, "asks").any(asks_one)
}

/// The OID of a value, however it is written.
fn oid_of(value: &Value) -> Option<&str> {
    value.as_str().or_else(|| value.get("oid")?.as_str())
}

pub(super) fn connection(own: &Value, at: &str, sink: &mut Sink) {
    if !speaks(own) {
        return;
    }
    let mut no = |key: &str, why: &str, fix: &str| {
        if own.get(key).is_some() {
            sink.error(Rule::Meaning, &join(at, key), why, fix);
        }
    };
    no(
        "auth",
        "the app signs in to a device itself: it asks the user for the version, the user and the passwords",
        "leave \"auth\" out",
    );
    no(
        "rate",
        "the app asks a device one thing after the other, so there is nothing to hold back",
        "leave \"rate\" out, and say with \"every\" how often",
    );
    if own.get("address").and_then(Value::as_str) != Some("yours") {
        sink.error(
            Rule::Meaning,
            &join(at, "address"),
            "a device is on the user's own network",
            "write \"address\": \"yours\"",
        );
    }
    let fields = own.get("fields").and_then(Value::as_array);
    for (i, field) in fields.into_iter().flatten().enumerate() {
        let here = format!("{at}.fields[{i}]");
        let id = field.get("id").and_then(Value::as_str).unwrap_or_default();
        if FIELDS.contains(&id) {
            sink.error(
                Rule::Names,
                &join(&here, "id"),
                format!("the app has a field called \"{id}\" itself, for signing in to the device"),
                "leave it out, or give it another id when it is something else",
            );
        } else if field.get("type").and_then(Value::as_str) == Some("secret") {
            sink.error(
                Rule::Meaning,
                &join(&here, "type"),
                "nothing could use this secret: the app asks for the passwords of a device itself",
                "leave it out",
            );
        }
    }
}

/// Whether the ask is for a device. It is held to that then, and an ask of the web to its own.
pub(super) fn ask(own: &Value, connection: &Value, at: &str, sink: &mut Sink) {
    let is_device = speaks(connection);
    for (key, request) in all(own, "get") {
        let here = format!("{at}.get.{key}");
        if is_of_device(request) != is_device {
            let (why, fix) = match is_device {
                true => (
                    "a device that speaks SNMP has no paths",
                    "ask for \"oids\", or for a \"table\" with \"columns\"",
                ),
                false => (
                    "only a device that speaks SNMP has these",
                    "give its connection \"speaks\": \"snmp\", or ask for a path",
                ),
            };
            sink.error(Rule::Meaning, &here, why, fix);
            continue;
        }
        let values = all(request, "oids").map(|(name, value)| (name, oid_of(value)));
        let values = values.map(|(name, oid)| (join(&join(&here, "oids"), name), oid));
        let table = request.get("table").and_then(Value::as_str);
        let table = table.map(|oid| (join(&here, "table"), Some(oid)));
        for (here, oid) in values.chain(table) {
            oid_fits(oid.unwrap_or_default(), &here, sink);
        }
        if let Some(table) = request.get("table").and_then(Value::as_str) {
            let columns = all(request, "columns");
            let hides = |(_, column): &(&String, &Value)| is_much(&under(table, column));
            for (name, _) in columns.filter(hides) {
                sink.error(
                    Rule::Meaning,
                    &join(&join(&here, "columns"), name),
                    "this isn't one column but a whole part of what the device has, so nobody could read what is asked for",
                    "give the entry of one table as \"table\", such as 1.3.6.1.2.1.2.2.1",
                );
            }
        }
        if request.pointer("/columns/index").is_some() {
            sink.error(
                Rule::Names,
                &join(&join(&here, "columns"), "index"),
                "every row has its own \"index\" already",
                "call the column something else",
            );
        }
    }
    if !is_device {
        return;
    }
    if own.get("then").is_some() {
        sink.error(
            Rule::Meaning,
            &join(at, "then"),
            "of a device only what is listed under \"get\" is read",
            "list all of it under \"get\"",
        );
    }
    let every = own.get("every").and_then(Value::as_f64);
    if every.is_some_and(|every| every < SELDOM) {
        sink.error(
            Rule::Meaning,
            &join(at, "every"),
            "a device isn't asked more often than every 5 seconds",
            "write 5 or more",
        );
    }
}

fn oid_fits(oid: &str, at: &str, sink: &mut Sink) {
    if format!("{oid}.").starts_with(OWN_USERS) {
        sink.error(
            Rule::Meaning,
            at,
            "there the device has its users and what each may do, which no plugin reads",
            "ask for something else",
        );
    }
    if oid.split('.').any(|part| part.parse::<u32>().is_err()) {
        sink.error(
            Rule::Meaning,
            at,
            format!("\"{oid}\" has a number that is too large for an OID"),
            "no part is over 4294967295",
        );
    }
}

/// Nothing of the web can be had of a device.
pub(super) fn no_web(doc: &Value, connections: &[Value], kinds: &Kinds<'_>, sink: &mut Sink) {
    for key in ["commands", "live"] {
        for (name, own) in all(doc, key) {
            let named = own.get("connection").and_then(Value::as_str);
            // When it names none that is there, that was said already.
            let to = kinds.pick(named, "", &mut Sink::new(""));
            if to.is_some_and(speaks) {
                sink.error(
                    Rule::Meaning,
                    &join(key, name),
                    "a device that speaks SNMP can only be read, and only when it is asked",
                    "leave it out",
                );
            }
        }
    }
    if doc.get("pictures").is_some() && !connections.is_empty() && connections.iter().all(speaks) {
        sink.error(
            Rule::Meaning,
            "pictures",
            "a device that speaks SNMP has no pictures",
            "leave it out",
        );
    }
}

/// What a program was started with, which is a column of its own.
const COMMANDS: &str = "1.3.6.1.2.1.25.4.2.1.5.";
const NEIGHBOURS: &str = "which devices are on your network";

/// What is said of what begins like this. The longest one counts.
const KNOWN: [(&str, &str); 31] = [
    ("1.3.6.1.2.1.1.", "its name and place"),
    ("1.3.6.1.2.1.2.", "network ports"),
    ("1.3.6.1.2.1.4.", "network addresses"),
    ("1.3.6.1.2.1.3.", NEIGHBOURS),
    ("1.3.6.1.2.1.4.22.", NEIGHBOURS),
    ("1.3.6.1.2.1.4.35.", NEIGHBOURS),
    ("1.3.6.1.2.1.17.", "which devices are at which port"),
    ("1.3.6.1.2.1.25.1.", "its uptime"),
    ("1.3.6.1.2.1.25.2.", "storage and memory"),
    ("1.3.6.1.2.1.25.3.", "its hardware"),
    ("1.3.6.1.2.1.25.4.", "running programs"),
    (
        COMMANDS,
        "the command lines of running programs (can hold passwords)",
    ),
    ("1.3.6.1.2.1.25.5.", "running programs"),
    ("1.3.6.1.2.1.25.6.", "installed programs"),
    ("1.3.6.1.2.1.31.", "network ports"),
    ("1.3.6.1.2.1.33.", "the UPS"),
    ("1.3.6.1.2.1.43.", "the printer"),
    ("1.3.6.1.2.1.47.", "its hardware"),
    ("1.3.6.1.2.1.99.", "sensors"),
    ("1.0.8802.1.1.2.", "which devices are at which port"),
    ("1.3.6.1.4.1.2021.4.", "memory"),
    ("1.3.6.1.4.1.2021.9.", "storage"),
    ("1.3.6.1.4.1.2021.10.", "processor load"),
    ("1.3.6.1.4.1.2021.11.", "processor load"),
    ("1.3.6.1.2.1.25.3.3.", "processor load"),
    ("1.3.6.1.2.1.25.3.8.", "storage and memory"),
    ("1.3.6.1.4.1.2021.13.15.", "drives"),
    ("1.3.6.1.4.1.2021.13.16.", "temperatures and fans"),
    ("1.3.6.1.2.1.10.", "network ports"),
    ("1.3.6.1.2.1.26.", "network ports"),
    ("1.3.6.1.2.1.105.", "power over the network cable"),
];

/// The whole of a column, with a dot behind it.
fn under(table: &str, column: &Value) -> String {
    let column = column.get("column").unwrap_or(column);
    format!("{table}.{column}.")
}

/// Whether there is more than one column in it, as far as anybody here knows.
fn is_much(column: &str) -> bool {
    let known = KNOWN.iter().map(|(front, _)| *front);
    let mut known = known.chain([OWN_USERS]);
    column != COMMANDS && known.any(|front| front.starts_with(column))
}

fn known(oid: &str) -> Option<&'static str> {
    let known = KNOWN.iter().filter(|(front, _)| oid.starts_with(front));
    let known = known.max_by_key(|(front, _)| front.len());
    known.map(|(_, word)| *word)
}

/// What one question reads: the end of its id, and in words. What nobody here knows goes by its number.
pub fn reads(name: &str, request: &Value) -> Option<(String, String)> {
    is_of_device(request).then_some(())?;
    let table = request.get("table").and_then(Value::as_str);
    let values = all(request, "oids").filter_map(|(_, value)| oid_of(value));
    let values = values.map(|oid| known(&format!("{oid}.")).unwrap_or(oid));
    let mut words: BTreeSet<_> = values.collect();
    if let Some(table) = table {
        let columns = all(request, "columns").map(|(_, column)| under(table, column));
        words.extend(columns.map(|column| known(&column).unwrap_or(table)));
    }
    let is_rate = |(_, one): (&String, &Value)| one.get("as").is_some();
    if all(request, "oids")
        .chain(all(request, "columns"))
        .any(is_rate)
    {
        words.insert("its uptime");
    }
    let words: Vec<_> = words.into_iter().collect();
    Some((table.unwrap_or(name).to_string(), words.join(", ")))
}

/// What says that a question reads the same as before.
pub fn means(request: &Value) -> Value {
    let keys = ["oids", "table", "columns"];
    let own = keys
        .iter()
        .filter_map(|key| Some((key.to_string(), request.get(key)?.clone())));
    Value::Object(own.collect::<Map<_, _>>())
}
