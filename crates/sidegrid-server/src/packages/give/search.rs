//! What looks like the user's own in what goes to Themely as it is: in the texts they typed for it, and in the files of a folder. It is said
//! where, and nothing is taken out.
use super::super::Not;
use super::own;
use crate::store::{Kind, Store};
use serde_json::{Value, json};
use sidegrid_formats::Known;
use sidegrid_formats::private::{Cleaner, Left, Own, Parts};
use std::collections::BTreeMap;
use std::path::Path;

/// So many lines of a file are named for one thing that is found in it.
const MOST_LINES: usize = 5;
/// So many things that are found are told.
const MOST: usize = 50;

pub struct Search {
    own: Own,
    parts: Parts,
}

/// Everything there is, to tell the names of values from those that somebody made up.
fn all(store: &Store) -> Vec<Known> {
    store.within(|root| {
        let mine = Known::read(&root.join("mine"), "mine");
        std::iter::once(mine)
            .chain(Known::installed(root))
            .collect()
    })
}

fn with_ours(all: &[Known]) -> Vec<&Known> {
    std::iter::once(Known::builtin()).chain(all).collect()
}

fn what(left: Left) -> &'static str {
    match left {
        Left::Address => "An address",
        Left::Key => "What looks like a key or a password",
        Left::Path => "The place of a file or a folder",
        Left::Word => {
            "An account, a place, this PC, or your name of a connection, a display or a value"
        }
        _ => "The name of something on this PC",
    }
}

fn line(left: Left, place: &str) -> Value {
    json!({ "say": what(left), "more": place })
}

impl Search {
    pub fn open(store: &Store, pc: &str) -> Result<Self, Not> {
        let all = all(store);
        let known = with_ours(&all);
        Ok(Self {
            own: own::words(store, pc, &known, true)?,
            parts: Parts::of(&known),
        })
    }

    fn find(&self, text: &str) -> Option<Left> {
        let found = self.own.find(text, false, &self.parts);
        let is_in_code = || self.own.is_in_code(text, &self.parts);
        found.or_else(|| is_in_code().then_some(Left::Word))
    }

    /// Each of these texts that has something in it, by what the user calls it. Each as `WireMay`.
    pub fn texts(&self, texts: &[(&str, &str)]) -> Vec<Value> {
        let one = |(place, text): &(&str, &str)| Some(line(self.find(text)?, place));
        texts.iter().filter_map(one).collect()
    }

    /// The same for the files of this folder, with the lines it is in. A file that is no text isn't looked into.
    pub fn files(&self, folder: &Path, files: &[String]) -> Result<Vec<Value>, Not> {
        let mut found = Vec::new();
        for file in files {
            found.extend(self.find(file).map(|left| line(left, file)));
            let bytes = std::fs::read(folder.join(file)).map_err(|e| {
                Not::Say(format!(
                    "{file} can't be read, so nobody can say what is in it: {e}"
                ))
            })?;
            let Ok(text) = std::str::from_utf8(&bytes) else {
                continue;
            };
            let mut lines: BTreeMap<Left, Vec<usize>> = BTreeMap::new();
            for (at, text) in text.lines().enumerate() {
                if let Some(left) = self.find(text) {
                    lines.entry(left).or_default().push(at + 1);
                }
            }
            for (left, lines) in lines {
                let named: Vec<String> = lines
                    .iter()
                    .take(MOST_LINES)
                    .map(usize::to_string)
                    .collect();
                let more = match lines.len() - named.len() {
                    0 => String::new(),
                    more => format!(" and {more} more"),
                };
                let what = if lines.len() == 1 { "line" } else { "lines" };
                let place = format!("{file}, {what} {}{more}", named.join(", "));
                found.push(line(left, &place));
            }
        }
        let more = found.len().saturating_sub(MOST);
        found.truncate(MOST);
        if more > 0 {
            found.push(json!({ "say": format!("{more} more of these") }));
        }
        Ok(found)
    }
}

/// A widget or a theme of the user's own as it would be given away: without what is only theirs.
pub fn cleaned(store: &Store, pc: &str, kind: Kind, doc: &Value) -> Result<Value, Not> {
    let all = all(store);
    let known = with_ours(&all);
    let (own, parts) = (own::words(store, pc, &known, true)?, Parts::of(&known));
    let mut doc = doc.clone();
    let title = if kind == Kind::Themes {
        "Theme"
    } else {
        "Widget"
    };
    Cleaner::new(&own, &known, &parts).clean(title, &mut doc);
    Ok(doc)
}
