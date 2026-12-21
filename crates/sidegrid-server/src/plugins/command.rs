//! What a plugin can be asked to do: only what its plugin.json lists, with what that says it takes. The app sends it, and never the
//! script.
use super::door::{No, whole as plain};
use super::one::One;
use crate::values::about::fits;
use crate::values::commands::{NotDone, check_with};
use serde_json::{Map, Value};
use sidegrid_sources::asking::Sent;

/// The command a plugin lists under this name, for this kind of connection.
fn listed<'a>(one: &'a One, name: &str) -> Option<&'a Value> {
    let all = one.brought.plugin["commands"].as_object()?;
    let own = all.get(name);
    let own = own.or_else(|| {
        let mut all = all.iter();
        all.find(|(pattern, _)| fits(pattern, name))
            .map(|(_, def)| def)
    })?;
    let kind = own["connection"].as_str();
    kind.is_none_or(|kind| one.kind["id"] == kind)
        .then_some(own)
}

/// Text with the names in braces filled in, in one pass. One that is a whole name becomes that value, with its type.
fn fill(text: &str, from: &Map<String, Value>) -> Value {
    let whole = text.strip_prefix('{').and_then(|t| t.strip_suffix('}'));
    if let Some(name) = whole.filter(|name| !name.contains(['{', '}'])) {
        return from.get(name).cloned().unwrap_or_default();
    }
    let (mut done, mut rest) = (String::new(), text);
    while let Some((before, after)) = rest.split_once('{') {
        done.push_str(before);
        let Some((name, after)) = after.split_once('}') else {
            break;
        };
        match from.get(name) {
            Some(Value::String(text)) => done.push_str(text),
            Some(Value::Null) | None => {}
            Some(other) => done.push_str(&other.to_string()),
        }
        rest = after;
    }
    done.push_str(rest);
    done.into()
}

/// The body to send. A part whose name wasn't given is left out.
fn body(part: &Value, from: &Map<String, Value>) -> Value {
    match part {
        Value::String(text) if text.contains('{') => fill(text, from),
        Value::Array(all) => all.iter().map(|part| body(part, from)).collect(),
        Value::Object(all) => {
            let all = all
                .iter()
                .map(|(key, part)| (key.clone(), part, body(part, from)));
            let all = all.filter(|(_, part, filled)| part.is_null() || !filled.is_null());
            Value::Object(all.map(|(key, _, filled)| (key, filled)).collect())
        }
        other => other.clone(),
    }
}

/// Sends a command, and waits for what the server says to it. `whole` is its name as a page has it.
pub async fn send(
    one: &One,
    (name, whole): (&str, &str),
    with: Map<String, Value>,
    confirmed: bool,
) -> Result<(), NotDone> {
    let def = listed(one, name).ok_or(NotDone::Unknown)?;
    check_with(def, whole, &with, confirmed)?;
    let mut from = one.door.fields.clone();
    from.extend(with.into_iter().map(|(key, value)| (key, plain(value))));
    let what = &def["send"];
    let failed = |no: No| NotDone::Failed(no.plain());
    let path = what["path"].as_str().unwrap_or_default();
    let url = one.door.url(path, &from).map_err(failed)?;
    let body = what.get("body").map(|part| body(part, &from));
    let method = what["method"].as_str().unwrap_or_default();
    let sent = Sent::Json(method, body.as_ref());
    tokio::select! {
        () = one.ends() => return Err(NotDone::Stopped),
        done = one.door.send(url, Some(sent)) => done.map_err(failed)?,
    };
    if let Some(ask) = def["then"].as_str() {
        one.do_again(ask);
    }
    Ok(())
}

#[test]
fn a_body_is_filled_in_once_and_keeps_its_types() {
    use serde_json::json;
    let given = json!({ "level": 5, "name": "a{level}", "on": true });
    let given = given.as_object().expect("an object");
    let sent = json!({ "a": "{level}", "b": "to {level}: {name}", "c": ["{on}"], "d": "{gone}", "e": null, "f": 1 });
    assert_eq!(
        body(&sent, given),
        json!({ "a": 5, "b": "to 5: a{level}", "c": [true], "e": null, "f": 1 })
    );
}
