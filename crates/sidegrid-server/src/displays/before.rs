//! What still follows on a key after it had its display show another screen. The screen that is there then doesn't name it, so it is kept
//! here from the one that was there: only those commands and screens, in their order, each once and only for a while.
use super::lock;
use sidegrid_formats::used::Next;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// As long as all that can follow takes: seven more actions, for each of which a page waits ten seconds.
const LASTS: Duration = Duration::from_secs(70);

/// What one key still does. Nobody says which key was touched, so there is one of these for each that shows this screen.
pub type Rest = Vec<Next>;

struct Left {
    rests: Vec<Rest>,
    at: Instant,
}

/// By the keys of the displays.
#[derive(Default)]
pub struct Before {
    /// How many times something was saved. What was read before the last of them can be more than the user lets it do now.
    saves: AtomicU64,
    left: Mutex<HashMap<String, Left>>,
}

impl Before {
    /// To be asked before what the screen does is read.
    pub fn saves(&self) -> u64 {
        self.saves.load(Ordering::SeqCst)
    }

    /// `saves`: as it was before `rests` were read.
    pub fn leave(&self, key: &str, rests: Vec<Rest>, saves: u64) {
        let mut all = lock(&self.left);
        all.retain(|_, left| left.at.elapsed() < LASTS);
        all.remove(key);
        // In the lock, so nothing is saved in between.
        if !rests.is_empty() && self.saves() == saves {
            let at = Instant::now();
            all.insert(key.to_string(), Left { rests, at });
        }
    }

    /// Something was saved.
    pub fn forget(&self) {
        let mut all = lock(&self.left);
        self.saves.fetch_add(1, Ordering::SeqCst);
        all.clear();
    }

    /// Takes the next one, when it is this, and comes back with what was left with it. The keys of which it isn't the next are none of
    /// those that were touched.
    pub fn take(&self, key: &str, is_it: impl Fn(&Next) -> bool) -> Option<Vec<Rest>> {
        let mut all = lock(&self.left);
        let left = all.get_mut(key).filter(|left| left.at.elapsed() < LASTS)?;
        let is_next = |rest: &Rest| rest.first().is_some_and(&is_it);
        let was: Vec<Rest> = left.rests.iter().filter(|r| is_next(r)).cloned().collect();
        if was.is_empty() {
            return None;
        }
        left.rests = was.iter().map(|rest| rest[1..].to_vec()).collect();
        Some(was)
    }

    /// It wasn't done but has to be confirmed first, so it is still the next.
    pub fn give_back(&self, key: &str, was: Vec<Rest>) {
        if let Some(left) = lock(&self.left).get_mut(key) {
            left.rests = was;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_read_before_something_was_saved_is_not_kept() {
        let before = Before::default();
        let rests = || vec![vec![Next::Screen("mine/a".into())]];
        let any = |_: &Next| true;
        let read = before.saves();
        // The user saves while the display is shown the other screen.
        before.forget();
        before.leave("key", rests(), read);
        assert!(before.take("key", any).is_none());
        before.leave("key", rests(), before.saves());
        assert!(before.take("key", any).is_some());
        assert!(before.take("key", any).is_none(), "each only once");
    }
}
