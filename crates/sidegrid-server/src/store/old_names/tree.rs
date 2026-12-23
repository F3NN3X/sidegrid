//! JSON as the renaming changes it: what nobody renames comes out as it was written.
use crate::store::text;
use serde_json::Value;

/// JSON in the order it was written in, with every value that is neither an object nor a list as it was written.
pub enum Node {
    Fields(Vec<(String, Node)>),
    List(Vec<Node>),
    Plain(String),
}

impl Node {
    pub fn field(&mut self, name: &str) -> Option<&mut Self> {
        let Self::Fields(fields) = self else {
            return None;
        };
        let found = fields.iter_mut().find(|(n, _)| n == name);
        found.map(|(_, value)| value)
    }

    pub fn get(&self, name: &str) -> Option<&Self> {
        let Self::Fields(fields) = self else {
            return None;
        };
        fields.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    pub fn has_only(&self, name: &str) -> bool {
        matches!(self, Self::Fields(fields) if fields.len() == 1 && fields[0].0 == name)
    }

    /// The text in a field.
    pub fn text(&self, name: &str) -> Option<String> {
        match self.get(name)? {
            Self::Plain(plain) => serde_json::from_str(plain).ok(),
            _ => None,
        }
    }

    /// What is in a list, or in an object by its names.
    pub fn each(&mut self, name: &str) -> Vec<&mut Self> {
        match self.field(name) {
            Some(Self::List(items)) => items.iter_mut().collect(),
            Some(Self::Fields(fields)) => fields.iter_mut().map(|(_, value)| value).collect(),
            _ => Vec::new(),
        }
    }

    /// Calls a field something else, unless there is one of that name.
    pub fn call(&mut self, from: &str, to: &str) -> bool {
        let is_new = self.field(to).is_some();
        let Self::Fields(fields) = self else {
            return false;
        };
        let old = fields.iter_mut().find(|(n, _)| n == from && !is_new);
        old.is_some_and(|(name, _)| {
            *name = to.to_string();
            true
        })
    }

    /// Takes a field out, and what has nothing in it any more without it.
    pub fn drop(&mut self, path: &[&str]) -> bool {
        let [name, rest @ ..] = path else {
            return false;
        };
        let is_gone = match self.field(name) {
            None => return false,
            Some(_) if rest.is_empty() => true,
            Some(inner) => {
                if !inner.drop(rest) {
                    return false;
                }
                matches!(inner, Self::Fields(fields) if fields.is_empty())
            }
        };
        if let (true, Self::Fields(fields)) = (is_gone, self) {
            fields.retain(|(n, _)| n != name);
        }
        true
    }
}

/// Reads one value from the front. Only for what is known to be JSON.
pub fn read(json: &mut &str) -> Node {
    skip(json, "");
    match json.as_bytes().first() {
        Some(b'{') => {
            *json = &json[1..];
            let mut fields = Vec::new();
            while !ends(json, '}') {
                let name = plain(json);
                skip(json, ":");
                let name = serde_json::from_str(&name).unwrap_or(name);
                fields.push((name, read(json)));
                skip(json, ",");
            }
            Node::Fields(fields)
        }
        Some(b'[') => {
            *json = &json[1..];
            let mut items = Vec::new();
            while !ends(json, ']') {
                items.push(read(json));
                skip(json, ",");
            }
            Node::List(items)
        }
        _ => Node::Plain(plain(json)),
    }
}

/// Goes past the space, and past one of these with the space after it.
fn skip(json: &mut &str, mark: &str) {
    let rest = json.trim_ascii_start();
    let rest = rest.strip_prefix(mark).unwrap_or(rest);
    *json = rest.trim_ascii_start();
}

fn ends(json: &mut &str, mark: char) -> bool {
    skip(json, "");
    let rest = json.strip_prefix(mark);
    let is_over = rest.is_some() || json.is_empty();
    *json = rest.unwrap_or(json);
    is_over
}

/// A text, a number or a word, as it is written.
fn plain(json: &mut &str) -> String {
    let mut is_escaped = false;
    let is_text = json.starts_with('"');
    let end = json.char_indices().skip(1).find(|(_, c)| {
        if !is_text {
            return matches!(c, ',' | ':' | ']' | '}') || c.is_ascii_whitespace();
        }
        let is_end = *c == '"' && !is_escaped;
        is_escaped = *c == '\\' && !is_escaped;
        is_end
    });
    let end = end.map_or(json.len(), |(at, _)| at + usize::from(is_text));
    let (plain, rest) = json.split_at(end);
    *json = rest;
    plain.to_string()
}

pub fn written(node: &Node) -> Vec<u8> {
    fn put(node: &Node, out: &mut String) {
        match node {
            Node::Plain(plain) => out.push_str(plain),
            Node::List(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    out.push_str(if i == 0 { "" } else { "," });
                    put(item, out);
                }
                out.push(']');
            }
            Node::Fields(fields) => {
                out.push('{');
                for (i, (name, value)) in fields.iter().enumerate() {
                    out.push_str(if i == 0 { "" } else { "," });
                    out.push_str(&Value::from(name.as_str()).to_string());
                    out.push(':');
                    put(value, out);
                }
                out.push('}');
            }
        }
    }
    let mut out = String::new();
    put(node, &mut out);
    text::tidy(out.as_bytes())
}
