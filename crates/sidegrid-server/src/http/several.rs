//! Several touchscreens that are read at once, to find out which of them is the one that somebody touches: only while the touch of a display
//! is set up, and only those that no other display has. The first finger on one of them says which it is, and all others are let go then.
use super::panel::{Line, Only, lock};
use sidegrid_touch::{Is, Mapping, Reader, State as Goes, Told, Touchscreens};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

/// So long after a touch that led to nothing all of them are read again.
const STAYS: Duration = Duration::from_secs(2);

/// One of them: where it is plugged in, and its numbers. Another one at that place isn't read.
#[derive(Clone, PartialEq)]
pub(super) struct One {
    pub port: String,
    pub usb: String,
}

struct Read {
    one: One,
    /// None: it was let go.
    reader: Option<Reader>,
    state: Option<Goes>,
    /// When what it says next was, by its own clock.
    at: Duration,
}

struct Race {
    all: Vec<Read>,
    first: Option<usize>,
    /// The fingers on the first one, and since when none is there.
    down: HashSet<u32>,
    since: Option<Instant>,
}

/// They are let go when this is dropped.
pub(super) struct Several(Arc<Mutex<Race>>);

impl Race {
    /// How it is with all of them: one that can be read is enough. None as long as that isn't known.
    fn state(&self) -> Option<Goes> {
        let states = || self.all.iter().map(|one| one.state.as_ref());
        if states().any(|state| state == Some(&Goes::Connected)) {
            return Some(Goes::Connected);
        }
        let known: Option<Vec<_>> = states().collect();
        let known = known?;
        let wrong = known.iter().find(|state| ***state != Goes::Missing);
        wrong.or(known.first()).map(|state| (*state).clone())
    }

    /// What is on the glass of the first one now.
    fn follow(&mut self, told: &Told) {
        match told {
            Told::State(_) => self.down.clear(),
            Told::At(_) => return,
            Told::Fingers(fingers) => {
                for finger in fingers {
                    match finger.is {
                        Is::Up => _ = self.down.remove(&finger.id),
                        _ => _ = self.down.insert(finger.id),
                    }
                }
            }
        }
        self.since = self.down.is_empty().then(Instant::now);
    }

    /// What this one said, as whoever hears the display is told of it.
    fn hear(&mut self, i: usize, told: Told) -> Vec<Told> {
        match (self.first, told) {
            (Some(first), told) => {
                if first != i {
                    return Vec::new();
                }
                self.follow(&told);
                vec![told]
            }
            (None, Told::State(state)) => {
                let before = self.state();
                self.all[i].state = Some(state);
                let now = self.state().filter(|now| before.as_ref() != Some(now));
                now.map(Told::State).into_iter().collect()
            }
            (None, Told::At(at)) => {
                self.all[i].at = at;
                Vec::new()
            }
            (None, told @ Told::Fingers(_)) => {
                self.first = Some(i);
                self.follow(&told);
                for (other, one) in self.all.iter_mut().enumerate() {
                    if other != i {
                        one.reader = None;
                    }
                }
                vec![Told::At(self.all[i].at), told]
            }
        }
    }
}

impl Several {
    /// `before`: the readers that these take the place of.
    pub fn start(
        screens: &Arc<dyn Touchscreens>,
        line: &Arc<Line>,
        turn: u64,
        all: &[One],
        before: &[Reader],
    ) -> std::io::Result<Self> {
        let read = |one: &One| Read {
            one: one.clone(),
            reader: None,
            state: None,
            at: Duration::ZERO,
        };
        let race = Arc::new(Mutex::new(Race {
            all: all.iter().map(read).collect(),
            first: None,
            down: HashSet::new(),
            since: None,
        }));
        let several = Self(Arc::clone(&race));
        for (i, one) in all.iter().enumerate() {
            let (own, line) = (Arc::downgrade(&race), Arc::clone(line));
            let is_alone = AtomicBool::new(false);
            let hear = move |told| hear(&own, &is_alone, i, told, |told| line.hear(turn, told));
            let only = Arc::new(Only::one(Arc::clone(screens), one.usb.clone()));
            let mapping = Mapping::default();
            let reader = Reader::start(only, one.port.clone(), mapping, before, hear)?;
            let mut race = lock(&race);
            // Another one can have been touched since it was started.
            if race.first.is_none_or(|first| first == i) {
                race.all[i].reader = Some(reader);
            }
        }
        Ok(several)
    }

