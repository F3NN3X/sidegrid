//! What is sent along with a request, filled in from what plugin.json says of it, and how a field of an answer is held against it. The
//! script has no part in either.
use serde_json::{Map, Value};
use sidegrid_sources::asking::Sent;

/// No `Debug`: for a sign-in there is a password in it.
pub struct Sends {
    method: String,
    body: Option<Value>,
    form: Option<Vec<(String, String)>>,
}

impl Sends {
    /// `what` has a `body`, a `form` or neither.
    pub fn new(method: &str, what: &Value, from: &Map<String, Value>) -> Self {
        let form = what["form"].as_object().map(|form| {
            let one = |(name, text): (&String, &Value)| match body(text, from) {
                Value::Null => None,
                Value::String(text) => Some((name.clone(), text)),
                other => Some((name.clone(), other.to_string())),
            };
            form.iter().filter_map(one).collect()
        });
        Self {
            method: method.to_string(),
            body: what.get("body").map(|part| body(part, from)),
            form,
        }
    }

    pub fn pairs(&self) -> Vec<(&str, &str)> {
        let all = self.form.iter().flatten();
        all.map(|(name, text)| (name.as_str(), text.as_str()))
            .collect()
    }

    /// `pairs`: its own.
    pub fn sent<'a>(&'a self, pairs: &'a [(&'a str, &'a str)]) -> Sent<'a> {
        match self.form {
            Some(_) => Sent::Form(pairs),
            None => Sent::Json(&self.method, self.body.as_ref()),
        }
    }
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

/// Every text in what is sent.
pub fn texts(part: &Value) -> Vec<&str> {
    match part {
        Value::String(text) => vec![text],
        Value::Array(all) => all.iter().flat_map(texts).collect(),
        Value::Object(all) => all.values().flat_map(texts).collect(),
        _ => Vec::new(),
    }
}

/// What stands at a place such as `error.code` in an answer.
pub fn at<'a>(answer: &'a Value, place: &str) -> Option<&'a Value> {
    place
        .split('.')
        .try_fold(answer, |value, part| match value {
            Value::Array(all) => all.get(part.parse::<usize>().ok()?),
            value => value.get(part),
        })
}

/// Whether the field that `test` names in its `value` is what its `is` says, or one of those.
pub fn holds(test: &Value, answer: &Value) -> bool {
    let place = test["value"].as_str().unwrap_or_default();
    let Some(found) = at(answer, place) else {
        return false;
    };
    let is = |wanted: &Value| match (wanted.as_f64(), found.as_f64()) {
        (Some(wanted), Some(found)) => wanted == found,
        _ => wanted == found,
    };
    match &test["is"] {
        Value::Array(all) => all.iter().any(is),
        one => is(one),
    }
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
