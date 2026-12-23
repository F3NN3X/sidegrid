//! The names a page asks for: one, every name below one such as `sensors.*`, or `*` for all.
use std::collections::HashSet;

/// The longest a name can be, as `live.schema.json` has it.
const LONGEST: usize = 200;
/// The most one connection can ask for.
pub const MOST: usize = 2000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pattern {
    All,
    /// Every name that begins with this, the dot included.
    Below(String),
    Name(String),
}

impl Pattern {
    /// None when it cannot be a name. A star stands for whole parts, at the end.
    pub fn read(text: &str) -> Option<Self> {
        let is_long = text.is_empty() || text.chars().count() > LONGEST;
        let (name, star) = match text.strip_suffix('*') {
            Some(name) => (name, true),
            None => (text, false),
        };
        if is_long || name.contains(|c: char| c.is_whitespace() || c == '*') {
            return None;
        }
        match (name, star) {
            ("", _) => Some(Self::All),
            (below, true) => below.ends_with('.').then(|| Self::Below(below.to_string())),
            (name, false) => Some(Self::Name(name.to_string())),
        }
    }

    /// All of them, or why not.
    pub fn read_all<'a>(texts: impl Iterator<Item = &'a str>) -> Result<Vec<Self>, String> {
        let mut all = Vec::new();
        for text in texts {
            if all.len() == MOST {
                return Err(format!("At most {MOST} names can be asked for at once."));
            }
            all.push(Self::read(text).ok_or_else(|| {
                format!(
                    "A name has 1 to {LONGEST} characters and no spaces. A star comes alone, or last after a dot."
                )
            })?);
        }
        Ok(all)
    }
}

/// Everything one page asks for, so that a name is looked up and not held against each.
#[derive(Debug, Default)]
pub struct Asked {
    all: bool,
    names: HashSet<String>,
    /// With the dot at the end.
    below: HashSet<String>,
}

impl From<Vec<Pattern>> for Asked {
    fn from(patterns: Vec<Pattern>) -> Self {
        let mut asked = Self::default();
        for pattern in patterns {
            match pattern {
                Pattern::All => asked.all = true,
                Pattern::Below(below) => _ = asked.below.insert(below),
                Pattern::Name(name) => _ = asked.names.insert(name),
            }
        }
        asked
    }
}

impl Asked {
    pub fn fits(&self, name: &str) -> bool {
        self.all || self.names_it(name)
    }

    /// The whole names it asks for.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(String::as_str)
    }

    /// Whether it asks for this name, and not only for all there are. What is costly to read is only read for who does.
    pub fn names_it(&self, name: &str) -> bool {
        let mut dots = name.match_indices('.');
        self.names.contains(name) || dots.any(|(at, _)| self.below.contains(&name[..=at]))
    }

    /// The names that are written out.
    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.names.iter()
    }

    pub fn is_empty(&self) -> bool {
        !self.all && self.names.is_empty() && self.below.is_empty()
    }

    /// Whether one of the names that are written out fits a pattern, of those that `may` is true for.
    pub fn names_one(&self, pattern: &Pattern, may: impl Fn(&str) -> bool) -> bool {
        let fits = |name: &str| match pattern {
            Pattern::All => true,
            Pattern::Below(below) => name.starts_with(below.as_str()),
            Pattern::Name(own) => name == own,
        };
        self.names.iter().any(|name| fits(name) && may(name))
    }

    /// Whether it asks for one of the names that fit a pattern.
    pub fn names_some(&self, pattern: &Pattern) -> bool {
        match pattern {
            Pattern::Name(name) => self.names_it(name),
            Pattern::All => !self.names.is_empty() || !self.below.is_empty(),
            Pattern::Below(below) => {
                let mut own = self.names.iter().chain(&self.below);
                self.names_it(below) || own.any(|own| own.starts_with(below.as_str()))
            }
        }
    }
}
