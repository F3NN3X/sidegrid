//! What a name stands for, as far as the checker needs to know: its kind, whether it keeps readings, and what a list holds.
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Number,
    Text,
    Word,
    Bool,
    Time,
    List,
    Series,
    Picture,
    Video,
    Color,
    Meter,
    Id,
    Action,
    /// Whatever a person picks: it passes every check, as the program cannot know.
    Any,
}

impl Kind {
    fn of(word: &str) -> Self {
        match word {
            "text" => Self::Text,
            "word" => Self::Word,
            "bool" => Self::Bool,
            "time" => Self::Time,
            "list" => Self::List,
            "series" => Self::Series,
            "picture" => Self::Picture,
            "video" => Self::Video,
            "color" => Self::Color,
            "meter" => Self::Meter,
            "id" => Self::Id,
            _ => Self::Number,
        }
    }

    /// As the formats call it.
    pub fn word(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::Text => "text",
            Self::Word => "word",
            Self::Bool => "bool",
            Self::Time => "time",
            Self::List => "list",
            Self::Series => "series",
            Self::Picture => "picture",
            Self::Video => "video",
            Self::Color => "color",
            Self::Meter => "meter",
            Self::Id => "id",
            Self::Action => "action",
            Self::Any => "anything",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Info {
    pub kind: Kind,
    pub history: bool,
    pub top: bool,
    /// The value says how it is joined over several connections.
    pub together: bool,
    /// For a list setting: one of its rows can be read by its key.
    pub by_key: bool,
    /// For a list: what each item has. None for a list of picked values or words.
    pub fields: Option<Vec<(String, Info)>>,
    /// For a word: what is written for each of those it says it can be.
    pub words: Vec<String>,
}

fn words(def: &Value) -> Vec<String> {
    let all = |key: &str| {
        def.get(key)
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
    };
    let named = all("map").filter_map(|(_, label)| Some(label.as_str()?.to_string()));
    let is_named = |word: &String| all("map").any(|(named, _)| named == word);
    let plain = all("states").map(|(word, _)| word.clone());
    named.chain(plain.filter(|word| !is_named(word))).collect()
}

impl Info {
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            history: false,
            top: false,
            together: false,
            by_key: false,
            fields: None,
            words: Vec::new(),
        }
    }

    pub fn any() -> Self {
        Self::new(Kind::Any)
    }

    /// From a value of a source.
    pub fn of(def: &Value) -> Self {
        let kind = Kind::of(def.get("type").and_then(Value::as_str).unwrap_or("number"));
        let fields = def.get("fields").and_then(Value::as_object).map(|fields| {
            fields
                .iter()
                .map(|(name, field)| (name.clone(), Self::of(field)))
                .collect()
        });
        Self {
            kind,
            history: def.get("history") == Some(&Value::Bool(true)),
            top: def.get("max").is_some(),
            together: def.get("together").is_some(),
            by_key: false,
            fields: if kind == Kind::List {
                fields.or(Some(Vec::new()))
            } else {
                None
            },
            words: if kind == Kind::Word {
                words(def)
            } else {
                Vec::new()
            },
        }
    }

    /// From a setting, as `set.` and its id reads it.
    pub fn of_setting(setting: &Value) -> Self {
        let flag = |key: &str| setting.get(key) == Some(&Value::Bool(true));
        match setting
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default()
        {
            "switch" => Self::new(Kind::Bool),
            "number" => Self {
                top: setting.get("max").is_some(),
                ..Self::new(Kind::Number)
            },
            "choice" if flag("many") => Self::new(Kind::List),
            "choice" if numbers(setting) => Self::new(Kind::Number),
            "choice" | "text" | "icon" => Self::new(Kind::Text),
            "time" => Self::new(Kind::Time),
            "values" => Self::new(Kind::List),
            "picture" => Self::new(Kind::Picture),
            "action" => Self::new(Kind::Action),
            "list" => Self {
                by_key: setting.get("key").is_some(),
                fields: Some(
                    setting
                        .get("fields")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|f| {
                            Some((f.get("id")?.as_str()?.to_string(), Self::of_setting(f)))
                        })
                        .collect(),
                ),
                ..Self::new(Kind::List)
            },
            _ => Self::any(),
        }
    }

    /// From a value `my` starts as.
    pub fn of_memory(start: &Value) -> Self {
        Self::new(match start {
            Value::Bool(_) => Kind::Bool,
            Value::Number(_) => Kind::Number,
            _ => Kind::Text,
        })
    }

    /// A list of things with these fields, as `pages` and `connections` are.
    pub fn list_of(fields: &[(&str, Kind)]) -> Self {
        Self {
            fields: Some(
                fields
                    .iter()
                    .map(|(name, kind)| (name.to_string(), Self::new(*kind)))
                    .collect(),
            ),
            ..Self::new(Kind::List)
        }
    }

    pub fn is(&self, wanted: &[Kind]) -> bool {
        self.kind == Kind::Any || wanted.contains(&self.kind)
    }

    pub fn field(&self, name: &str) -> Option<&Info> {
        self.fields
            .as_ref()?
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, i)| i)
    }

    pub fn field_names(&self) -> impl Iterator<Item = &str> {
        self.fields.iter().flatten().map(|(n, _)| n.as_str())
    }
}

/// A choice whose options are all numbers is a number.
fn numbers(setting: &Value) -> bool {
    let options = setting.get("options").and_then(Value::as_array);
    options.is_some_and(|all| {
        !all.is_empty()
            && all
                .iter()
                .all(|o| o.get("value").is_some_and(Value::is_number))
    })
}
