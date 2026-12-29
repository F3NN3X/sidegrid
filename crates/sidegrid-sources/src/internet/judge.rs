//! What a row of echoes says of one part of the way out, and which part is to blame. Pure.
use std::collections::VecDeque;

/// The echoes that the loss is of: two minutes of them.
const WINDOW: usize = 60;
/// Of fewer than these nothing is said of loss: one lost of three is no 33 %.
const ENOUGH: usize = 20;
/// The share from which data counts as lost, in percent.
const LOST: f64 = 5.0;
/// So many in a row without an answer, and it is gone.
const GONE: usize = 4;
/// The mean time is of the last ones.
const LAST: usize = 10;

/// How one part is doing. A later one is worse, but for the first two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum How {
    Waiting,
    /// It doesn't answer echoes, and what is behind it does. Or nobody knows where it is.
    Silent,
    Ok,
    Slow,
    Losing,
    Gone,
}

impl How {
    pub fn word(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Silent => "silent",
            Self::Ok => "ok",
            Self::Slow => "slow",
            Self::Losing => "losing",
            Self::Gone => "gone",
        }
    }

    fn is_trouble(self) -> bool {
        self > Self::Ok
    }
}

/// The last echoes to one part.
#[derive(Default)]
pub struct Echoes {
    all: VecDeque<Option<f64>>,
    /// It has answered since it is known.
    pub has_answered: bool,
}

impl Echoes {
    pub fn take(&mut self, ms: Option<f64>) {
        // What went unanswered before the first answer was asked in a way that it doesn't answer.
        if ms.is_some() && !std::mem::replace(&mut self.has_answered, true) {
            self.all.clear();
        }
        self.all.push_back(ms);
        while self.all.len() > WINDOW {
            self.all.pop_front();
        }
    }

    /// What was before says nothing of now.
    pub fn clear(&mut self) {
        self.all.clear();
    }

    pub fn missed(&self) -> usize {
        self.all.iter().rev().take_while(|ms| ms.is_none()).count()
    }

    pub fn ms(&self) -> Option<f64> {
        let last: Vec<f64> = self
            .all
            .iter()
            .rev()
            .take(LAST)
            .flatten()
            .copied()
            .collect();
        let is_there = self.missed() < GONE && !last.is_empty();
        is_there.then(|| last.iter().sum::<f64>() / last.len() as f64)
    }

    /// In percent. None: too few to say.
    pub fn lost(&self) -> Option<f64> {
        let lost = self.all.iter().filter(|ms| ms.is_none()).count();
        (self.all.len() >= ENOUGH).then(|| lost as f64 * 100.0 / self.all.len() as f64)
    }

    /// By itself, whatever the others say. `slow`: from so many ms.
    fn how(&self, slow: f64) -> How {
        if self.missed() >= GONE {
            return How::Gone;
        }
        let Some(ms) = self.ms() else {
            return How::Waiting;
        };
        if self.lost().is_some_and(|lost| lost >= LOST) {
            return How::Losing;
        }
        if ms >= slow { How::Slow } else { How::Ok }
    }
}

/// The router, the provider's first hop and the internet.
pub const PARTS: [&str; 3] = ["router", "provider", "internet"];
/// From so many ms each of them is slow.
const SLOW: [f64; 3] = [50.0, 100.0, 150.0];

/// How each is doing, with what is behind it taken into account: what comes back from behind it went through it, so it can't be worse.
/// A router that puts echoes last, or gives no answer to them, is in no trouble. None: it isn't known where it is.
pub fn judge(parts: [Option<&Echoes>; 3]) -> [How; 3] {
    let mut all = [How::Silent; 3];
    let mut behind: Option<How> = None;
    for at in (0..parts.len()).rev() {
        let Some(own) = parts[at] else { continue };
        let how = own.how(SLOW[at]);
        // One that never answered is blamed for nothing. The last one is what all of it is for.
        let is_unknown = how == How::Gone && !own.has_answered && at + 1 < parts.len();
        all[at] = match behind {
            _ if is_unknown => How::Silent,
            Some(behind) if behind >= How::Ok && how > behind => match how {
                How::Gone => How::Silent,
                _ => behind,
            },
            _ => how,
        };
        if all[at] >= How::Ok {
            behind = Some(all[at]);
        }
    }
    all
}

/// The word for where the trouble is: at the first part that has it, since all behind it is reached through it.
pub fn blame(all: [How; 3]) -> String {
    let Some(at) = all.iter().position(|how| how.is_trouble()) else {
        let is_known = all[2] == How::Ok;
        return if is_known { "ok" } else { "waiting" }.into();
    };
    // Nobody before it said that he is there.
    if all[at] == How::Gone && at > 0 && all[..at].iter().all(|how| *how != How::Ok) {
        return "unsure".into();
    }
    format!("{}-{}", PARTS[at], all[at].word())
}

/// The same for a PC on a VPN, where only the far end is known: whose fault it is can't be told.
pub fn through_vpn(internet: How) -> &'static str {
    match internet {
        How::Ok => "vpn-ok",
        How::Slow => "vpn-slow",
        How::Losing => "vpn-losing",
        How::Gone => "vpn-gone",
        How::Waiting | How::Silent => "waiting",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn echoes(all: &[Option<f64>]) -> Echoes {
        let mut echoes = Echoes::default();
        all.iter().for_each(|ms| echoes.take(*ms));
        echoes
    }

    fn of(all: [&Echoes; 3]) -> ([How; 3], String) {
        let how = judge(all.map(Some));
        (how, blame(how))
    }

    #[test]
    fn the_first_part_in_trouble_is_to_blame_and_one_that_answers_no_echo_isnt() {
        let good = echoes(&[Some(9.0); 30]);
        let silent = echoes(&[None; 30]);
        let gone = echoes(&[&[Some(9.0); 30][..], &[None; 5]].concat());
        let losing: Vec<_> = (0..60).map(|n| (n % 10 != 0).then_some(9.0)).collect();
        let losing = echoes(&losing);
        let slow = echoes(&[Some(400.0); 30]);
        let few = echoes(&[Some(9.0), None, Some(9.0)]);

        assert_eq!(of([&good; 3]).1, "ok");
        assert_eq!(of([&few; 3]).1, "ok", "two of three is no loss yet");
        // What is behind answers, so nothing is wrong with a part that doesn't, or not always, or late.
        for odd in [&silent, &gone, &losing, &slow] {
            let (how, word) = of([odd, odd, &good]);
            assert_eq!(word, "ok");
            assert!(!how.iter().any(|how| how.is_trouble()));
        }
        assert_eq!(of([&gone, &gone, &gone]).1, "router-gone");
        assert_eq!(of([&good, &gone, &gone]).1, "provider-gone");
        assert_eq!(of([&good, &silent, &gone]).1, "internet-gone");
        // A router that never answered can't be told from one that is gone.
        assert_eq!(of([&silent, &silent, &gone]).1, "unsure");
        // A line that this PC dials itself has no router.
        let dialed = |provider| blame(judge([None, Some(provider), Some(&gone)]));
        assert_eq!(
            (dialed(&good), dialed(&gone)),
            ("internet-gone".into(), "unsure".into())
        );
        assert_eq!(of([&losing, &losing, &losing]).1, "router-losing");
        assert_eq!(of([&good, &losing, &losing]).1, "provider-losing");
        assert_eq!(of([&good, &good, &slow]).1, "internet-slow");
        assert_eq!(blame(judge([None, None, Some(&good)])), "ok");
        assert_eq!(blame(judge([None; 3])), "waiting");
        assert_eq!(gone.ms(), None);
    }
}
