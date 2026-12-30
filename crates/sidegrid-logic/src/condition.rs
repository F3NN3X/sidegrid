//! Whether a condition holds, and which names it reads. Held to the same cases as `web/engine/logic/condition.ts`.
use crate::values::{Values, known};
use serde_json::Value;
use sidegrid_formats::types::{
    Bound, ComparisonHas, Condition, ConditionOneOrMore, ConditionScalar,
};

fn truthy(value: Option<&Value>) -> bool {
    match known(value) {
        None | Some(Value::Bool(false)) => false,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(list)) => !list.is_empty(),
        Some(_) => true,
    }
}

/// The same value: numbers as numbers, so 1 and 1.0 are one.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| same(a, b)))
        }
        _ => a == b,
    }
}

/// A number written as JavaScript writes it: 1 for 1.0, 1e+21 and 1e-7 for the very large and the very small.
pub fn js_number(n: f64) -> String {
    if n == 0.0 || !n.is_finite() {
        return if n.is_nan() {
            "NaN".into()
        } else if n.is_infinite() {
            if n < 0.0 {
                "-Infinity".into()
            } else {
                "Infinity".into()
            }
        } else {
            "0".into()
        };
    }
    let sign = if n < 0.0 { "-" } else { "" };
    // The shortest digits that read back as the same number, and where the point stands.
    let shortest = format!("{:e}", n.abs());
    let (mantissa, exponent) = shortest.split_once('e').unwrap_or((&shortest, "0"));
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let k = digits.len() as i32;
    let n = exponent.parse::<i32>().unwrap_or(0) + 1;
    let body = if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        format!("{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat((-n) as usize))
    } else {
        let e = n - 1;
        let exp = format!("e{}{}", if e < 0 { "-" } else { "+" }, e.abs());
        if k == 1 {
            format!("{digits}{exp}")
        } else {
            format!("{}.{}{exp}", &digits[..1], &digits[1..])
        }
    };
    format!("{sign}{body}")
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(n) => n.as_f64().map(js_number),
        _ => None,
    }
}

/// The text or the list contains the needle, upper and lower case alike. A list is looked at by its rows' texts.
fn contains(value: &Value, needle: &str) -> bool {
    let needle = needle.to_lowercase();
    let in_text =
        |value: &Value| text(value).is_some_and(|text| text.to_lowercase().contains(&needle));
    match value {
        Value::String(_) => in_text(value),
        Value::Array(rows) => rows.iter().any(|row| match row {
            Value::Object(fields) => fields.values().any(in_text),
            row => in_text(row),
        }),
        _ => false,
    }
}

fn scalars(items: &ConditionOneOrMore) -> &[ConditionScalar] {
    match items {
        ConditionOneOrMore::ConditionScalar(one) => std::slice::from_ref(one),
        ConditionOneOrMore::Array(list) => list,
    }
}

/// The value that what is compared with stands for: "{media.album}" is the album. None: it is itself.
fn name_in(what: &str) -> Option<&str> {
    let name = what.strip_prefix('{')?.strip_suffix('}')?;
    (!name.is_empty() && !name.contains(['{', '}'])).then_some(name)
}

/// A value as JavaScript writes it as a text. One that isn't known is an empty one.
fn as_text(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::Bool(so)) => so.to_string(),
        Some(Value::Number(n)) => n.as_f64().map(js_number).unwrap_or_default(),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(all)) => {
            let all: Vec<_> = all.iter().map(|one| as_text(Some(one))).collect();
            all.join(",")
        }
        Some(Value::Object(_)) => "[object Object]".into(),
    }
}

/// Whether it is this one, or the value this one names: any of them when that is a list.
fn is_one(value: &Value, one: &ConditionScalar, now: &dyn Values) -> bool {
    if let ConditionScalar::String(what) = one
        && let Some(name) = name_in(what)
    {
        return match now.get(name) {
            Some(Value::Array(all)) => {
                let is_plain = !matches!(value, Value::Array(_) | Value::Object(_));
                is_plain && all.iter().any(|one| same(value, one))
            }
            other => value.as_str() == Some(as_text(other).as_str()),
        };
    }
    match (value, one) {
        (Value::Number(n), ConditionScalar::Number(x)) => n.as_f64() == Some(*x),
        (Value::String(a), ConditionScalar::String(b)) => a == b,
        (Value::Bool(a), ConditionScalar::Boolean(b)) => a == b,
        _ => false,
    }
}

