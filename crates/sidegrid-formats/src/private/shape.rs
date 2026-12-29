//! What can stand at a place of a document, as the schemas say it. So a key that is new in a format is known here by itself.
use crate::bundle;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// One way of writing it: the schemas that hold together, and what the definitions among them are called.
#[derive(Debug, Clone, Default)]
pub struct Way {
    parts: Vec<&'static Value>,
    names: Vec<&'static str>,
}

/// All the ways there are. None: nobody says what stands there.
#[derive(Debug, Clone, Default)]
pub struct Shape(Arc<[Way]>);

fn listed<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// Each of these ways together with each of those.
fn together(all: &[Way], with: &[Way]) -> Vec<Way> {
    let one = |a: &Way, b: &Way| Way {
        parts: [&a.parts[..], &b.parts].concat(),
        names: [&a.names[..], &b.names].concat(),
    };
    let all = all.iter().flat_map(|a| with.iter().map(move |b| one(a, b)));
    all.collect()
}

/// Those of a schema. Each is taken apart once: an element can be any of more than thirty, and a widget has many.
fn ways(schema: &'static Value) -> Arc<[Way]> {
    static KNOWN: OnceLock<Mutex<HashMap<usize, Arc<[Way]>>>> = OnceLock::new();
    let known = || {
        let all = KNOWN.get_or_init(Mutex::default).lock();
        all.unwrap_or_else(PoisonError::into_inner)
    };
    // It is in the program itself, so nothing else is ever at its place.
    let at = std::ptr::from_ref(schema) as usize;
    let found = known().get(&at).cloned();
    found.unwrap_or_else(|| {
        let all: Arc<[Way]> = apart(schema).into();
        known().insert(at, Arc::clone(&all));
        all
    })
}

/// These in one.
fn any(mut all: Vec<Arc<[Way]>>) -> Shape {
    match all.len() {
        1 => Shape(all.remove(0)),
        _ => Shape(all.iter().flat_map(|ways| ways.iter().cloned()).collect()),
    }
}

fn apart(schema: &'static Value) -> Vec<Way> {
    let mut all = vec![Way {
        parts: vec![schema],
        names: Vec::new(),
    }];
    if let Some(to) = schema.get("$ref").and_then(Value::as_str) {
        let name = to.rsplit('/').next().unwrap_or_default();
        all[0].names.push(name);
        if let Some(own) = bundle::at(to.trim_start_matches('#')) {
            all = together(&all, &ways(own));
        }
    }
    for own in listed(schema, "allOf") {
        all = together(&all, &ways(own));
    }
    for key in ["anyOf", "oneOf"] {
        let any = any(listed(schema, key).iter().map(ways).collect()).0;
        if !any.is_empty() {
            all = together(&all, &any);
        }
    }
    all
}

/// The definitions that hold a name of a part, a colour or a version.
const STRICT: [&str; 7] = [
    "Id",
    "PartName",
    "AnyIcon",
    "IconName",
    "Color",
    "FreeColor",
    "SavedBy",
];
/// What the patterns have that let through a word of anybody's, or a day.
const LOOSE: [&str; 4] = ["\\S", "{1,48}", "{0,79}", "\\d{4}-"];

impl Way {
    #[cfg(test)]
    pub fn parts(&self) -> &[&'static Value] {
        &self.parts
    }

    /// What stands at this key. `is_listed`: the format names the key, and it isn't one that somebody made up.
    fn child(&self, key: &str) -> (Shape, bool) {
        let own = |of: &str| {
            let all = self.parts.iter();
            all.filter_map(|part| part.get(of)).collect::<Vec<_>>()
        };
        let named: Vec<_> = own("properties")
            .iter()
            .filter_map(|all| all.get(key))
            .map(ways)
            .collect();
        if !named.is_empty() {
            return (any(named), true);
        }
        let others = own("additionalProperties");
        let others = others.into_iter().filter(|other| other.is_object());
        (any(others.map(ways).collect()), false)
    }

