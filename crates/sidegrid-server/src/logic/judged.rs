//! The rules of a screen as its file has them, each with whether it is true now. Also of a screen that no display shows.
use super::files::is_undecided;
use super::look::View;
use crate::values::Values;
use crate::values::known::Known;
use serde_json::{Value, json};
use sidegrid_formats::types::Rule;
use sidegrid_logic::{holds, names_in};
use std::collections::{BTreeMap, BTreeSet};

/// `never`: `page`, it asks for what only a page knows, or `unread`, it is of another version. Such a rule shows
/// nothing. `lacks`: the values that nobody knows now.
pub fn judged(rules: &[Value], values: &Values) -> Vec<Value> {
    let read = |rule: &Value| serde_json::from_value::<Rule>(rule.clone()).ok();
    let read: Vec<_> = rules.iter().map(read).collect();
    let names = read.iter().flatten().flat_map(|rule| names_in(&rule.when));
    let names: BTreeSet<String> = names.collect();
    let known = Known::once(names.into_iter().collect(), values);
    let own = BTreeMap::new();
    let view = View { known: &known, own };
    let one = |(rule, read): (&Value, &Option<Rule>)| match read {
        None => json!({ "rule": rule, "holds": false, "never": "unread" }),
        Some(read) if is_undecided(&read.when) => {
            json!({ "rule": rule, "holds": false, "never": "page" })
        }
        Some(read) => {
            let isnt = |name: &String| known.get(name).is_none_or(Value::is_null);
            let lacks: Vec<String> = names_in(&read.when).into_iter().filter(isnt).collect();
            json!({ "rule": rule, "holds": holds(&read.when, &view, None), "lacks": lacks })
        }
    };
    rules.iter().zip(&read).map(one).collect()
}
