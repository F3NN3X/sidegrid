//! What a display's screen let it do before one of its own keys had it show another one. What follows that on the same key is on the
//! screen that was there when it was touched, so its commands are still done for a while. Nothing else of that screen is.
use super::lock;
use super::may::May;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// As long as all that can follow takes: seven more actions, for each of which a page waits ten seconds.
const LASTS: Duration = Duration::from_secs(70);

/// By the keys of the displays.
#[derive(Default)]
pub struct Before(Mutex<HashMap<String, (Arc<May>, Instant)>>);

impl Before {
    pub fn leave(&self, key: &str, may: Arc<May>) {
        let mut all = lock(&self.0);
        all.retain(|_, (_, at)| at.elapsed() < LASTS);
        all.insert(key.to_string(), (may, Instant::now()));
    }

    /// Something was saved, and that can be that one of them may do less now.
    pub fn forget(&self) {
        lock(&self.0).clear();
    }

    pub fn may(&self, key: &str) -> Option<Arc<May>> {
        let all = lock(&self.0);
        let found = all.get(key).filter(|(_, at)| at.elapsed() < LASTS);
        found.map(|(may, _)| Arc::clone(may))
    }
}
