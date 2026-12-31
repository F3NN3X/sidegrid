//! Goes through a document along the schema of its format, so a rule is only asked where that has an element, an action or a preset, and
//! no name is taken for one because it looks like it. What the schema says nothing of, as a name of the user's, is left as it is.
use crate::store::tree::Node;
use serde_json::Value;
use sidegrid_formats::bundle;

/// What the rule is asked by at everything that holds a widget with what was chosen for it, whatever the schema calls it.
pub const PLACED: &str = "a widget with its settings";

/// Asks `rule` at each thing the schema has a name for, before what is in it is looked at. Whether any said yes.
pub fn walk(node: &mut Node, format: &str, rule: &mut dyn FnMut(&str, &mut Node) -> bool) -> bool {
    bundle::definition(format).is_some_and(|schema| along(node, schema, rule))
}

fn along(
    node: &mut Node,
    schema: &'static Value,
    rule: &mut dyn FnMut(&str, &mut Node) -> bool,
) -> bool {
    let schema = named(schema);
    let title = schema["title"].as_str();
    let mut is_old = title.is_some_and(|title| rule(title, node));
    if is_placed(schema) {
        is_old |= rule(PLACED, node);
    }
    // Two can begin with the same word. An old one can lack a word it has to have now, so then the first that begins like it is it.
    let mut meant: Vec<_> = ways(schema).filter(|way| fits(node, way)).collect();
    meant.sort_by_key(|way| !is_whole(node, way));
    if let Some(one) = meant.first() {
        is_old |= along(node, one, rule);
    }
    match node {
        Node::Fields(fields) => {
            for (name, value) in fields {
                let own = schema["properties"].get(name.as_str());
                let any = schema.get("additionalProperties");
                if let Some(schema) = own.or(any).filter(|schema| schema.is_object()) {
                    is_old |= along(value, schema, rule);
                }
            }
        }
        Node::List(items) => {
            if let Some(schema) = schema.get("items") {
                for item in items {
                    is_old |= along(item, schema, rule);
                }
            }
        }
        Node::Plain(_) => {}
    }
    is_old
}

fn is_placed(schema: &Value) -> bool {
    let has = |name: &str| schema["properties"].get(name).is_some();
    has("widget") && has("settings")
}

/// Whether it has every word this one has to have.
fn is_whole(node: &Node, way: &'static Value) -> bool {
    let words = named(way)["required"].as_array();
    let mut words = words.into_iter().flatten().filter_map(Value::as_str);
    words.all(|word| node.get(word).is_some())
}

/// What is behind a reference.
fn named(schema: &'static Value) -> &'static Value {
    let to = schema.get("$ref").and_then(Value::as_str);
    let to = to.and_then(|to| bundle::at(to.trim_start_matches('#')));
    to.unwrap_or(schema)
}

fn ways(schema: &'static Value) -> impl Iterator<Item = &'static Value> {
    let ways = ["oneOf", "anyOf"].map(|word| schema.get(word).and_then(Value::as_array));
    ways.into_iter().flatten().flatten()
}

/// Whether this is the one of several things that is meant: by its first word, as the element of a widget says it, or by its type. An
/// action with a name from before fits none of the actions there are, so between a list and an action only their kind counts.
fn fits(node: &Node, way: &'static Value) -> bool {
    let way = named(way);
    if ways(way).next().is_some() {
        return matches!(node, Node::Fields(_));
    }
    match node {
        Node::List(_) => way["type"] == "array",
        Node::Plain(_) => false,
        Node::Fields(_) => {
            let word = way["required"].get(0).and_then(Value::as_str);
            let is_there = |word: &str| match (node.get(word), way["properties"][word].get("const"))
            {
                (Some(Node::Plain(plain)), Some(only)) => {
                    serde_json::from_str::<Value>(plain).is_ok_and(|plain| plain == *only)
                }
                (found, only) => found.is_some() && only.is_none(),
            };
            way["type"] == "object" && word.is_none_or(is_there)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Kind;
    use serde_json::json;
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::Path;

    /// A document for every way to a widget with settings: what has to be there on the way to it, and the widget with an old action in a setting.
    fn documents(
        schema: &'static Value,
        known: &mut BTreeMap<usize, Vec<Value>>,
        found: &mut BTreeSet<usize>,
    ) -> Vec<Value> {
        let schema = named(schema);
        let own = std::ptr::from_ref(schema) as usize;
        if let Some(known) = known.get(&own) {
            return known.clone();
        }
        // One that is in itself is looked at once.
        known.insert(own, Vec::new());
        let words = schema["required"].as_array().into_iter().flatten();
        let words = words.filter_map(Value::as_str).map(|word| {
            let only = schema["properties"][word].get("const");
            (word, only.cloned().unwrap_or(json!("x")))
        });
        let least: Value = words.collect();
        let mut all = Vec::new();
        if is_placed(schema) {
            found.insert(own);
            let mut placed = least.clone();
            placed["widget"] = json!("sidegrid/buttons");
            placed["settings"] = json!({ "buttons": [{ "do": { "do": "screen.dim" } }] });
            all.push(placed);
        }
        for way in ways(schema) {
            all.extend(documents(way, known, found));
        }
        for (name, schema) in schema["properties"].as_object().into_iter().flatten() {
            for inner in documents(schema, known, found) {
                let mut outer = least.clone();
                outer[name] = inner;
                all.push(outer);
            }
        }
        if let Some(any) = schema.get("additionalProperties").filter(|s| s.is_object()) {
            let inner = documents(any, known, found).into_iter();
            all.extend(inner.map(|inner| json!({ "x": inner })));
        }
        if let Some(items) = schema.get("items") {
            let inner = documents(items, known, found).into_iter();
            all.extend(inner.map(|inner| json!([inner])));
        }
        known.insert(own, all.clone());
        all
    }

    fn placed(value: &'static Value, all: &mut BTreeSet<usize>) {
        if is_placed(value) {
            all.insert(std::ptr::from_ref(value) as usize);
        }
        match value {
            Value::Object(fields) => fields.values().for_each(|value| placed(value, all)),
            Value::Array(items) => items.iter().for_each(|value| placed(value, all)),
            _ => {}
        }
    }

    /// Found in the schema, so a new place for a widget is looked at here without anybody thinking of it.
    #[test]
    fn what_is_chosen_for_a_widget_is_renamed_wherever_the_schema_lets_one_be() {
        let schema = bundle::definition("Screen").expect("the format of a screen");
        let mut found = BTreeSet::new();
        let documents = documents(schema, &mut BTreeMap::new(), &mut found);
        let mut all = BTreeSet::new();
        placed(bundle::bundle(), &mut all);
        assert!(!all.is_empty());
        assert_eq!(found, all, "one is in a document that isn't a screen");
        for document in documents {
            let old = document.to_string();
            let new = super::super::renamed(Path::new(""), Kind::Screens, old.as_bytes());
            let new = new.unwrap_or_else(|| panic!("left old: {old}"));
            let mut new: Value = serde_json::from_slice(&new).expect("JSON");
            new.as_object_mut().and_then(|new| new.remove("savedBy"));
            let now = old.replace("screen.dim", "screen.brightness");
            assert_eq!(new.to_string(), now);
        }
    }
}
