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

/// What the plugin of a package is called among the sources. It has a space, so no name a person writes can reach it: a widget
/// reads the plugin's values as `this.` only.
pub const PLUGIN: &str = "the plugin";

/// What one source brings: where it is from, and what it declares.
struct Entry {
    source: String,
    def: Value,
}

/// Every value and command Sidegrid itself brings, by name.
#[derive(Default)]
pub struct Catalog {
    values: BTreeMap<String, Entry>,
    commands: BTreeMap<String, Entry>,
    /// The sources that can be read for several places, such as weather.
    places: Vec<String>,
}

impl Catalog {
    /// From the parsed `source.json` files, each with the name of its folder. A file without values adds nothing.
    pub fn from_sources<'a>(sources: impl IntoIterator<Item = (&'a str, &'a Value)>) -> Self {
        let mut catalog = Self::default();
        for (id, source) in sources {
            if source.get("places").is_some() {
                catalog.places.push(id.to_string());
            }
            for (key, into) in [
                ("values", &mut catalog.values),
                ("commands", &mut catalog.commands),
            ] {
                if let Some(found) = source.get(key).and_then(Value::as_object) {
                    into.extend(found.iter().map(|(k, v)| {
                        let entry = Entry {
                            source: id.to_string(),
                            def: v.clone(),
                        };
                        (k.clone(), entry)
                    }));
                }
            }
        }
        catalog
    }

    /// A name with `*` for one part of it stands for any name that fits. `owner` limits it to one source.
    fn find<'a>(
        map: &'a BTreeMap<String, Entry>,
        name: &str,
        owner: Option<&str>,
    ) -> Option<&'a Value> {
        Self::find_entry(map, name, owner).map(|e| &e.def)
    }

    fn find_entry<'a>(
        map: &'a BTreeMap<String, Entry>,
        name: &str,
        owner: Option<&str>,
    ) -> Option<&'a Entry> {
        let owned = |e: &'a Entry| owner.is_none_or(|o| e.source == o).then_some(e);
        map.get(name).and_then(owned).or_else(|| {
            let parts: Vec<&str> = name.split('.').collect();
            map.iter().find_map(|(pattern, entry)| {
                let p: Vec<&str> = pattern.split('.').collect();
                let fits = p.len() == parts.len()
                    && p.iter().zip(&parts).all(|(a, b)| *a == "*" || a == b);
                fits.then(|| owned(entry)).flatten()
            })
        })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.values
            .iter()
            .filter(|(_, e)| e.source != PLUGIN)
            .map(|(k, _)| k.as_str())
    }

    /// What a value of a source is, by the name it is read as in that source.
    pub fn value_of(&self, name: &str, owner: Option<&str>) -> Option<(&str, &Value)> {
        Self::find_entry(&self.values, name, owner)
            .or_else(|| self.place(name, owner))
            .map(|e| (e.source.as_str(), &e.def))
    }

    /// With a place in the middle: weather.berlin.temp is weather.temp, read for Berlin. Any word will do for the place.
    fn place(&self, name: &str, owner: Option<&str>) -> Option<&Entry> {
        let (source, rest) = name.split_once('.')?;
        let (_, tail) = rest.split_once('.')?;
        if !self.places.iter().any(|p| p == source) {
            return None;
        }
        Self::find_entry(
            &self.values,
            &format!("{source}.{tail}"),
            owner.or(Some(source)),
        )
    }

    /// The source that brings a command, and what it is.
    pub fn command_of(&self, name: &str) -> Option<(&str, &Value)> {
        Self::find_entry(&self.commands, name, None).map(|e| (e.source.as_str(), &e.def))
    }

    /// Whether a value of this name is declared by any source.
    pub fn knows(&self, name: &str) -> bool {
        self.value_of(name, None).is_some()
    }

    pub fn has_source(&self, id: &str) -> bool {
        self.values
            .values()
            .chain(self.commands.values())
            .any(|e| e.source == id)
    }
}

/// Where a name is looked up. Names with a scope in front each have their own place: `this.` is the values of the
/// widget's source, and `set.`, `my.`, `item.`, `up.` and `n` belong to the widget itself (see `widget`).
pub struct Scope<'a> {
    catalog: &'a Catalog,
    source: Option<&'a str>,
}

