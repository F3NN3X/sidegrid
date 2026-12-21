//! Which cover goes with the track. A player can name a track a moment before it swaps the cover, so the cover read right after
//! a change may still be the last track's: it is read again, a few times, until it is another one.
use std::hash::{DefaultHasher, Hash, Hasher};

/// How many times a track's cover is read before taking what the system gives.
const TRIES: u32 = 4;

/// What to do about the cover held.
#[derive(Debug, PartialEq)]
pub enum Change {
    Keep,
    Set(Vec<u8>),
    Clear,
}

#[derive(Default)]
pub struct Track {
    key: String,
    /// The same album as the track before: its cover stays until another comes.
    same_album: bool,
    album: String,
    /// The hash of the cover held when the track began: a cover that still hashes to it is probably the last track's.
    previous: Option<u64>,
    tries: u32,
    settled: bool,
}

pub fn hash(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

impl Track {
    /// Whether another read is due even with no event.
    pub fn pending(&self) -> bool {
        !self.key.is_empty() && !self.settled && self.tries < TRIES
    }

    /// `album` names the album with its player and artist, empty when the player names none: two tracks with no album are not the
    /// same album. `held` is the hash of the cover now held, and `fetch` reads the system's cover, only when a read is due.
    pub fn step(
        &mut self,
        key: &str,
        album: &str,
        held: Option<u64>,
        fetch: impl FnOnce() -> Option<Vec<u8>>,
    ) -> Change {
        let new_track = self.key != key;
        if new_track {
            *self = Self {
                key: key.to_string(),
                same_album: !album.is_empty() && self.album == album,
                album: album.to_string(),
                previous: held,
                tries: 0,
                settled: false,
            };
        }
        if self.settled || self.tries >= TRIES {
            return Change::Keep;
        }
        self.tries += 1;
        let spent = self.tries >= TRIES;
        match fetch() {
            Some(bytes) if self.previous != Some(hash(&bytes)) => {
                self.settled = true;
                Change::Set(bytes)
            }
            // Still the cover held, after the last read: it is this track's too.
            Some(bytes) if spent => {
                self.settled = true;
                if self.same_album {
                    Change::Keep
                } else {
                    Change::Set(bytes)
                }
            }
            // Another album never shows the last album's cover.
            _ if new_track && !self.same_album => Change::Clear,
            None if spent && self.same_album => {
                self.settled = true;
                Change::Clear
            }
            _ => Change::Keep,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_tracks_cover_is_never_kept_beside_another_albums_title() {
        let mut track = Track::default();
        let one = vec![1, 1];
        assert_eq!(
            track.step("a", "album a", None, || Some(one.clone())),
            Change::Set(one.clone())
        );
        let held = Some(hash(&one));
        // Another album, and the player has not swapped the cover yet: none at first, then the new one.
        assert_eq!(
            track.step("b", "album b", held, || Some(one.clone())),
            Change::Clear
        );
        assert!(track.pending());
        assert_eq!(
            track.step("b", "album b", held, || Some(vec![2])),
            Change::Set(vec![2])
        );
        assert!(!track.pending());
        // The same album keeps its cover while the new track's is not there.
        assert_eq!(
            track.step("c", "album b", Some(hash(&[2])), || None),
            Change::Keep
        );
    }
}
