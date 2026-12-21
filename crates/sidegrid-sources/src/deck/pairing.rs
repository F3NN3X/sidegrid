//! Asking the Stream Deck app to trust us. It asks the user once for a key, so only one link asks at a time. After a yes the others ask
//! too, and the app knows the answer. Once the user has said no, or taken it back, nothing asks before Pair is pressed.
use std::sync::{Mutex, MutexGuard, PoisonError};
use tokio::sync::watch;

#[derive(Default)]
struct Now {
    /// Somebody wants it to be asked.
    wanted: bool,
    /// The deck whose link asks.
    asks: Option<String>,
    trusted: bool,
}

#[derive(Default)]
pub struct Pairing {
    now: Mutex<Now>,
    /// Goes up when a link that waits may ask by now.
    pub turn: watch::Sender<u64>,
}

impl Pairing {
    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn next(&self) {
        self.turn.send_modify(|n| *n += 1);
    }

    /// The user wants it: it was just connected, or Pair was pressed. Whoever is trusted has nothing to ask, now or later.
    pub fn want(&self) {
        let mut now = self.now();
        now.wanted = !now.trusted;
        drop(now);
        self.next();
    }

    /// There is another key, or none. Whatever the app said was of the last one.
    pub fn is_other(&self) {
        self.now().trusted = false;
    }

    /// The app knows us, without being asked.
    pub fn is_known(&self) {
        let mut now = self.now();
        now.trusted = true;
        now.wanted = false;
    }

    /// Whether the link of this deck may ask now. Then no other may.
    pub fn begin(&self, deck: &str) -> bool {
        let mut now = self.now();
        if now.asks.is_some() || !(now.wanted || now.trusted) {
            return false;
        }
        now.wanted = false;
        now.asks = Some(deck.to_string());
        true
    }

    /// The app wants to be asked. When it trusted us before, that was taken back, and this is true.
    pub fn is_unknown(&self) -> bool {
        let mut now = self.now();
        let was_trusted = std::mem::take(&mut now.trusted);
        now.wanted &= !was_trusted;
        was_trusted
    }

    pub fn answered(&self, trusted: bool) {
        let mut now = self.now();
        now.asks = None;
        now.trusted = trusted;
        drop(now);
        self.next();
    }

    /// The link of this deck is gone. When it was asking, another one may.
    pub fn gone(&self, deck: &str) {
        let mut now = self.now();
        if now.asks.as_deref() == Some(deck) {
            now.asks = None;
            now.wanted = true;
            drop(now);
            self.next();
        }
    }

    pub fn is_asking(&self) -> bool {
        self.now().asks.is_some()
    }
}
