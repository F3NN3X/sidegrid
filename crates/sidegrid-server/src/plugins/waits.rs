//! Who waits after a server said that it doesn't take the key. Some lock out whoever sends a wrong one a few times, and some say the same
//! of one path that a good key may not have. Which of the two it is, only a yes to something else that was sent with the key tells.
use super::one::lock;
use super::session::{DAY, Pause, QUIET, REFUSED};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Instant;

pub const KEY_REFUSED: &str = "Access denied. Check the key, then save: Sidegrid tries again at once. With the same one it waits, longer each time, so that the server doesn't lock you out.";
pub const PART_REFUSED: &str =
    "The server refuses some of the readings with this key. The others go on.";

/// What a connection that stays open is called here. No ask has a space in its name.
pub fn live(name: &str) -> String {
    format!("live {name}")
}

/// An ask, or a connection that stays open, that sends the key.
struct Sender {
    after: Option<String>,
    /// It got a yes, and no refusal since then.
    has_worked: bool,
    /// When it was refused the last time, until it gets a yes.
    refused: Option<Instant>,
    own: Pause,
}

#[derive(Default)]
struct Now {
    senders: BTreeMap<String, Sender>,
    has_commanded: bool,
    /// For all of them. It is there until one that was refused gets a yes, also when it is over.
    all: Option<Pause>,
    /// Since when nobody knows whether the key is right. None: something got a yes.
    doubt: Option<Instant>,
}

pub struct Waits(Mutex<Now>);

impl Now {
    /// Whether it is only done once one that was refused has worked.
    fn needs_refused(&self, sender: &Sender) -> bool {
        let mut after = sender.after.as_ref();
        // No longer than there are any, should they stand in a ring.
        for _ in 0..self.senders.len() {
            let Some(own) = after.and_then(|name| self.senders.get(name)) else {
                return false;
            };
            if own.refused.is_some() {
                return true;
            }
            after = own.after.as_ref();
        }
        false
    }

    fn has_worked(&self) -> bool {
        self.has_commanded || self.senders.values().any(|own| own.has_worked)
    }

    fn all_wait(&mut self, had_worked: bool) {
        let mut pause = match self.all.take() {
            Some(pause) if !had_worked || pause.first == QUIET => pause,
            _ if had_worked => Pause::new(QUIET, REFUSED),
            _ => Pause::new(REFUSED, DAY),
        };
        pause.begin();
        self.all = Some(pause);
        self.doubt = Some(Instant::now());
        // What worked before says nothing of the key any more.
        self.has_commanded &= !had_worked;
        for sender in self.senders.values_mut() {
            sender.own.until = None;
            sender.has_worked &= !had_worked;
        }
    }
}

