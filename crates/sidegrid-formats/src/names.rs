//! Names of values: the catalog they are looked up in, how a close miss is found, and what a template holds.
use serde_json::Value;
use std::collections::BTreeMap;

/// A word longer than this is nothing anyone meant to be a typo of.
const LONGEST_WORD: usize = 64;

/// How far apart two words may be and still be taken for a typo.
pub fn nearest<'a>(word: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    closest(word, candidates).map(|(_, c)| c)
}

/// The same, with how far apart they are.
pub fn closest<'a>(
    word: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<(usize, &'a str)> {
    let length = word.chars().count();
    if length > LONGEST_WORD {
        return None;
    }
    let allowed = 2.max(length / 4);
    candidates
        .into_iter()
        .map(|c| (distance(word, c), c))
        .filter(|(d, _)| *d <= allowed)
        .min_by_key(|(d, _)| *d)
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (above + 1)
                .min(row[j] + 1)
                .min(diagonal + usize::from(ca != *cb));
            diagonal = above;
        }
    }
    row[b.len()]
}

/// `a, b and c` as the text of a fix.
pub fn list<'a>(words: impl IntoIterator<Item = &'a str>) -> String {
    let words: Vec<&str> = words.into_iter().collect();
    const SHOWN: usize = 24;
    let mut text = words
        .iter()
        .take(SHOWN)
        .copied()
        .collect::<Vec<_>>()
        .join(", ");
    if words.len() > SHOWN {
        text.push_str(", ...");
    }
    text
}

/// Every value Sidegrid itself brings, by name.
#[derive(Default)]
pub struct Catalog {
    values: BTreeMap<String, Value>,
}

impl Catalog {
    /// From the parsed `source.json` files. A file without values adds nothing.
    pub fn from_sources<'a>(sources: impl IntoIterator<Item = &'a Value>) -> Self {
        let mut values = BTreeMap::new();
        for source in sources {
            if let Some(found) = source.get("values").and_then(Value::as_object) {
                values.extend(found.iter().map(|(k, v)| (k.clone(), v.clone())));
            }
        }
        Self { values }
    }

    /// A name with `*` for one part of it stands for any name that fits.
    fn get(&self, name: &str) -> Option<&Value> {
        self.values.get(name).or_else(|| {
            let parts: Vec<&str> = name.split('.').collect();
            self.values.iter().find_map(|(pattern, def)| {
                let p: Vec<&str> = pattern.split('.').collect();
                let fits = p.len() == parts.len()
                    && p.iter().zip(&parts).all(|(a, b)| *a == "*" || a == b);
                fits.then_some(def)
            })
        })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.values.keys().map(String::as_str)
    }
}

/// Where a name is looked up. Names with a scope in front (set., my., item., up., this.) each get their own place in
/// `resolve` when the step that brings them comes; until then they are unknown.
pub struct Scope<'a> {
    catalog: &'a Catalog,
}

impl<'a> Scope<'a> {
    pub fn new(catalog: &'a Catalog) -> Self {
        Self { catalog }
    }

    /// What is known about the value, or none when there is no such value.
    pub fn resolve(&self, name: &str) -> Option<&'a Value> {
        match name.split('.').next().unwrap_or_default() {
            "set" | "my" | "item" | "up" | "this" => None,
            _ => self.catalog.get(name),
        }
    }

    pub fn nearest(&self, name: &str) -> Option<&'a str> {
        nearest(name, self.catalog.names())
    }

    pub fn names(&self) -> impl Iterator<Item = &'a str> {
        self.catalog.names()
    }
}

/// One thing in braces in a template.
#[derive(Debug, PartialEq, Eq)]
pub enum Slot {
    /// `{name}` or `{name:format}`.
    Value {
        name: String,
        format: Option<String>,
    },
    /// `{a of b}`.
    Of(String, String),
}

/// The slots of a template, or what is wrong with its braces.
pub fn slots(template: &str) -> Result<Vec<Slot>, String> {
    let mut found = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (i, c) in template.char_indices() {
        match c {
            '{' => {
                if depth == 0 {
                    start = i + 1;
                }
                depth += 1;
            }
            '}' => {
                depth = depth.checked_sub(1).ok_or("a } without a { before it")?;
                if depth == 0 {
                    found.push(slot(&template[start..i])?);
                }
            }
            _ => {}
        }
    }
    if depth > 0 {
        return Err("a { that is never closed".to_string());
    }
    Ok(found)
}

fn slot(inner: &str) -> Result<Slot, String> {
    let bad = || format!("{{{inner}}} is not {{name}}, {{name:format}} or {{a of b}}");
    if let Some((a, b)) = inner.split_once(" of ") {
        return if is_name(a) && is_name(b) {
            Ok(Slot::Of(a.into(), b.into()))
        } else {
            Err(bad())
        };
    }
    let (name, format) = match inner.split_once(':') {
        Some((n, f)) => (n, Some(f.to_string())),
        None => (inner, None),
    };
    if is_name(name) && format.as_deref() != Some("") {
        Ok(Slot::Value {
            name: name.into(),
            format,
        })
    } else {
        Err(bad())
    }
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && !text.contains(char::is_whitespace)
}

/// Names a device in Windows, which no file or folder may be called.
const DEVICES: [&str; 4] = ["con", "prn", "aux", "nul"];

/// Small letters, digits and dashes, at most 48, not starting with a dash: the `Id` schema.
pub fn is_id(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && text.len() <= 48
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// A name Windows gives a device, which no file or folder may be called.
pub fn device(segment: &str) -> bool {
    let numbered = |prefix: &str| {
        segment
            .strip_prefix(prefix)
            .is_some_and(|n| matches!(n.as_bytes(), [b'1'..=b'9']))
    };
    DEVICES.contains(&segment) || numbered("com") || numbered("lpt")
}

/// A name Sidegrid keeps for itself.
pub fn reserved(segment: &str) -> bool {
    matches!(segment, "sidegrid" | "mine" | "pkg")
}

/// The first word of a value's name says where it comes from, and these are taken.
pub const SCOPES: [&str; 9] = [
    "this",
    "set",
    "my",
    "item",
    "up",
    "n",
    "pkg",
    "pages",
    "connections",
];
