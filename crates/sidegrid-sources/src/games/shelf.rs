//! What was read of one shop, and when it has to be read again.
use super::{Game, Places, Shop, epic, steam};
use serde_json::Value;
use std::time::{Duration, Instant};

/// How often Windows is asked for its packages, which takes longer.
const PACKAGES_EVERY: Duration = Duration::from_secs(60);
/// How often the pictures are looked at: there are more of them than of anything else.
const PICTURES_EVERY: Duration = Duration::from_secs(30);

pub struct Shelf {
    places: Places,
    shop: Shop,
    pub games: Vec<Game>,
    /// What the files were that it was read from.
    stamp: Option<u64>,
    read: Option<Instant>,
    /// The same of the pictures, and when they were looked at.
    pictures: u64,
    pub pictures_at: Option<Instant>,
}

fn is_due(at: Option<Instant>, every: Duration) -> bool {
    at.is_none_or(|at| at.elapsed() >= every)
}

impl Shelf {
    pub fn new(places: Places, shop: Shop) -> Self {
        Self {
            places,
            shop,
            games: Vec::new(),
            stamp: None,
            read: None,
            pictures: 0,
            pictures_at: None,
        }
    }

    /// Looks at the files, and reads the shop again when one of them is another.
    pub fn look(&mut self) -> Vec<Game> {
        let (now, is_other) = match (self.shop, &self.places.steam, &self.places.epic) {
            (Shop::Steam, Some(root), _) => {
                let now = Some(steam::stamped(root));
                let looks = is_due(self.pictures_at, PICTURES_EVERY);
                let others = looks && steam::pictured(root, &self.games) != self.pictures;
                if looks {
                    self.pictures_at = Some(Instant::now());
                }
                (now, now != self.stamp || others)
            }
            (Shop::Epic, _, Some(root)) => {
                let now = Some(epic::stamped(root));
                (now, now != self.stamp)
            }
            _ => (None, is_due(self.read, PACKAGES_EVERY)),
        };
        if is_other {
            self.games = self.places.games(self.shop, &Value::Null);
            (self.stamp, self.read) = (now, Some(Instant::now()));
            if let (Shop::Steam, Some(root)) = (self.shop, &self.places.steam) {
                self.pictures = steam::pictured(root, &self.games);
            }
        }
        self.games.clone()
    }
}
