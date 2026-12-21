//! What is shown of a deck: its page, and the titles and the pictures of its keys.
use super::decks::{Deck, LARGEST};
use super::wire;
use crate::Kind;
use crate::words::{NAME, clean};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// How the link of a deck is doing.
#[derive(Debug, Clone, PartialEq)]
pub enum Doing {
    Opening,
    /// The app isn't running.
    Absent,
    /// The app doesn't trust us yet.
    Unknown,
    Ready,
    /// Why not, in a sentence.
    Wrong(String),
}

#[derive(Clone)]
pub struct Shown {
    pub doing: Doing,
    /// Counted from 0, and how many there are.
    pub page: Option<(u32, u32)>,
    pub titles: BTreeMap<u32, String>,
    /// The address of each.
    pub pictures: BTreeMap<u32, String>,
}

/// A title has a few short lines at most, whatever comes.
fn title(action: wire::Action) -> (u32, String) {
    let lines = action.title.lines().take(5);
    let lines: Vec<_> = lines.map(|l| clean(l, NAME).unwrap_or_default()).collect();
    (action.index, lines.join("\n").trim().to_string())
}

impl Shown {
    pub fn new(doing: Doing) -> Self {
        Self {
            doing,
            page: None,
            titles: BTreeMap::new(),
            pictures: BTreeMap::new(),
        }
    }

    /// What the app says of a page. The pictures stay: those of another page come by themselves, some of them before this.
    pub fn context(&mut self, context: wire::Context) {
        self.page = Some((context.current_page, context.total_pages));
        let titles = context.actions.into_iter().filter(|a| is_key(a.index));
        self.titles = titles.map(title).collect();
    }

    pub fn update(&mut self, update: wire::ContextUpdate) {
        let titles = update.replace.into_iter().filter(|a| is_key(a.index));
        self.titles.extend(titles.map(title));
        for key in update.remove {
            self.titles.remove(&key);
        }
    }

    /// Every place on the deck, also the empty ones, so that each stands where it does in the app. None while it isn't open.
    pub fn keys(&self, deck: &Deck) -> Value {
        if self.doing != Doing::Ready {
            return Value::Null;
        }
        let row = |key: u32| {
            let title = self.titles.get(&key).filter(|t| !t.is_empty());
            json!({ "id": key.to_string(), "title": title, "picture": self.pictures.get(&key) })
        };
        (0..deck.keys()).map(row).collect()
    }
}

/// Whether the largest deck has such a key.
pub fn is_key(key: u32) -> bool {
    key < LARGEST * LARGEST
}

/// The values of one deck, below its id: what each is called, and what kind it is. The keys are no single value.
pub const NAMES: [(&str, &str, Option<Kind>); 5] = [
    ("name", "name", Some(Kind::Text)),
    ("columns", "columns", Some(Kind::Number)),
    ("page", "page", Some(Kind::Number)),
    ("pages", "pages", Some(Kind::Number)),
    ("keys", "keys", None),
];
