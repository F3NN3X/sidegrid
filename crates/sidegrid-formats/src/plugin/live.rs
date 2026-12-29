//! What a connection that stays open says that the schema cannot: that its asks are there and for the same server, and that a secret is
//! only in what signs in.
use super::{Fields, Kinds, ask_fix, braces, filled, near_field, no_secret, path_fits, strings};
use crate::explain::join;
use crate::finding::{Rule, Sink};
use crate::names::nearest;
use serde_json::{Map, Value};
use std::collections::BTreeSet;

/// All that is sent has to be read by whoever installs it, so it is no longer than this together.
const LONGEST_SENT: usize = 2000;

type Named<'a> = Option<&'a Map<String, Value>>;

/// Whether this plugin.json has something that came with connections that stay open.
pub fn is_used(doc: &Value) -> bool {
    let asks = doc.get("asks").and_then(Value::as_object);
    let mut asks = asks.into_iter().flatten();
    doc.get("live").is_some() || asks.any(|(_, ask)| ask.get("whenDown").is_some())
}

fn text<'a>(of: &'a Value, key: &str) -> Option<&'a str> {
    of.get(key).and_then(Value::as_str)
}

/// Whether two of them are for the same connection. One that names none is for the only one there is.
fn same(one: &Value, other: &Value) -> bool {
    match (text(one, "connection"), text(other, "connection")) {
        (Some(one), Some(other)) => one == other,
        _ => true,
    }
}

const OTHER: &str = "is for another kind of connection";
const OTHER_FIX: &str = "name one of the same kind";

pub(super) fn check(name: &str, live: &Value, asks: Named<'_>, kinds: &Kinds<'_>, sink: &mut Sink) {
    let at = join("live", name);
    if asks.is_some_and(|asks| asks.contains_key(name)) {
        sink.error(
            Rule::Names,
            &at,
            format!("\"{name}\" is also the name of an ask"),
            "give one of them another name: each has its own function",
        );
    }
    for key in ["after", "refresh"] {
        let Some(to) = text(live, key) else { continue };
        let here = join(&at, key);
        match asks.and_then(|asks| asks.get(to)) {
            None => sink.error(
                Rule::Names,
                &here,
                format!("\"{to}\" is not one of the asks"),
                ask_fix(to, asks),
            ),
            Some(ask) if !same(ask, live) => {
                sink.error(Rule::Meaning, &here, format!("\"{to}\" {OTHER}"), OTHER_FIX);
            }
            Some(_) => {}
        }
    }
    let is_events = text(live, "kind") == Some("events");
    for key in ["signIn", "start"] {
        if is_events && live.get(key).is_some() {
            sink.error(
                Rule::Meaning,
                &join(&at, key),
                "nothing can be sent over server-sent events",
                "take it away, or use a \"websocket\"",
            );
        }
    }
    let sent = [live.pointer("/signIn/send"), live.get("start")];
    let sent: usize = sent
        .into_iter()
        .flatten()
        .map(|sent| sent.to_string().len())
        .sum();
    if sent > LONGEST_SENT {
        sink.error(
            Rule::Meaning,
            &at,
            format!("what it sends is {sent} characters long, and whoever installs the plugin reads all of it"),
            format!("send at most {LONGEST_SENT} characters in \"signIn\" and \"start\" together"),
        );
    }
    if live
        .get("signIn")
        .is_some_and(|own| own.get("refused").is_none())
    {
        sink.warning(
            Rule::Complete,
            &join(&at, "signIn"),
            "it doesn't say how the server refuses a key, so a wrong one is tried again sooner",
            "add \"refused\": the message that says no",
        );
    }
    if !is_events && text(live, "as") == Some("text") && live.get("only").is_some() {
        sink.error(
            Rule::Meaning,
            &join(&at, "only"),
            "a message that is given as text has no fields to choose it by",
            "leave \"as\" out, or choose in the function",
        );
    }
    let Some(connection) = kinds.pick(text(live, "connection"), &at, sink) else {
        return;
    };
    let fields = kinds.fields_of(connection);
    let none = BTreeSet::new();
    if let Some(path) = text(live, "path") {
        let here = join(&at, "path");
        path_fits(path, &here, sink);
        filled(path, &fields, &none, &here, sink);
    }
    let mut texts = Vec::new();
    if let Some(start) = live.get("start") {
        strings(start, &mut texts, &join(&at, "start"));
    }
    for (here, text) in texts {
        filled(text, &fields, &none, &here, sink);
    }
    if let Some(send) = live.pointer("/signIn/send") {
        sign_in(send, &fields, &join(&at, "signIn"), sink);
    }
}

fn sign_in(send: &Value, fields: &Fields<'_>, at: &str, sink: &mut Sink) {
    let mut texts = Vec::new();
    strings(send, &mut texts, &join(at, "send"));
    let mut is_secret = false;
    for (here, text) in texts {
        for name in braces(text) {
            is_secret |= fields.get(name) == Some(&"secret");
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
    if !is_secret {
        no_secret(
            at,
            "put a field of type \"secret\" in braces in \"send\", or send it with \"start\"",
            sink,
        );
    }
}

/// The connection an ask stands in for is there, for the same server, and doesn't need the ask itself before it opens.
pub(super) fn stands_in(name: &str, ask: &Value, live: Named<'_>, sink: &mut Sink) {
    let Some(to) = text(ask, "whenDown") else {
        return;
    };
    let here = join(&join("asks", name), "whenDown");
    match live.and_then(|live| live.get(to)) {
        None => {
            let names = live.into_iter().flatten().map(|(name, _)| name.as_str());
            let fix = match nearest(to, names) {
                Some(near) => format!("did you mean \"{near}\"?"),
                None => "name one of those under \"live\"".into(),
            };
            let problem = format!("\"{to}\" is not one of the connections under \"live\"");
            sink.error(Rule::Names, &here, problem, fix);
        }
        Some(one) if !same(one, ask) => {
            sink.error(Rule::Meaning, &here, format!("\"{to}\" {OTHER}"), OTHER_FIX);
        }
        Some(one) if text(one, "after") == Some(name) => sink.error(
            Rule::Meaning,
            &here,
            format!("\"{to}\" is opened after this ask, so the ask can't rest while it works"),
            "take one of the two away",
        ),
        Some(_) => {}
    }
}
