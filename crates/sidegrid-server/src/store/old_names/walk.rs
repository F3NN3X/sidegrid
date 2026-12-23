//! Goes through a document along the schema of its format, so a rule is only asked where that has an element, an action or a preset, and
//! no name is taken for one because it looks like it. What the schema says nothing of, as a name of the user's, is left as it is.
use crate::store::tree::Node;
use serde_json::Value;
use sidegrid_formats::bundle;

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
    if let Some(one) = ways(schema).find(|way| fits(node, way)) {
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