/// A bound as a number: itself, or the number another value has. `auto` isn't an end.
fn number(bound: &Bound, now: &dyn Values) -> Option<f64> {
    match bound {
        Bound::Number(n) => Some(*n),
        Bound::String(_) => None,
        Bound::ValueName(name) => known(now.get(name.as_str()))?.as_f64(),
    }
}

/// Whether the condition holds. `before` is what the values were at the last look: without it nothing has changed.
pub fn holds(condition: &Condition, now: &dyn Values, before: Option<&dyn Values>) -> bool {
    match condition {
        Condition::ValueName(name) => {
            let (negated, name) = match name.as_str().strip_prefix('!') {
                Some(name) => (true, name),
                None => (false, name.as_str()),
            };
            truthy(now.get(name)) != negated
        }
        Condition::AllOf { all } => all.iter().all(|part| holds(part, now, before)),
        Condition::AnyOf { any } => any.iter().any(|part| holds(part, now, before)),
        Condition::Comparison {
            above,
            below,
            changes,
            has,
            is,
            missing,
            not,
            value,
        } => {
            let tests = above.is_some()
                || below.is_some()
                || has.is_some()
                || is.is_some()
                || not.is_some()
                || *changes == Some(true);
            let missing = *missing == Some(true);
            let Some(current) = known(now.get(value.as_str())) else {
                // What nobody knows sets nothing off: only "missing" is true then, and only when nothing else is asked.
                return missing && !tests;
            };
            if missing {
                return false;
            }
            if is
                .as_ref()
                .is_some_and(|is| !scalars(is).iter().any(|one| is_one(current, one, now)))
            {
                return false;
            }
            if not
                .as_ref()
                .is_some_and(|not| scalars(not).iter().any(|one| is_one(current, one, now)))
            {
                return false;
            }
            for (bound, more) in [(above, true), (below, false)] {
                let Some(bound) = bound else { continue };
                let (Some(value), Some(bound)) = (current.as_f64(), number(bound, now)) else {
                    return false;
                };
                if !(if more { value > bound } else { value < bound }) {
                    return false;
                }
            }
            if let Some(needle) = has {
                let needle = match needle {
                    ComparisonHas::Number(n) => js_number(*n),
                    ComparisonHas::String(text) => match name_in(text) {
                        Some(name) => as_text(now.get(name)),
                        None => text.clone(),
                    },
                };
                if !contains(current, &needle) {
                    return false;
                }
            }
            if *changes == Some(true) {
                let last = before.and_then(|before| known(before.get(value.as_str())));
                if last.is_none_or(|last| same(current, last)) {
                    return false;
                }
            }
            tests || truthy(Some(current))
        }
    }
}

/// The names a condition reads, once each, in the order they are met.
pub fn names_in(condition: &Condition) -> Vec<String> {
    fn walk(condition: &Condition, names: &mut Vec<String>) {
        let mut add = |name: &str| {
            if !names.iter().any(|known| known == name) {
                names.push(name.to_string());
            }
        };
        match condition {
            Condition::ValueName(name) => {
                add(name.as_str().strip_prefix('!').unwrap_or(name.as_str()))
            }
            Condition::Comparison {
                value,
                above,
                below,
                is,
                not,
                has,
                ..
            } => {
                add(value.as_str());
                for bound in [above, below].into_iter().flatten() {
                    if let Bound::ValueName(name) = bound {
                        add(name.as_str());
                    }
                }
                for one in [is, not].into_iter().flatten().flat_map(scalars) {
                    if let ConditionScalar::String(what) = one
                        && let Some(name) = name_in(what)
                    {
                        add(name);
                    }
                }
                if let Some(ComparisonHas::String(what)) = has
                    && let Some(name) = name_in(what)
                {
                    add(name);
                }
            }
            Condition::AllOf { all: parts } | Condition::AnyOf { any: parts } => {
                for part in parts {
                    walk(part, names);
                }
            }
        }
    }
    let mut names = Vec::new();
    walk(condition, &mut names);
    names
}

/// Whether the condition asks for `changes` anywhere: an alert like that is a one-off.
pub fn reads_changes(condition: &Condition) -> bool {
    match condition {
        Condition::ValueName(_) => false,
        Condition::Comparison { changes, .. } => *changes == Some(true),
        Condition::AllOf { all: parts } | Condition::AnyOf { any: parts } => {
            parts.iter().any(reads_changes)
        }
    }
}
