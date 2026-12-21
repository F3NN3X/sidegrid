//! Which keys of a deck are held down, and by whom. A key goes up when the last finger leaves it, and also when nothing is heard of that
//! finger any more: its page is gone, or the network is.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use tokio::time::Instant;

#[derive(Default)]
pub struct Fingers {
    /// Until when each finger counts, by who has it.
    on: BTreeMap<u32, HashMap<String, Instant>>,
    /// Keys that were down when the link was lost: the app may not know that they went up.
    owed: BTreeSet<u32>,
}

impl Fingers {
    /// Whether the key goes down by this.
    pub fn down(&mut self, key: u32, by: &str, until: Instant) -> bool {
        let is_first = !self.on.contains_key(&key);
        let fingers = self.on.entry(key).or_default();
        fingers.insert(by.to_string(), until);
        is_first
    }

    /// It is still there. One that was let go meanwhile doesn't come back by this: that would press the key once more.
    pub fn still(&mut self, key: u32, by: &str, until: Instant) {
        if let Some(own) = self.on.get_mut(&key).and_then(|f| f.get_mut(by)) {
            *own = until;
        }
    }

    /// Whether the key goes up by this.
    pub fn up(&mut self, key: u32, by: &str) -> bool {
        self.leave(|k, own, _| k == key && own == by).contains(&key)
    }

    /// The keys that go up because this one is gone.
    pub fn gone(&mut self, by: &str) -> Vec<u32> {
        self.leave(|_, own, _| own == by)
    }

    /// The keys that go up because nothing was heard of their fingers.
    pub fn late(&mut self, now: Instant) -> Vec<u32> {
        self.leave(|_, _, until| until <= now)
    }

    /// When there is something late, if nothing is heard before.
    pub fn next(&self) -> Option<Instant> {
        self.on.values().flat_map(HashMap::values).min().copied()
    }

    pub fn is_down(&self, key: u32) -> bool {
        self.on.contains_key(&key)
    }

    /// Every key that has to go up, for good.
    pub fn lift(&mut self) -> Vec<u32> {
        self.lost();
        std::mem::take(&mut self.owed).into_iter().collect()
    }

    /// The link is gone, and the fingers count no more.
    pub fn lost(&mut self) {
        self.owed.extend(std::mem::take(&mut self.on).into_keys());
    }

    fn leave(&mut self, leaves: impl Fn(u32, &str, Instant) -> bool) -> Vec<u32> {
        let mut up = Vec::new();
        self.on.retain(|key, fingers| {
            fingers.retain(|by, until| !leaves(*key, by, *until));
            if fingers.is_empty() {
                up.push(*key);
            }
            !fingers.is_empty()
        });
        up
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_key_goes_up_with_the_last_finger_and_never_comes_down_by_itself() {
        let (now, second) = (Instant::now(), Duration::from_secs(1));
        let mut fingers = Fingers::default();
        assert!(fingers.down(3, "a", now + second));
        assert!(!fingers.down(3, "b", now + second * 5), "it is down");
        assert!(!fingers.up(3, "a") && fingers.is_down(3));
        assert_eq!(fingers.gone("b"), [3]);
        assert!(!fingers.up(3, "b"), "it went up already");

        fingers.down(4, "a", now + second);
        fingers.still(4, "a", now + second * 3);
        assert_eq!(fingers.next(), Some(now + second * 3));
        assert_eq!(fingers.late(now + second * 2), Vec::<u32>::new());
        assert_eq!(fingers.late(now + second * 3), [4]);
        fingers.still(4, "a", now + second * 9);
        assert!(!fingers.is_down(4));

        fingers.down(5, "a", now + second);
        fingers.lost();
        fingers.still(5, "a", now + second * 9);
        assert!(!fingers.is_down(5) && fingers.next().is_none());
        assert_eq!(fingers.lift(), [5]);
        assert!(fingers.lift().is_empty());
    }
}
