//! The decks as the user has them, which are kept with the connection.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// What the connection's secret is called.
pub const KEY: &str = "pair-key";
/// Where it goes: only to the app on this PC.
pub const PLACE: &str = "ws://127.0.0.1";
/// Where the connection has its decks.
pub const DECKS: &str = "decks";
/// Where it has the decks that the user forgot or renamed: the source deletes only those in the app.
pub const FORGOTTEN: &str = "gone";
/// The most there can be, and the largest side: the app closes the link of a larger one.
pub const MOST: usize = 16;
pub const LARGEST: u32 = 8;
/// What the decks of the Sidegrid before this one are called. Those are never taken.
const BEFORE: &str = "ipstudio";

/// Whether a deck may be called this.
pub fn is_free(name: &str) -> bool {
    !name.trim().to_lowercase().starts_with(BEFORE)
}

/// Whether the app's deck of the one name is that of the other: it can't be renamed there, and nobody means two by this.
pub fn is_same(one: &str, other: &str) -> bool {
    one.trim().to_lowercase() == other.trim().to_lowercase()
}

/// Whether it is called as a new deck of ours is, `Sidegrid 2`.
pub fn is_numbered(name: &str) -> bool {
    let number = name.strip_prefix("Sidegrid ").unwrap_or_default();
    !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
}

/// A deck that the user forgot, or gave another name.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gone {
    /// What it was called.
    pub name: String,
    /// When, in milliseconds. Each is later than the one before it, so one that was read is known, also out of a backup.
    pub at: u64,
}

pub fn gone_of(fields: &Map<String, Value>) -> Vec<Gone> {
    let all = fields.get(FORGOTTEN).and_then(Value::as_array);
    let read = |gone: &Value| serde_json::from_value(gone.clone()).ok();
    all.into_iter().flatten().filter_map(read).collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Deck {
    pub id: String,
    pub name: String,
    pub columns: u32,
    pub rows: u32,
}

impl Deck {
    pub fn keys(&self) -> u32 {
        self.columns * self.rows
    }

    pub fn grid(&self) -> (u32, u32) {
        (self.columns, self.rows)
    }
}

/// The decks a connection has. What can't be one is left out: the file can have been changed by hand.
pub fn decks_of(fields: &Map<String, Value>) -> Vec<Deck> {
    let all = fields.get(DECKS).and_then(Value::as_array);
    let read = |deck: &Value| serde_json::from_value::<Deck>(deck.clone()).ok();
    let mut decks: Vec<Deck> = Vec::new();
    for mut deck in all.into_iter().flatten().filter_map(read) {
        let is_part = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
        let fits = !deck.id.is_empty() && deck.id.bytes().all(is_part) && is_free(&deck.name);
        let is_new = |d: &Deck| d.id != deck.id && !is_same(&d.name, &deck.name);
        if fits && decks.iter().all(is_new) && decks.len() < MOST {
            deck.columns = deck.columns.clamp(1, LARGEST);
            deck.rows = deck.rows.clamp(1, LARGEST);
            decks.push(deck);
        }
    }
    decks
}
