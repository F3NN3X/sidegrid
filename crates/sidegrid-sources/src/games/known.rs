//! Finding the one game that is to be started: what was shown of it says which file it was read from, and only that is read again.
use super::{Game, Origin, Places, Shop, epic, locked, steam, xbox};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

/// A whole shop is looked through for one game no more often than this.
const AGAIN: Duration = Duration::from_secs(10);
/// As long as `plain` makes the rest of an id.
const LONGEST_REST: usize = 100;
const MOST_NAMES: usize = 5_000;

/// Where the games of a shop were read from when they were last, by their ids.
type Read = (Instant, HashMap<String, Origin>);

#[derive(Default)]
pub struct Known {
    shops: Mutex<HashMap<&'static str, Read>>,
    /// What each was called when it was last here, also of those that are gone.
    names: Mutex<HashMap<String, String>>,
}

/// Of the games that are shown now.
pub fn shown() -> &'static Known {
    static SHOWN: LazyLock<Known> = LazyLock::new(Known::default);
    &SHOWN
}

impl Known {
    pub fn learn(&self, shop: Shop, games: &[Game]) {
        let mut names = locked(&self.names);
        for game in games {
            if names.len() < MOST_NAMES || names.contains_key(&game.id) {
                names.insert(game.id.clone(), game.name.clone());
            }
        }
        drop(names);
        let all = games.iter();
        let all = all.map(|game| (game.id.clone(), game.origin.clone()));
        locked(&self.shops).insert(shop.id(), (Instant::now(), all.collect()));
    }

    /// Where this one is, and whether its shop was looked through just now.
    fn of(&self, shop: Shop, id: &str) -> (Option<Origin>, bool) {
        let all = locked(&self.shops);
        let Some((at, all)) = all.get(shop.id()) else {
            return (None, false);
        };
        (all.get(id).cloned(), at.elapsed() < AGAIN)
    }
}

/// Whether this can be the id of a game: its shop, a dash, and small letters, digits and dashes.
pub fn is_id(id: &str) -> bool {
    let is_fine = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    id.split_once('-').is_some_and(|(shop, rest)| {
        Shop::ALL.into_iter().any(|own| own.id() == shop)
            && (1..=LONGEST_REST).contains(&rest.len())
            && rest.bytes().all(is_fine)
    })
}

/// What the game with this id was called when it was last here. No file is looked at.
pub fn name_of(id: &str, own: &Value) -> Option<String> {
    let mine = super::own(own).into_iter().find(|game| game.id == id);
    let mine = mine.map(|game| game.name);
    mine.or_else(|| locked(&shown().names).get(id).cloned())
}

/// The game with this id as it is on this PC at this moment, for whoever starts it. `own` is what the settings have of the user's. It
/// waits for the disk.
pub fn find(id: &str, own: &Value) -> Option<Game> {
    find_in(&Places::there(), id, own, shown())
}

pub fn find_in(places: &Places, id: &str, own: &Value, known: &Known) -> Option<Game> {
    let (shop, rest) = id.split_once('-')?;
    let shop = Shop::ALL.into_iter().find(|own| own.id() == shop)?;
    let is_it = |game: &Game| game.id == id;
    match shop {
        Shop::Steam => {
            let app = rest.parse().ok()?;
            steam::one(places.steam.as_deref()?, app).filter(is_it)
        }
        Shop::Own => places.games(shop, own).into_iter().find(is_it),
        Shop::Epic | Shop::Xbox => {
            let (origin, is_new) = known.of(shop, id);
            let read = match &origin {
                Some(Origin::File(path)) => epic::game(path),
                Some(Origin::Package(package)) => xbox::game(package),
                _ => None,
            };
            if let Some(game) = read.filter(is_it) {
                return Some(game);
            }
            // Nobody has looked since it came, or its shop has it in another place by now.
            if is_new {
                return None;
            }
            let all = places.games(shop, own);
            known.learn(shop, &all);
            all.into_iter().find(is_it)
        }
    }
}
