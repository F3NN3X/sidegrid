//! Pairing: a new display or remote shows a code, somebody types it in the studio, and whoever waited gets a key. All of it is only
//! in memory, and all of it ends.
use super::keys;
use std::net::IpAddr;
use std::time::{Duration, Instant};

/// How long a code is good.
pub const LASTS: Duration = Duration::from_secs(600);
/// So many can wait at once, and so many of them from one address.
const MOST: usize = 500;
const FROM_ONE: usize = 3;
/// Letters that nobody takes for another one or for a digit.
const LETTERS: &[u8] = b"ACDEFGHJKMNPRTWXY";
const LENGTH: usize = 6;
/// After so many wrong codes the studio waits.
const WRONG: u32 = 10;
const PAUSE: Duration = Duration::from_secs(60);
/// Whoever was let in has at least this long to fetch the key.
const FETCH: Duration = Duration::from_secs(60);

/// What the one that waited gets, once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Given {
    /// `display` or `remote`.
    pub kind: &'static str,
    pub id: String,
    pub key: String,
}

struct Wait {
    code: String,
    /// The hash of what it waits with.
    secret: String,
    from: IpAddr,
    until: Instant,
    /// Somebody typed the code.
    taken: bool,
    given: Option<Given>,
}

#[derive(Default)]
pub struct Pairing {
    waits: Vec<Wait>,
    wrong: u32,
    paused: Option<Instant>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// Too many wait.
    Full,
    /// No such code waits, or not any more.
    Code,
    /// Too many codes were wrong.
    Paused,
    Failed,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Fetched {
    Waiting,
    Given(Given),
    /// The code ended, or the key was fetched already.
    Ended,
}

fn code() -> Option<String> {
    let mut code = String::new();
    while code.len() < LENGTH {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).ok()?;
        // Those above the last whole round are left out, so every letter is as likely.
        let whole = 256 - 256 % LETTERS.len();
        let fair = bytes.iter().map(|b| usize::from(*b)).filter(|b| *b < whole);
        let letters = fair.map(|b| char::from(LETTERS[b % LETTERS.len()]));
        code.extend(letters.take(LENGTH - code.len()));
    }
    Some(code)
}

/// The code as it was typed: in any case, with spaces or dashes in it.
fn typed(code: &str) -> String {
    let letters = code.chars().filter(char::is_ascii_alphabetic);
    letters.map(|c| c.to_ascii_uppercase()).collect()
}

impl Pairing {
    /// One that is being let in stays until it has its key: a display is never known by a key that nobody gets.
    fn clear(&mut self, now: Instant) {
        let is_let_in = |w: &Wait| w.taken && w.given.is_none();
        self.waits.retain(|w| w.until > now || is_let_in(w));
    }

    /// Whoever waits, waits at a port the server has left, and asks for another code where it is now.
    pub fn forget(&mut self) {
        self.waits.clear();
    }

    /// Somebody waits from now on. Gives the code to show, and what to wait with.
    pub fn ask(&mut self, now: Instant, from: IpAddr) -> Result<(String, String), Refused> {
        self.clear(now);
        let of_it = self.waits.iter().filter(|w| w.from == from).count();
        if self.waits.len() >= MOST || of_it >= FROM_ONE {
            return Err(Refused::Full);
        }
        let secret = keys::new().ok_or(Refused::Failed)?;
        let code = loop {
            let code = code().ok_or(Refused::Failed)?;
            if self.waits.iter().all(|w| w.code != code) {
                break code;
            }
        };
        self.waits.push(Wait {
            code: code.clone(),
            secret: keys::hash(&secret),
            from,
            until: now + LASTS,
            taken: false,
            given: None,
        });
        Ok((code, secret))
    }

    /// What there is for whoever waits with this.
    pub fn fetch(&mut self, now: Instant, secret: &str) -> Fetched {
        self.clear(now);
        let secret = keys::hash(secret);
        let mut found = None;
        for (at, wait) in self.waits.iter().enumerate() {
            if keys::same(&wait.secret, &secret) {
                found = Some(at);
            }
        }
        match found {
            None => Fetched::Ended,
            Some(at) if self.waits[at].given.is_none() => Fetched::Waiting,
            Some(at) => match self.waits.remove(at).given {
                Some(given) => Fetched::Given(given),
                None => Fetched::Ended,
            },
        }
    }

