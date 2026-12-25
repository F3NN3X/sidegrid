//! JSON in the order it was written in, to change something in it: everything else comes out as it was.
use super::text;
use serde_json::Value;
use sidegrid_formats::VERSION;

const SAVED_BY: &str = "savedBy";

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

    /// Calls a field something else. One that has that name already goes: only what was put on the document later can have both.
    pub fn call(&mut self, from: &str, to: &str) -> bool {
        let Self::Fields(fields) = self else {
            return false;
        };
        if !fields.iter().any(|(n, _)| n == from) {
            return false;
        }
        fields.retain(|(n, _)| n != to);
        let old = fields.iter_mut().find(|(n, _)| n == from);
        old.is_some_and(|(name, _)| {
            *name = to.to_string();
            true
        })
    }

    /// Says which version writes it.
    pub fn sign(&mut self) {
        let Self::Fields(fields) = self else {
            return;
        };
        fields.retain(|(name, _)| name != SAVED_BY);
        let at = usize::from(fields.first().is_some_and(|(name, _)| name == "format"));
        let version = Value::from(VERSION).to_string();
        fields.insert(at, (SAVED_BY.into(), Self::Plain(version)));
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

/// The document as it is kept: laid out, and with the version of the app that writes it, behind its format.
pub fn saved(json: &[u8]) -> Vec<u8> {
    let json = text::without_mark(json);
    let is_object = serde_json::from_slice::<Value>(json).is_ok_and(|doc| doc.is_object());
    let Some(json) = std::str::from_utf8(json).ok().filter(|_| is_object) else {
        return text::tidy(json);
    };
    let mut doc = read(&mut &*json);
    doc.sign();
    written(&doc)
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

#[test]
fn what_is_saved_says_by_whom_and_keeps_its_order() {
    let now = |json: &str| String::from_utf8(saved(json.as_bytes())).expect("text");
    let of = |front: &str| String::from_utf8(text::tidy(front.as_bytes())).expect("text");
    let new = now(r#"{"format":1,"b":1.50,"a":"\u00e9","savedBy":"9999.0.0"}"#);
    let should = format!(r#"{{"format":1,"savedBy":"{VERSION}","b":1.50,"a":"\u00e9"}}"#);
    assert_eq!(new, of(&should));
    assert_eq!(now(&new), new, "and a second time nothing at all");
    assert_eq!(
        now(r#"{"doc":1}"#),
        of(&format!(r#"{{"savedBy":"{VERSION}","doc":1}}"#))
    );
    assert_eq!(now("[1]"), of("[1]"));
}
