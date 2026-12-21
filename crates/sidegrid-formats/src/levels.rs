//! The numbers a colour starts at have to climb, or fall when low is what's bad.
use crate::finding::{Rule, Sink};
use serde_json::Value;
use std::sync::LazyLock;

/// The levels the whole app shares, by name. The page reads the same file.
static NAMED: LazyLock<Value> = LazyLock::new(|| {
    let text = include_str!("../../../builtin/levels.json");
    serde_json::from_str(text).expect("levels.json is JSON")
});

pub fn check(levels: &Value, at: &str, sink: &mut Sink) {
    let named = levels.as_str().map(|name| &NAMED[name]);
    let Some(levels) = named.unwrap_or(levels).as_object() else {
        return;
    };
    let low = levels.get("low") == Some(&Value::Bool(true));
    let mut before: Option<(&str, f64)> = None;
    for name in ["lit", "warning", "danger"] {
        let Some(number) = levels.get(name).and_then(Value::as_f64) else {
            continue;
        };
        if let Some((earlier, was)) = before {
            let wrong = if low { number > was } else { number < was };
            if wrong {
                let (way, fix) = if low {
                    (
                        "fall",
                        "make each level lower than the one before, or take \"low\" away",
                    )
                } else {
                    (
                        "climb",
                        "make each level higher than the one before, or add \"low\": true",
                    )
                };
                sink.error(
                    Rule::Meaning,
                    at,
                    format!("the levels have to {way}, and \"{name}\" ({number}) comes after \"{earlier}\" ({was})"),
                    fix,
                );
                return;
            }
        }
        before = Some((name, number));
    }
}
