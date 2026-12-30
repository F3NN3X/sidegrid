//! What a source.json says about its values that the schema cannot: which words belong to which type.
use crate::explain::join;
use crate::finding::{Rule, Sink};
use crate::levels;
use crate::names::{SCOPES, nearest};
use serde_json::{Map, Value};

pub fn check(doc: &Value, sink: &mut Sink) {
    let Some(values) = doc.get("values").and_then(Value::as_object) else {
        return;
    };
    for (name, def) in values {
        let first = name.split('.').next().unwrap_or_default();
        if SCOPES.contains(&first) {
            sink.error(
                Rule::Names,
                &join("values", name),
                format!("\"{first}\" is reserved for source names. Choose another prefix"),
                "start it with another word",
            );
        }
        value(
            def,
            &join("values", name),
            &Declared {
                values,
                fields: None,
            },
            sink,
        );
    }
}

/// The names a scale may point at: the values of the source and, inside a list, the fields of an item.
struct Declared<'a> {
    values: &'a Map<String, Value>,
    fields: Option<&'a Map<String, Value>>,
}

fn value(def: &Value, at: &str, declared: &Declared<'_>, sink: &mut Sink) {
    let Some(def) = def.as_object() else { return };
    let kind = def.get("type").and_then(Value::as_str).unwrap_or("number");
    let has = |key: &str| def.contains_key(key);
    if let Some(levels) = def.get("levels") {
        levels::check(levels, &join(at, "levels"), sink);
    }
    let misplaced = |sink: &mut Sink, key: &str, only: &str| {
        sink.error(
            Rule::Meaning,
            &join(at, key),
            format!("a value of type {kind} has no \"{key}\""),
            format!("\"{key}\" is only for {only}"),
        );
    };

    if kind == "list" {
        for key in ["fields", "key"] {
            if !has(key) {
                sink.error(
                    Rule::Complete,
                    at,
                    format!("a list needs \"{key}\""),
                    format!("add \"{key}\""),
                );
            }
        }
        let fields = def.get("fields").and_then(Value::as_object);
        if let (Some(fields), Some(key)) = (fields, def.get("key").and_then(Value::as_str))
            && !fields.contains_key(key)
        {
            let names = fields.keys().map(String::as_str);
            let fix = match nearest(key, names.clone()) {
                Some(near) => format!("did you mean \"{near}\"?"),
                None => format!(
                    "use one of its fields: {}",
                    names.collect::<Vec<_>>().join(", ")
                ),
            };
            sink.error(
                Rule::Meaning,
                &join(at, "key"),
                format!("\"{key}\" is not one of the list's fields"),
                fix,
            );
        }
        if let Some(fields) = fields {
            for (name, field) in fields {
                if declared.fields.is_some() && field.get("history") == Some(&Value::Bool(true)) {
                    sink.error(
                        Rule::Meaning,
                        &join(&join(&join(at, "fields"), name), "history"),
                        "nested lists cannot store reading history",
                        "use a separate list or remove \"history\"",
                    );
                }
                value(
                    field,
                    &join(&join(at, "fields"), name),
                    &Declared {
                        values: declared.values,
                        fields: Some(fields),
                    },
                    sink,
                );
            }
        }
    } else {
        for key in ["fields", "key"] {
            if has(key) {
                misplaced(sink, key, "a list");
            }
        }
    }
    if has("history") && !matches!(kind, "number" | "bool") {
        misplaced(sink, "history", "numbers and true-or-false values");
    }
    for key in ["unit", "levels", "min", "max", "step"] {
        let fits = kind == "number" || (kind == "series" && key == "unit");
        if has(key) && !fits {
            misplaced(
                sink,
                key,
                if key == "unit" {
                    "numbers and series"
                } else {
                    "numbers"
                },
            );
        }
    }
    for key in ["states", "map"] {
        if has(key) && !matches!(kind, "word" | "bool") {
            misplaced(sink, key, "words and true-or-false values");
        }
    }
    if declared.fields.is_none() && !has("label") {
        sink.error(
            Rule::Complete,
            at,
            "a value needs a \"label\"",
            "add \"label\": the name people see when they choose a value",
        );
    }
}

/// Where a scale's ends and its step point: at a value of this source, of the list's items, or of another source Sidegrid brings.
pub fn bounds(doc: &Value, known: &dyn Fn(&str) -> bool, sink: &mut Sink) {
    let Some(values) = doc.get("values").and_then(Value::as_object) else {
        return;
    };
    for (name, def) in values {
        reach(def, &join("values", name), values, None, known, sink);
    }
}

fn reach(
    def: &Value,
    at: &str,
    values: &Map<String, Value>,
    fields: Option<&Map<String, Value>>,
    known: &dyn Fn(&str) -> bool,
    sink: &mut Sink,
) {
    for key in ["min", "max", "step"] {
        if let Some(name) = def
            .get(key)
            .and_then(Value::as_str)
            .filter(|n| *n != "auto" || key == "step")
        {
            let found = match (name.strip_prefix("item."), fields) {
                (Some(field), Some(fields)) => fields.contains_key(field),
                _ => {
                    let plain = name.strip_prefix("this.").unwrap_or(name);
                    values.contains_key(plain) || known(plain)
                }
            };
            if !found {
                sink.error(
                    Rule::Names,
                    &join(at, key),
                    format!(
                        "\"{key}\" names \"{name}\", which is not a value of this source or of another built-in one"
                    ),
                    if key == "step" {
                        "name a value declared in a source, or use a number"
                    } else {
                        "name a value declared in a source, or use a number or \"auto\""
                    },
                );
            }
        }
    }
    let inner = def.get("fields").and_then(Value::as_object);
    for (name, field) in inner.into_iter().flatten() {
        reach(
            field,
            &join(&join(at, "fields"), name),
            values,
            inner,
            known,
            sink,
        );
    }
}