    fn requires(&self) -> impl Iterator<Item = &'static str> {
        let all = self.parts.iter().flat_map(|part| listed(part, "required"));
        all.filter_map(Value::as_str)
    }

    /// Whether this is that way, and how much of it nobody knows there.
    fn fits(&self, map: &Map<String, Value>) -> Option<usize> {
        let is_object = |part: &&Value| part["type"] == "object" || part["properties"].is_object();
        if !self.parts.iter().any(is_object) || !self.requires().all(|key| map.contains_key(key)) {
            return None;
        }
        let mut unknown = 0;
        for (key, value) in map {
            let (shape, is_listed) = self.child(key);
            unknown += usize::from(!is_listed && shape.0.is_empty());
            let is_another = |way: &Way| {
                let said = way.parts.iter().filter_map(|part| part.get("const"));
                said.into_iter().any(|only| only != value)
            };
            if !shape.0.is_empty() && shape.0.iter().all(is_another) {
                return None;
            }
        }
        Some(unknown)
    }

    pub fn is(&self, name: &str) -> bool {
        self.names.contains(&name)
    }

    /// Whether a text can stand here.
    fn takes_text(&self) -> bool {
        let mut kinds = self.parts.iter().map(|part| &part["type"]);
        kinds.any(|kind| match kind {
            Value::Array(all) => all.iter().any(|one| one == "string"),
            one => one == "string",
        })
    }

    /// Whether that text is one of a few, or a number, a colour or the name of a part: nothing that anybody writes to be read.
    fn is_strict(&self) -> bool {
        let is_fixed = |part: &&Value| part.get("const").is_some() || part.get("enum").is_some();
        let mut patterns = self
            .parts
            .iter()
            .filter_map(|part| part["pattern"].as_str());
        STRICT.iter().any(|name| self.is(name))
            || self.parts.iter().any(is_fixed)
            || patterns.any(|own| !LOOSE.iter().any(|sign| own.contains(sign)))
    }

    /// What the keys are that somebody made up. None: they can be anything.
    pub fn keys(&self) -> Option<Shape> {
        let mut keys = self
            .parts
            .iter()
            .filter_map(|part| part.get("propertyNames"));
        keys.next().map(|keys| Shape(ways(keys)))
    }

    pub fn at(&self, key: &str) -> (Shape, bool) {
        self.child(key)
    }

    /// Whether it can be without this one of its keys, when `left` others stay.
    pub fn can_miss(&self, key: &str, left: usize) -> bool {
        let least = self
            .parts
            .iter()
            .filter_map(|part| part.get("minProperties"));
        let least = least.filter_map(Value::as_u64).max().unwrap_or(0);
        !self.requires().any(|own| own == key) && left as u64 >= least
    }

    /// What the keys are that somebody made up, such as `ValueName`.
    pub fn is_keyed_by(&self, name: &str) -> bool {
        let keys = self
            .parts
            .iter()
            .filter_map(|part| part.get("propertyNames"));
        keys.map(ways).any(|all| all.iter().any(|way| way.is(name)))
    }
}

impl Shape {
    #[cfg(test)]
    pub fn ways(&self) -> &[Way] {
        &self.0
    }

    /// The definition with this title.
    pub fn of(title: &str) -> Self {
        let mut all = bundle::definition(title).map(apart).unwrap_or_default();
        let name = bundle::bundle()["$defs"].as_object();
        let name = name.and_then(|all| Some(all.get_key_value(title)?.0.as_str()));
        all.iter_mut().for_each(|way| way.names.extend(name));
        Self(all.into())
    }

    /// Whether one of the ways is this definition, such as `Condition`.
    pub fn is(&self, name: &str) -> bool {
        self.0.iter().any(|way| way.is(name))
    }

    /// The way this one is written.
    pub fn way(&self, map: &Map<String, Value>) -> Option<&Way> {
        let fits = self.0.iter().filter_map(|way| Some((way.fits(map)?, way)));
        fits.min_by_key(|(unknown, _)| *unknown).map(|(_, way)| way)
    }

    /// What is in the list that stands here, and how many of them it has at least.
    pub fn items(&self) -> (Self, usize) {
        let lists = self.0.iter().flat_map(|way| &way.parts);
        let lists: Vec<_> = lists.filter(|part| part["items"].is_object()).collect();
        let least = lists.iter().filter_map(|part| part["minItems"].as_u64());
        let least = least.min().unwrap_or(0) as usize;
        let all = lists.iter().map(|part| ways(&part["items"]));
        (any(all.collect()), least)
    }

    /// Whether somebody can have written this text here to be read. When nobody can say, they did. `is_known`: it is the name of a value.
    pub fn is_written(&self, is_known: bool) -> bool {
        let mut ways = self.0.iter().filter(|way| way.takes_text()).peekable();
        let is_strict = |way: &Way| way.is_strict() || (is_known && way.is("ValueName"));
        ways.peek().is_none() || ways.any(|way| !is_strict(way))
    }

    /// Whether the format itself has this word, so nobody made it up.
    pub fn has_word(&self, text: &str) -> bool {
        let mut parts = self.0.iter().flat_map(|way| &way.parts);
        parts
            .any(|part| part["const"] == text || listed(part, "enum").iter().any(|own| own == text))
    }
}

#[test]
fn it_is_found_what_stands_where() {
    use serde_json::json;
    let map = |value: &Value| value.as_object().cloned().unwrap_or_default();
    let screen = Shape::of("Screen");
    let doc = map(
        &json!({ "format": 1, "title": "a", "size": {}, "grid": {}, "theme": "", "pages": [] }),
    );
    let (pinned, _) = screen.way(&doc).expect("a screen").at("pinned");
    let (rail, _) = pinned
        .items()
        .0
        .way(&map(&json!({ "id": "a" })))
        .expect("one")
        .at("rail");
    let key = json!({ "id": "a", "title": "Go", "icon": "play", "tap": { "page": "x" } });
    let items = rail.items().0;
    let key = items.way(&map(&key)).expect("a key");
    assert!(!key.can_miss("tap", 3) && key.can_miss("badge", 3));
    assert!(key.at("tap").0.is("Action") && key.at("badge").0.is("Condition"));
    let element = json!({ "col": [{ "button": "x", "tap": { "page": "x" } }] });
    let col = Shape::of("Element");
    let (inside, _) = col.way(&map(&element)).expect("one").at("col");
    let button = inside.items().0;
    let button = button.way(&map(&element["col"][0])).expect("one");
    assert!(!button.can_miss("tap", 3) && button.at("button").0.is("Template"));
}