    /// Somebody typed a code. It is good once: gives the code as it is known here, for [`Pairing::give`] or [`Pairing::leave`].
    pub fn take(&mut self, now: Instant, code: &str) -> Result<String, Refused> {
        self.clear(now);
        if self.paused.is_some_and(|until| until > now) {
            return Err(Refused::Paused);
        }
        let code = typed(code);
        let found = self.waits.iter_mut().find(|w| !w.taken && w.code == code);
        let Some(wait) = found else {
            self.wrong += 1;
            if self.wrong >= WRONG {
                self.wrong = 0;
                self.paused = Some(now + PAUSE);
            }
            return Err(Refused::Code);
        };
        wait.taken = true;
        self.wrong = 0;
        Ok(code)
    }

    /// The key for whoever shows this code.
    pub fn give(&mut self, now: Instant, code: &str, given: Given) {
        if let Some(wait) = self.waits.iter_mut().find(|w| w.code == code) {
            wait.until = wait.until.max(now + FETCH);
            wait.given = Some(given);
        }
    }

    /// It could not be let in after all: the code is good again.
    pub fn leave(&mut self, code: &str) {
        if let Some(wait) = self.waits.iter_mut().find(|w| w.code == code) {
            wait.taken = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(n: u8) -> IpAddr {
        IpAddr::from([192, 168, 1, n])
    }

    fn given() -> Given {
        Given {
            kind: "display",
            id: "desk".into(),
            key: "k".into(),
        }
    }

    #[test]
    fn a_code_is_good_once_and_for_ten_minutes() {
        let (mut pairing, now) = (Pairing::default(), Instant::now());
        let (code, secret) = pairing.ask(now, address(1)).expect("room");
        assert_eq!(pairing.fetch(now, "another secret"), Fetched::Ended);
        assert_eq!(pairing.fetch(now, &secret), Fetched::Waiting);
        let typed = format!("{} {}", &code[..3], code[3..].to_lowercase());
        assert_eq!(pairing.take(now, &typed), Ok(code.clone()));
        assert_eq!(pairing.take(now, &code), Err(Refused::Code), "used twice");
        pairing.give(now, &code, given());
        assert_eq!(pairing.fetch(now, &secret), Fetched::Given(given()));
        assert_eq!(pairing.fetch(now, &secret), Fetched::Ended, "given once");

        let (code, secret) = pairing.ask(now, address(1)).expect("room");
        assert_eq!(pairing.take(now + LASTS, &code), Err(Refused::Code));
        assert_eq!(pairing.fetch(now + LASTS, &secret), Fetched::Ended);
    }

    #[test]
    fn a_code_that_ends_while_it_is_let_in_still_gets_its_key() {
        let (mut pairing, now) = (Pairing::default(), Instant::now());
        let (code, secret) = pairing.ask(now, address(1)).expect("room");
        let last = now + LASTS - Duration::from_millis(1);
        assert_eq!(pairing.take(last, &code), Ok(code.clone()));
        let after = now + LASTS * 2;
        assert_eq!(pairing.fetch(after, &secret), Fetched::Waiting);
        pairing.give(after, &code, given());
        assert_eq!(pairing.fetch(after, &secret), Fetched::Given(given()));

        let (code, secret) = pairing.ask(now, address(1)).expect("room");
        assert_eq!(pairing.take(last, &code), Ok(code.clone()));
        pairing.leave(&code);
        assert_eq!(pairing.fetch(after, &secret), Fetched::Ended, "neither");
    }

    #[test]
    fn only_so_many_wait_and_only_so_many_codes_are_tried() {
        let (mut pairing, now) = (Pairing::default(), Instant::now());
        for n in 0..MOST {
            assert!(pairing.ask(now, address((n / 3) as u8)).is_ok(), "{n}");
        }
        assert_eq!(pairing.ask(now, address(200)), Err(Refused::Full));
        let mut pairing = Pairing::default();
        for _ in 0..3 {
            assert!(pairing.ask(now, address(1)).is_ok());
        }
        assert_eq!(pairing.ask(now, address(1)), Err(Refused::Full));
        let (code, _) = pairing.ask(now, address(2)).expect("room");
        for _ in 0..10 {
            assert_eq!(pairing.take(now, "BBBBBB"), Err(Refused::Code));
        }
        assert_eq!(pairing.take(now, &code), Err(Refused::Paused));
        assert_eq!(pairing.take(now + PAUSE, &code), Ok(code));
    }
}
