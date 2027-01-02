//! Asks that bring older readings, once for each connection (`earlier`).
use crate::explain::join;
use crate::finding::{Rule, Sink};
use crate::names::{fits, row_of, safe};
use serde_json::Value;

fn is_earlier(ask: &Value) -> bool {
    ask.get("earlier").is_some()
}

pub fn is_used(doc: &Value) -> bool {
    let asks = doc.get("asks").and_then(Value::as_object);
    asks.is_some_and(|asks| asks.values().any(is_earlier))
}

fn has_history(def: &Value) -> bool {
    let kind = def.get("type").and_then(Value::as_str);
    def.get("history") == Some(&Value::Bool(true)) && matches!(kind, None | Some("number" | "bool"))
}

/// What is declared of a name that has a history: a value, or a field of one row of a list, as `disks.sda.used`.
pub fn kept<'a>(values: &'a Value, name: &str) -> Option<&'a Value> {
    let values = values.as_object()?;
    let find = |name: &str| {
        let mut all = values.iter();
        let mut like = || all.find(|(pattern, _)| fits(pattern, name));
        values.get(name).or_else(|| like().map(|(_, def)| def))
    };
    if let Some(own) = find(name) {
        return Some(own).filter(|def| has_history(def));
    }
    let (list, key, field) = row_of(name)?;
    let def = find(list)?.get("fields")?.get(field)?;
    (has_history(def) && safe(key) == key).then_some(def)
}

/// One that is done once can't be what something else waits for or has done again, and it has to have something to bring.
pub(super) fn check(doc: &Value, sink: &mut Sink) {
    if !is_used(doc) {
        return;
    }
    let asks = &doc["asks"];
    for part in ["asks", "live", "commands"] {
        let all = doc.get(part).and_then(Value::as_object);
        for (name, one) in all.into_iter().flatten() {
            let at = join(part, name);
            for key in ["after", "refresh"] {
                let named = one.get(key).and_then(Value::as_str);
                if named.is_some_and(|named| is_earlier(&asks[named])) {
                    sink.error(
                        Rule::Meaning,
                        &join(&at, key),
                        "that ask brings older readings, and is done only once",
                        "name one without \"earlier\"",
                    );
                }
            }
            for key in ["watches", "whenDown"] {
                if part == "asks" && is_earlier(one) && one.get(key).is_some() {
                    sink.error(
                        Rule::Meaning,
                        &join(&at, key),
                        format!(
                            "an ask with \"earlier\" is done only once, so it can't have \"{key}\""
                        ),
                        "take one of them away",
                    );
                }
            }
        }
    }
    let values = doc.get("values").and_then(Value::as_object);
    let has = |def: &Value| {
        let fields = def.get("fields").and_then(Value::as_object);
        has_history(def) || fields.is_some_and(|fields| fields.values().any(has_history))
    };
    if !values.is_some_and(|all| all.values().any(has)) {
        sink.error(
            Rule::Meaning,
            "values",
            "an ask brings older readings, and no value keeps any",
            "add \"history\": true to the numbers that graphs show",
        );
    }
}
