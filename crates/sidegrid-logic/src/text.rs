//! A text as a template with the values it names, at one moment. The page writes the numbers, as the user set them (°C or °F, 12 or
//! 24 hours, decimals): what goes out is the template, each value with its unit.
use crate::values::{Values, known};
use serde::Serialize;
use serde_json::Value;

/// A value a template names, as it was: `value` is `None` when it was not known.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Named {
    pub name: String,
    pub value: Option<Value>,
    pub unit: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Text {
    pub template: String,
    pub values: Vec<Named>,
}

/// The pieces of braces in a template: what stands between `{` and `}`, with where it starts and ends.
fn groups(template: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut open = None;
    for (at, c) in template.char_indices() {
        match (c, open) {
            ('{', _) => open = Some(at),
            ('}', Some(start)) => {
                found.push((start, at + 1));
                open = None;
            }
            _ => {}
        }
    }
    found
}

/// The names a template reads, once each: the words of a brace that have a dot, without what comes after a colon.
pub fn names_of(template: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (start, end) in groups(template) {
        for word in template[start + 1..end - 1].split_whitespace() {
            let name = word.split(':').next().unwrap_or_default();
            if name.contains('.') && !names.iter().any(|known| known == name) {
                names.push(name.to_string());
            }
        }
    }
    names
}

/// Whether the page writes anything into it, such as a value or the time.
pub fn has_values(template: &str) -> bool {
    !groups(template).is_empty()
}

/// The names of which it says how much is left.
pub fn left_in(template: &str) -> impl Iterator<Item = &str> {
    groups(template)
        .into_iter()
        .filter_map(|(start, end)| template[start + 1..end - 1].strip_suffix(":left"))
}

/// Puts what the server knows into a template: `fill` is given the name and the format of a single word in braces, and gives the text
/// that takes its place, or `None` to leave it for the page.
pub fn fill(template: &str, fill: impl Fn(&str, Option<&str>) -> Option<String>) -> String {
    let mut out = String::new();
    let mut from = 0;
    for (start, end) in groups(template) {
        let inside = &template[start + 1..end - 1];
        let (name, format) = match inside.split_once(':') {
            Some((name, format)) => (name, Some(format)),
            None => (inside, None),
        };
        let replacement = if name.contains(char::is_whitespace) {
            None
        } else {
            fill(name, format)
        };
        if let Some(replacement) = replacement {
            out.push_str(&template[from..start]);
            out.push_str(&replacement);
            from = end;
        }
    }
    out.push_str(&template[from..]);
    out
}

/// The template with the values it names, and what is needed to say how much is left of one.
pub fn text(template: &str, values: &dyn Values) -> Text {
    let mut names = names_of(template);
    for top in left_in(template).filter_map(|name| values.top(name)) {
        if !names.iter().any(|name| name == top) {
            names.push(top.to_string());
        }
    }
    let values = names
        .into_iter()
        .map(|name| Named {
            value: known(values.get(&name)).cloned(),
            unit: values.unit(&name).map(str::to_string),
            name,
        })
        .collect();
    Text {
        template: template.to_string(),
        values,
    }
}
