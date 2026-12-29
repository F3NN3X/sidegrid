//! What there is of the user's own to know it by, and how it is told from the names that Sidegrid and the packages give their values.
use super::Left;
use super::common::is_common;
use super::text::{Kind, has_link, has_words, kind};
use crate::known::Known;
use crate::names::SCOPES;
use crate::package::{embedded_catalog, embedded_sources};
use serde_json::Value;
use std::collections::BTreeSet;

/// A connection with a shorter id is only found where the name of a value has it: as a word it is in too much else.
const SHORTEST: usize = 3;

#[derive(Debug, Default)]
pub struct Own {
    /// What is connected: which source or package/kind it is for, and its id.
    pub connections: Vec<(String, String)>,
    /// Those of these ids that somebody's own title was made into. One counts where an id can stand, and not in what somebody wrote.
    pub ids: Vec<String>,
    /// What they and their PC can be found by: addresses, accounts, places, and what the PC is called.
    pub words: Vec<String>,
    /// What they call values, connections and displays. One that is a word of Sidegrid's own, such as "CPU", says nothing of them.
    pub names: Vec<String>,
}

/// The parts that the names of values and commands are made of, wherever they come from. They say nothing of anybody.
#[derive(Debug, Default)]
pub struct Parts {
    /// What a whole name begins with.
    first: BTreeSet<String>,
    all: BTreeSet<String>,
}

impl Parts {
    pub fn of(known: &[&Known]) -> Self {
        let mut found = Self::default();
        for (id, source) in embedded_sources() {
            found.first.insert(id.clone());
            found.source(source, true);
        }
        found.first.extend(SCOPES.map(str::to_string));
        for plugin in known.iter().filter_map(|known| known.plugin.as_ref()) {
            found.source(plugin, false);
        }
        found.all.extend(found.first.iter().cloned());
        found
    }

    fn source(&mut self, source: &Value, is_ours: bool) {
        for all in ["values", "commands"].map(|key| source[key].as_object()) {
            for (name, def) in all.into_iter().flatten() {
                let first = name.split('.').next().filter(|_| is_ours);
                self.first.extend(first.map(str::to_string));
                let fields = def["fields"].as_object().into_iter().flatten();
                let names = fields.map(|(field, _)| field).chain([name]);
                let parts = names.flat_map(|name| name.split('.'));
                self.all.extend(parts.map(str::to_string));
            }
        }
    }

    fn has(&self, part: &str) -> bool {
        self.all.contains(part.trim().to_lowercase().as_str())
    }

    /// The parts of a name that somebody made up: the key of a row, a place, an id. None: it is no name of a value or a command.
    /// `is_expected`: only a name can stand there.
    fn made_up<'t>(&self, name: &'t str, is_expected: bool) -> Option<Vec<&'t str>> {
        let parts: Vec<&str> = name.split('.').filter(|part| !part.is_empty()).collect();
        let catalog = embedded_catalog();
        let found = catalog.value_of(name, None);
        let found = found.or_else(|| catalog.command_of(name));
        if let Some((_, declared, _)) = found {
            let declared: Vec<&str> = declared.split('.').collect();
            // With a place in the middle: weather.berlin.temp.
            if declared.len() < parts.len() {
                return Some(vec![parts[1]]);
            }
            let made = parts.iter().zip(&declared).filter(|(_, own)| **own == "*");
            return Some(made.map(|(part, _)| *part).collect());
        }
        // A field of one row of a list.
        if let Some((list, key, field)) = row_of(name)
            && let Some((_, _, def)) = catalog.value_of(list, None)
            && def["fields"].get(field).is_some()
        {
            return Some(vec![key]);
        }
        let first = parts.first()?;
        if *first == "pkg" && (is_expected || parts.len() > 3) {
            // The name of the package is its author's.
            return Some(self.others(parts.get(3..).unwrap_or_default()));
        }
        (is_expected && self.first.contains(*first)).then(|| self.others(&parts[1..]))
    }

    /// Whether this is the name of a value or a command, or begins as one does.
    pub fn is_name(&self, text: &str) -> bool {
        let first = text.trim_start_matches('-').split('.').next();
        first.is_some_and(|first| self.first.contains(first))
    }

    /// Whether all of a text is the name of a value or a command that there is.
    pub fn is_whole_name(&self, text: &str) -> bool {
        self.made_up(text, false).is_some()
    }

    fn others<'t>(&self, parts: &[&'t str]) -> Vec<&'t str> {
        let others = parts.iter().filter(|part| **part != "*" && !self.has(part));
        others.copied().collect()
    }

    /// Whether a name is of one of the things of this PC, by what that is called: a row of a list, such as a battery or a drive. A number
    /// or a letter says nothing of anybody, but one as long as those of Discord is of one channel.
    pub fn is_of_a_thing(&self, name: &str, is_expected: bool) -> bool {
        let first = name.split('.').next().unwrap_or_default();
        // These are the widget's own.
        let is_inside = first != "this" && first != "pkg" && SCOPES.contains(&first);
        let made = self.made_up(name, is_expected).filter(|_| !is_inside);
        let says = |part: &&str| {
            part.len() > 14 || (part.len() > 1 && part.contains(|c: char| c.is_alphabetic()))
        };
        made.is_some_and(|made| made.iter().any(says))
    }

    /// The text with only that of each name which somebody made up. In braces only names stand.
    pub fn without_names(&self, text: &str, is_name: bool) -> String {
        self.taken_apart(text, is_name).0
    }

    /// The same, and whether one of the names is of a thing of this PC.
    fn taken_apart(&self, text: &str, is_name: bool) -> (String, bool) {
        let is_in = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '*');
        let (mut left, mut rest, mut deep) = (String::with_capacity(text.len()), text, 0usize);
        let mut has_thing = false;
        while let Some(c) = rest.chars().next() {
            let end = rest.find(|c| !is_in(c)).unwrap_or(rest.len());
            if end == 0 {
                deep = match c {
                    '{' => deep + 1,
                    '}' => deep.saturating_sub(1),
                    _ => deep,
                };
                left.push(c);
                rest = &rest[c.len_utf8()..];
                continue;
            }
            let word = &rest[..end];
            rest = &rest[end..];
            let name = word.trim_matches(['.', '-']);
            has_thing |= self.is_of_a_thing(name, is_name || deep > 0);
            match self.made_up(name, is_name || deep > 0) {
                Some(made) => {
                    left.push_str(&made.join(" "));
                    // Which of its readings: cpu.load@max.
                    rest = rest.strip_prefix('@').unwrap_or(rest);
                    left.push(' ');
                }
                None => left.push_str(word),
            }
        }
        (left, has_thing)
    }
}