impl<'a> Scope<'a> {
    pub fn new(catalog: &'a Catalog) -> Self {
        Self {
            catalog,
            source: None,
        }
    }

    /// The same, for a widget that reads the values of this source as `this.`.
    pub fn with_source(&self, source: Option<&'a str>) -> Self {
        Self {
            catalog: self.catalog,
            source,
        }
    }

    /// Whether Sidegrid brings a source of this name.
    pub fn has_source(&self, id: &str) -> bool {
        self.catalog.has_source(id)
    }

    /// What `this.` stands for: weather.temp is this.temp for a widget whose source is weather. A source with values
    /// under other names has those as they are.
    fn own(map: &'a BTreeMap<String, Entry>, rest: &str, source: &str) -> Option<&'a Value> {
        Catalog::find(map, &format!("{source}.{rest}"), Some(source))
            .or_else(|| Catalog::find(map, rest, Some(source)))
    }

    /// What is known about the value, or none when there is no such value.
    pub fn resolve(&self, name: &str) -> Option<&'a Value> {
        match first_of(name) {
            "this" => {
                let rest = name.strip_prefix("this.")?;
                let source = self.source?;
                Self::own(&self.catalog.values, rest, source)
            }
            "set" | "my" | "item" | "up" | "n" | "pkg" | "pages" | "connections" => None,
            _ => self.catalog.value_of(name, None).map(|(_, def)| def),
        }
    }

    /// The command of a source, or none when there is no such command.
    pub fn command(&self, name: &str) -> Option<&'a Value> {
        match name.split_once('.') {
            Some(("this", rest)) => self
                .source
                .and_then(|s| Self::own(&self.catalog.commands, rest, s)),
            Some(("pkg", _)) => None,
            _ => Catalog::find(&self.catalog.commands, name, None),
        }
    }

    /// Whether a declared name fits one with `*` in it, as in `this.games.*` or `games.*.score`.
    pub fn declared(&self, pattern: &str) -> bool {
        let (owner, rest) = match pattern.split_once('.') {
            Some(("this", rest)) => (self.source, rest),
            _ => (None, pattern),
        };
        if pattern.starts_with("this.") && owner.is_none() {
            return false;
        }
        let parts: Vec<&str> = rest.split('.').collect();
        self.catalog.values.iter().any(|(declared, entry)| {
            let short = owner.and_then(|o| declared.strip_prefix(o)?.strip_prefix('.'));
            let d: Vec<&str> = short.unwrap_or(declared).split('.').collect();
            owner.map_or(entry.source != PLUGIN, |o| entry.source == o)
                && d.len() == parts.len()
                && d.iter().zip(&parts).all(|(d, p)| part_fits(p, d))
        })
    }

    pub fn nearest(&self, name: &str) -> Option<&'a str> {
        nearest(name, self.catalog.names())
    }

    pub fn names(&self) -> impl Iterator<Item = &'a str> {
        self.catalog.names()
    }

    /// Every name a widget with this source can read as `this.`, without the `this.`.
    pub fn this_names(&self) -> Vec<&'a str> {
        let Some(source) = self.source else {
            return Vec::new();
        };
        let values = &self.catalog.values;
        values
            .iter()
            .filter(|(_, e)| e.source == source)
            .map(|(k, _)| {
                let short = k.strip_prefix(source).and_then(|r| r.strip_prefix('.'));
                short.unwrap_or(k)
            })
            .collect()
    }

    pub fn command_names(&self) -> impl Iterator<Item = &'a str> {
        self.catalog
            .commands
            .iter()
            .filter(|(_, e)| e.source != PLUGIN)
            .map(|(k, _)| k.as_str())
    }
}

fn first_of(name: &str) -> &str {
    name.split('.').next().unwrap_or_default()
}

/// One part of a name of mine, which may hold a `*` for something filled in, against one that is declared.
fn part_fits(mine: &str, declared: &str) -> bool {
    declared == "*"
        || mine == declared
        || mine == "*"
        || mine
            .split_once('*')
            .is_some_and(|(a, b)| declared.starts_with(a) && declared.ends_with(b))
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
