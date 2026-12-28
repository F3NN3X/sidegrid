//! The virtual decks of the Stream Deck, which the connection has as a field: adding, changing and forgetting one. And the key they are
//! paired with, which is made here. Nobody types it, and nobody is told it.
use super::sealed::{For, Sealed};
use super::typed::Good;
use super::{Not, Saved, kinds, lock};
use crate::store::{Refused, disk};
use serde_json::{Value, json};
use sidegrid_sources::Secret;
use sidegrid_sources::deck::{DECKS, Deck, FORGOTTEN, Gone, KEY, LARGEST, MOST};
use sidegrid_sources::deck::{decks_of, gone_of, is_free, is_same};
use std::time::{SystemTime, UNIX_EPOCH};

const LONGEST: usize = 40;
/// So many decks that were forgotten are kept for the source, which hears of each within a moment.
const GONE: usize = 64;
/// A new deck is as large as the Stream Deck that most people have.
const GRID: (u32, u32) = (5, 3);

/// What a deck is to be. What isn't said stays.
#[derive(Default)]
pub struct Change {
    pub name: Option<String>,
    pub columns: Option<u32>,
    pub rows: Option<u32>,
}

fn no(say: &str) -> Not {
    Not::Typed(say.into())
}

pub(super) fn new_key() -> Result<Secret, Not> {
    let mut key = [0; 32];
    let made = getrandom::fill(&mut key);
    made.map_err(|_| no("A key can't be made now. Try it again."))?;
    Ok(Secret::new(disk::hex(&key)))
}

/// What was typed has no decks and no key in it. The decks stay, and so does the key, unless it doesn't open here: then there is a new one.
pub(super) fn keep_decks(own: &Value, sealed: &Sealed, good: &mut Good) -> Result<(), Not> {
    for name in [DECKS, FORGOTTEN] {
        if let Some(kept) = own["fields"].get(name) {
            good.fields.insert(name.into(), kept.clone());
        }
    }
    let text = |key: &str| own[key].as_str().unwrap_or_default();
    let origin = kinds::own(text("for")).and_then(|kind| kind.place(KEY, None));
    let origin = origin.unwrap_or_default();
    let is_for = For {
        belongs: text("for"),
        connection: text("id"),
        origin: &origin,
    };
    if sealed.open(is_for, KEY).is_none() {
        good.secrets.insert(KEY.into(), new_key()?);
    }
    Ok(())
}

/// The name as it is written, when a deck can have it beside these.
fn named(name: &str, others: &[&Deck]) -> Result<String, Not> {
    let name = name.trim();
    if name.is_empty() {
        return Err(no("Give the deck a name."));
    }
    if name.chars().count() > LONGEST || name.chars().any(char::is_control) {
        return Err(no("The name is too long."));
    }
    if !is_free(name) {
        return Err(no(
            "Name reserved by an earlier version of Sidegrid. Choose another.",
        ));
    }
    if others.iter().any(|d| is_same(&d.name, name)) {
        return Err(no("Deck name already in use. Choose another."));
    }
    Ok(name.to_string())
}

/// Those that were forgotten or got another name by this, after the ones before. Only these go in the app.
fn forgotten(mut gone: Vec<Gone>, before: &[Deck], decks: &[Deck]) -> Vec<Gone> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |now| now.as_millis() as u64);
    let at = gone
        .last()
        .map_or(now, |last| now.max(last.at.saturating_add(1)));
    let stays = |old: &Deck| {
        let mut decks = decks.iter();
        decks.any(|d| d.id == old.id && is_same(&d.name, &old.name))
    };
    let new = before.iter().filter(|old| !stays(old));
    gone.extend(new.map(|old| Gone {
        name: old.name.clone(),
        at,
    }));
    gone.split_off(gone.len().saturating_sub(GONE))
}

impl Change {
    /// Puts it in the deck with this id.
    fn put(self, decks: &mut [Deck], id: &str) -> Result<(), Not> {
        let sides = [self.columns, self.rows];
        if sides
            .iter()
            .flatten()
            .any(|side| !(1..=LARGEST).contains(side))
        {
            return Err(no("A deck has 1 to 8 keys on each side."));
        }
        let others: Vec<_> = decks.iter().filter(|d| d.id != id).collect();
        let name = self.name.map(|name| named(&name, &others)).transpose()?;
        let own = decks.iter_mut().find(|d| d.id == id);
        let own = own.ok_or(Not::Missing)?;
        own.name = name.unwrap_or_else(|| own.name.clone());
        own.columns = self.columns.unwrap_or(own.columns);
        own.rows = self.rows.unwrap_or(own.rows);
        Ok(())
    }
}

impl Saved {
    /// Adds a deck to the Stream Deck that is connected, and gives its id.
    pub fn add_deck(&self, change: Change) -> Result<String, Not> {
        self.decks(|decks| {
            if decks.len() >= MOST {
                return Err(no(&format!(
                    "Limit of {MOST} decks reached. Remove one before adding another."
                )));
            }
            let own = |n| (format!("sidegrid-{n}"), format!("Sidegrid {n}"));
            let is_new = |(id, name): &(String, String)| {
                let is_it = |d: &Deck| d.id == *id || is_same(&d.name, name);
                !decks.iter().any(is_it)
            };
            // Each deck there is takes two of them at most.
            let (id, name) = (1..).map(own).find(is_new).expect("one is free");
            let (columns, rows) = GRID;
            decks.push(Deck {
                id: id.clone(),
                name,
                columns,
                rows,
            });
            change.put(decks, &id)?;
            Ok(id)
        })
    }

    pub fn change_deck(&self, id: &str, change: Change) -> Result<(), Not> {
        self.decks(|decks| change.put(decks, id))
    }

    pub fn forget_deck(&self, id: &str) -> Result<(), Not> {
        self.decks(|decks| {
            let before = decks.len();
            decks.retain(|d| d.id != id);
            (decks.len() < before).then_some(()).ok_or(Not::Missing)
        })
    }

    /// Changes the decks, and has the source hear of it. The app is not asked again because of it.
    fn decks<T>(&self, work: impl FnOnce(&mut Vec<Deck>) -> Result<T, Not>) -> Result<T, Not> {
        let mut read = lock(&self.files);
        let all = self.stored()?;
        let has_decks = |c: &&Value| {
            let kind = c["for"].as_str().and_then(kinds::own);
            kind.is_some_and(|kind| kind.decks)
        };
        let own = all.iter().find(has_decks).ok_or(Not::Missing)?;
        let fields = own["fields"].as_object().cloned().unwrap_or_default();
        let before = decks_of(&fields);
        let mut decks = before.clone();
        let done = work(&mut decks)?;
        let gone = forgotten(gone_of(&fields), &before, &decks);
        let id = own["id"].as_str().unwrap_or_default();
        let change = |all: &mut Vec<Value>| {
            for own in all.iter_mut().filter(|c| c["id"] == id) {
                own["fields"][DECKS] = json!(decks);
                own["fields"][FORGOTTEN] = json!(gone);
            }
        };
        let written: Result<(), Refused> =
            self.write_quietly(&mut read, id, &self.keys()?, &change);
        written?;
        Ok(done)
    }
}