/// The list, the key of the row, and the field.
fn row_of(name: &str) -> Option<(&str, &str, &str)> {
    let (front, field) = name.rsplit_once('.')?;
    let (list, key) = front.rsplit_once('.')?;
    Some((list, key, field))
}

impl Own {
    fn has_id(&self, text: &str, parts: &Parts) -> bool {
        let mut ids = self.ids.iter().filter(|id| id.len() >= SHORTEST);
        ids.any(|id| has_words(text, id) && !parts.has(id) && !is_common(id))
    }

    /// Whether all of a text is one of them.
    pub fn is_id(&self, text: &str, parts: &Parts) -> bool {
        self.ids.iter().any(|id| id == text.trim()) && self.has_id(text, parts)
    }

    /// Whether one of these is in it that isn't a word everybody has.
    fn has_any(text: &str, words: &[String], parts: &Parts) -> bool {
        let mut words = words.iter().filter(|word| has_words(text, word));
        words.any(|word| !parts.has(word) && !is_common(word))
    }

    /// What of the user's is in a text. `is_name`: it is the name of a value.
    pub fn find(&self, text: &str, is_name: bool, parts: &Parts) -> Option<Left> {
        let (text, has_thing) = parts.taken_apart(text, is_name);
        match kind(&text) {
            Some(Kind::Address) => Some(Left::Address),
            Some(Kind::Path) => Some(Left::Path),
            Some(Kind::Key) => Some(Left::Key),
            None => {
                let is_in = self.words.iter().any(|word| has_words(&text, word))
                    || Self::has_any(&text, &self.names, parts)
                    || (is_name && self.has_id(&text, parts));
                match is_in {
                    true => Some(if is_name { Left::Value } else { Left::Word }),
                    false => has_thing.then_some(Left::Thing),
                }
            }
        }
    }

    /// The same for code and for the names of parts, which are full of common words: one that is a part of a name everybody has says
    /// nothing there, such as "Load".
    pub fn is_in_code(&self, code: &str, parts: &Parts) -> bool {
        let code = parts.without_names(code, false);
        Self::has_any(&code, &self.words, parts)
            || Self::has_any(&code, &self.names, parts)
            || self.has_id(&code, parts)
    }

    /// The text with every name of a value or a command in it as anybody has it: without which connection or place it is of. None: there is
    /// no such name.
    pub fn plain(&self, text: &str) -> Option<String> {
        if !text.contains('.') || has_link(text) {
            return Some(text.to_string());
        }
        let is_in = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '*');
        let mut made = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find(is_in) {
            made.push_str(&rest[..at]);
            rest = &rest[at..];
            let end = rest.find(|c| !is_in(c)).unwrap_or(rest.len());
            made.push_str(&self.name(&rest[..end])?);
            rest = &rest[end..];
        }
        made.push_str(rest);
        Some(made)
    }

    fn name(&self, name: &str) -> Option<String> {
        let mut parts: Vec<&str> = name.split('.').collect();
        if parts.len() < 3 {
            return Some(name.to_string());
        }
        if parts[0] == "pkg" {
            if parts.len() > 3 {
                parts[3] = "*";
            }
            return Some(parts.join("."));
        }
        let catalog = embedded_catalog();
        let mut connected = self.connections.iter();
        let is_own = connected.any(|(of, id)| of == parts[0] && id == parts[1]);
        if !is_own && let Some(plain) = catalog.without_place(name) {
            return Some(plain);
        }
        // Each deck is one that somebody connected, also one that is gone by now. The list of them is none: deck.decks.
        let is_deck = parts[0] == "deck" && parts[1] != "*";
        if !is_own && (!is_deck || catalog.knows(&parts[..2].join("."))) {
            return Some(name.to_string());
        }
        parts.remove(1);
        let plain = parts.join(".");
        (catalog.knows(&plain) || catalog.command_of(&plain).is_some()).then_some(plain)
    }
}