    /// Whether this one may be open by it now.
    pub fn holds(&self, port: &str) -> bool {
        let race = lock(&self.0);
        race.all
            .iter()
            .any(|own| own.reader.is_some() && own.one.port == port)
    }

    /// Where the one is that was touched. None: none was yet.
    pub fn touched(&self) -> Option<String> {
        let race = lock(&self.0);
        Some(race.all[race.first?].one.port.clone())
    }

    /// Whether one was touched and nobody went on with it: a finger too many, or it wasn't meant.
    pub fn is_over(&self) -> bool {
        let race = lock(&self.0);
        let since = race.first.and(race.since);
        since.is_some_and(|since| since.elapsed() >= STAYS)
    }

    /// The reader of the one that was touched, for whoever goes on with it. All else ends.
    pub fn end(self) -> Option<(One, Reader)> {
        let mut race = lock(&self.0);
        let first = race.first?;
        let own = &mut race.all[first];
        Some((own.one.clone(), own.reader.take()?))
    }

    /// All that are still read.
    pub fn readers(self) -> Vec<Reader> {
        let mut race = lock(&self.0);
        let all = race.all.iter_mut();
        all.filter_map(|one| one.reader.take()).collect()
    }
}

/// `is_alone`: this one was touched, so it is told as it is, also when nobody asks any more which one it was.
fn hear(
    race: &Weak<Mutex<Race>>,
    is_alone: &AtomicBool,
    i: usize,
    told: Told,
    tell: impl Fn(Told),
) {
    let all = match race.upgrade() {
        Some(race) => {
            let mut race = lock(&race);
            let all = race.hear(i, told);
            is_alone.store(race.first == Some(i), Ordering::Relaxed);
            all
        }
        None if is_alone.load(Ordering::Relaxed) => vec![told],
        None => Vec::new(),
    };
    all.into_iter().for_each(tell);
}

#[cfg(test)]
mod tests {
    use super::*;
    use sidegrid_touch::Finger;

    #[test]
    fn the_first_finger_says_which_one_it_is_and_nothing_else_of_the_others_is_told() {
        let one = |port: &str| Read {
            one: One {
                port: port.into(),
                usb: "0000:0000".into(),
            },
            reader: None,
            state: None,
            at: Duration::ZERO,
        };
        let mut race = Race {
            all: vec![one("a"), one("b")],
            first: None,
            down: HashSet::new(),
            since: None,
        };
        let finger = |is| Finger {
            id: 1,
            is,
            x: 0.5,
            y: 0.5,
        };
        let (down, up) = (
            Told::Fingers(vec![finger(Is::Down)]),
            Told::Fingers(vec![finger(Is::Up)]),
        );
        let at = |ms| Told::At(Duration::from_millis(ms));
        assert_eq!(race.hear(0, Told::State(Goes::Missing)), []);
        // One that can be read is enough, and what is wrong with the other one says nothing then.
        let connected = Told::State(Goes::Connected);
        assert_eq!(race.hear(1, connected.clone()), [connected]);
        assert_eq!(race.hear(0, Told::State(Goes::Wrong("No.".into()))), []);
        assert_eq!(race.hear(0, at(9)), []);
        assert_eq!(race.hear(1, at(5)), []);
        assert_eq!(race.hear(1, down.clone()), [at(5), down.clone()]);
        assert!(race.since.is_none());
        assert_eq!(race.hear(0, at(10)), []);
        assert_eq!(race.hear(0, down), []);
        assert_eq!(race.hear(1, up.clone()), [up]);
        assert!(race.since.is_some());
    }
}