impl Waits {
    /// `asks` and `lives`: those that send the key, by their names, as plugin.json has them.
    pub fn new<'a>(
        asks: impl Iterator<Item = (&'a String, &'a Value)>,
        lives: impl Iterator<Item = (&'a String, &'a Value)>,
    ) -> Self {
        let sender = |says: &Value| Sender {
            after: says["after"].as_str().map(str::to_string),
            has_worked: false,
            refused: None,
            own: Pause::new(REFUSED, DAY),
        };
        let asks = asks.map(|(name, says)| (name.clone(), sender(says)));
        let lives = lives.map(|(name, says)| (live(name), sender(says)));
        Self(Mutex::new(Now {
            senders: asks.chain(lives).collect(),
            doubt: Some(Instant::now()),
            ..Now::default()
        }))
    }

    /// Whether it sends the key.
    pub fn sends(&self, who: &str) -> bool {
        lock(&self.0).senders.contains_key(who)
    }

    /// Something that it sent with the key got a yes.
    pub fn worked(&self, who: &str) {
        let mut now = lock(&self.0);
        let Some(sender) = now.senders.get_mut(who) else {
            return;
        };
        sender.has_worked = true;
        let was_refused = sender.refused.take().is_some();
        if was_refused {
            sender.own = Pause::new(REFUSED, DAY);
            now.all = None;
        }
        now.doubt = None;
    }

    /// A command got a yes: somebody saw to it that the key is right.
    pub fn commanded(&self) {
        let mut now = lock(&self.0);
        // One that was refused while the key was known to be good keeps its wait.
        if now.doubt.is_some() {
            for sender in now.senders.values_mut() {
                sender.own.until = None;
            }
        }
        (now.has_commanded, now.all, now.doubt) = (true, None, None);
    }

    /// The server doesn't take the key from it.
    pub fn refused(&self, who: &str) {
        let mut now = lock(&self.0);
        let Some(sender) = now.senders.get_mut(who) else {
            return;
        };
        sender.refused = Some(Instant::now());
        if std::mem::take(&mut sender.has_worked) {
            return now.all_wait(true);
        }
        let senders = now.senders.values();
        let is_second = senders.filter(|own| own.refused.is_some()).count() > 1;
        // Nothing else can tell whether it is the key.
        let mut others = now.senders.values().filter(|own| own.refused.is_none());
        let is_last = others.all(|own| now.needs_refused(own));
        if !now.has_worked() && (is_second || is_last) {
            now.all_wait(false);
        } else if let Some(sender) = now.senders.get_mut(who) {
            sender.own.begin();
        }
    }

    /// Until when it sends nothing, also when that is past.
    pub fn until(&self, who: &str) -> Option<Instant> {
        let now = lock(&self.0);
        let own = now.senders.get(who)?.own.until;
        own.max(now.all.and_then(|all| all.until))
    }

    /// When it was refused. Of several that are due, the one goes first for which that is the longest ago, or never was: else one that a
    /// good key may not have would keep the others from saying that it is good.
    pub fn rank(&self, who: &str) -> Option<Instant> {
        lock(&self.0).senders.get(who)?.refused
    }

    /// While nobody knows whether the key is right they go one by one. Since when that is.
    pub fn doubt(&self) -> Option<Instant> {
        lock(&self.0).doubt
    }

    /// Whether all of them wait now.
    pub fn all_wait(&self) -> bool {
        lock(&self.0).all.is_some_and(|all| all.is_on())
    }

    /// What there is to say of one that was refused.
    pub fn plain(&self) -> &'static str {
        let now = lock(&self.0);
        match now.has_worked() && !now.all.is_some_and(|all| all.is_on()) {
            true => PART_REFUSED,
            false => KEY_REFUSED,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn of(asks: &Value, lives: &Value) -> Waits {
        let [asks, lives] = [asks, lives].map(|all| all.as_object().into_iter().flatten());
        Waits::new(asks, lives)
    }

    /// How long it waits still, in minutes.
    fn left(waits: &Waits, who: &str) -> u64 {
        let until = waits.until(who).map(|until| until - Instant::now());
        until.map_or(0, |left| left.as_secs().div_ceil(60))
    }

    #[test]
    fn a_path_that_is_closed_to_a_good_key_waits_alone() {
        let waits = of(&json!({ "admin": {}, "data": {} }), &json!({}));
        let left = |who| left(&waits, who);
        waits.refused("admin");
        assert_eq!((left("admin"), left("data")), (30, 0));
        waits.worked("data");
        waits.refused("admin");
        assert_eq!((left("admin"), left("data")), (60, 0));
        assert!(!waits.all_wait() && waits.plain() == PART_REFUSED);
        // Both were refused, and then one of them isn't: that says it of the key, and ends the wait of all.
        let waits = of(&json!({ "admin": {}, "data": {} }), &json!({}));
        waits.refused("admin");
        waits.refused("data");
        assert!(waits.all_wait() && waits.rank("admin") < waits.rank("data"));
        waits.worked("data");
        assert!(!waits.all_wait());
    }

    #[test]
    fn a_wrong_key_has_all_wait_and_longer_each_time() {
        let waits = of(&json!({ "a": {}, "b": {} }), &json!({ "c": {} }));
        waits.refused("a");
        let mut all = Vec::new();
        for who in ["live c", "b", "a", "b", "a", "b", "a"] {
            waits.refused(who);
            all.push(left(&waits, "a"));
            assert_eq!(all.last(), Some(&left(&waits, "live c")));
        }
        assert_eq!(all, [30, 60, 120, 240, 480, 960, 1440]);
        // What nobody refused ends nothing.
        let waits = of(&json!({ "a": {}, "b": {}, "c": {} }), &json!({}));
        waits.refused("a");
        waits.refused("b");
        waits.worked("c");
        assert!(waits.all_wait());
        waits.commanded();
        assert!(!waits.all_wait());
    }

    #[test]
    fn one_alone_is_the_key_and_so_is_one_that_the_others_need() {
        for asks in [
            json!({ "a": {} }),
            json!({ "a": {}, "b": { "after": "a" } }),
        ] {
            let waits = of(&asks, &json!({ "c": { "after": "a" } }));
            waits.refused("a");
            assert!(waits.all_wait(), "{asks}");
        }
    }

    #[test]
    fn a_command_says_nothing_of_the_key_once_that_is_refused() {
        let waits = of(&json!({ "a": {} }), &json!({}));
        waits.commanded();
        waits.worked("a");
        for minutes in [1, 2] {
            waits.refused("a");
            assert!(waits.all_wait() && waits.plain() == KEY_REFUSED);
            assert_eq!(left(&waits, "a"), minutes);
        }
    }

    #[test]
    fn a_command_frees_one_that_was_refused_while_nobody_knew_the_key() {
        let waits = of(&json!({ "a": {}, "b": {} }), &json!({}));
        waits.refused("a");
        assert_eq!(left(&waits, "a"), 30);
        waits.commanded();
        assert_eq!(left(&waits, "a"), 0);
        // Now the key is known to be good, so it is the path.
        waits.refused("a");
        waits.commanded();
        assert_eq!(left(&waits, "a"), 60);
    }

    #[test]
    fn a_key_that_worked_is_tried_again_soon() {
        let waits = of(&json!({ "a": {}, "b": {} }), &json!({}));
        waits.worked("a");
        waits.worked("b");
        let mut all = Vec::new();
        for who in ["a", "b", "a", "b", "a", "b", "a"] {
            waits.refused(who);
            all.push(left(&waits, "b"));
        }
        // The second time "a" is refused "b" had said no as well.
        assert_eq!(all, [1, 2, 4, 8, 16, 30, 30]);
    }
}
