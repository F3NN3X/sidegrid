//! The sign-in that somebody is at: one at a time, and for five minutes. It says what the user has to do, and takes only the answer that is
//! to it.
use crate::displays::keys;
use sidegrid_formats::types::WireSignIn;
use sidegrid_sources::accounts::Ticket;
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub(super) const LASTS: Duration = Duration::from_secs(5 * 60);

pub(super) const LATE: &str = "The sign-in took too long. Try again.";
pub(super) const REPLACED: &str =
    "An additional sign-in cancelled this attempt. Continue with the latest one.";

/// The sign-in that somebody is at. No `Debug`: it holds what an answer is known by.
pub(super) struct Now {
    pub(super) number: u64,
    pub(super) id: String,
    pub(super) until: Instant,
    /// What the browser has to bring. None: it is asked for with a code, or it was brought already.
    pub(super) ticket: Option<Ticket>,
    /// What the user has to do. None: it isn't known yet, or it is done.
    pub(super) to_do: Option<WireSignIn>,
}

#[derive(Default)]
pub struct Flow {
    last: u64,
    pub(super) now: Option<Now>,
    /// Why the last one of a connection didn't work, and when.
    failed: HashMap<String, (Instant, String)>,
    /// How the last one went that a browser came back from, and when.
    pub(super) said: Option<(Instant, Result<(), String>)>,
}

/// How a connection's sign-in is doing.
#[derive(Clone, PartialEq)]
pub enum Doing {
    Waits,
    Failed {
        why: String,
        /// A moment ago.
        is_new: bool,
    },
}

impl Flow {
    pub(super) fn begin(&mut self, id: &str, lasts: Duration, ticket: Option<Ticket>) -> u64 {
        self.last += 1;
        if let Some(old) = self.now.take() {
            self.failed
                .insert(old.id, (Instant::now(), REPLACED.into()));
        }
        self.failed.remove(id);
        self.now = Some(Now {
            number: self.last,
            id: id.to_string(),
            until: Instant::now() + lasts,
            ticket,
            to_do: None,
        });
        self.last
    }

    pub(super) fn is_now(&self, number: u64) -> bool {
        self.now.as_ref().is_some_and(|now| now.number == number)
    }

    /// What the user has to do now for this connection, when it can still be done.
    pub fn to_do(&self, id: &str) -> Option<WireSignIn> {
        let now = self.now.as_ref().filter(|now| now.id == id);
        now.filter(|now| now.until > Instant::now())?.to_do.clone()
    }

    pub(super) fn fail(&mut self, number: u64, why: &str) {
        if let Some(now) = self.now.take_if(|now| now.number == number) {
            self.failed
                .insert(now.id, (Instant::now(), why.to_string()));
        }
    }

    /// Ends the sign-in of a connection that is another one by now, or gone.
    pub fn forget(&mut self, id: &str) {
        self.now.take_if(|now| now.id == id);
        self.failed.remove(id);
    }

    pub fn of(&mut self, id: &str) -> Option<Doing> {
        let late = self.now.as_ref();
        let late = late.filter(|now| now.until <= Instant::now() && now.ticket.is_some());
        if let Some(number) = late.map(|now| now.number) {
            self.fail(number, LATE);
        }
        if self.now.as_ref().is_some_and(|now| now.id == id) {
            return Some(Doing::Waits);
        }
        self.failed.get(id).map(|(at, why)| Doing::Failed {
            why: why.clone(),
            is_new: at.elapsed() < LASTS,
        })
    }

    /// The sign-in that this `state` was made for. It is good once.
    pub(super) fn take(&mut self, state: &str) -> Option<(u64, String, Ticket)> {
        let now = self.now.as_mut()?;
        let is_its = now.until > Instant::now()
            && now
                .ticket
                .as_ref()
                .is_some_and(|ticket| keys::same(state, &ticket.state));
        if !is_its {
            return None;
        }
        now.to_do = None;
        // The trade that comes now may take a while longer.
        Some((now.number, now.id.clone(), now.ticket.take()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticket() -> Option<Ticket> {
        Some(Ticket {
            back: String::new(),
            state: "right".into(),
            verifier: String::new(),
        })
    }

    #[test]
    fn only_the_state_of_the_one_that_is_on_is_taken_and_only_once() {
        let mut flow = Flow::default();
        let failed = |why: &str| {
            Some(Doing::Failed {
                why: why.into(),
                is_new: true,
            })
        };
        assert!(flow.take("").is_none());
        flow.begin("a", LASTS, ticket());
        assert!(flow.take("wrong").is_none() && flow.take("").is_none());
        assert!(
            flow.of("a") == Some(Doing::Waits),
            "a wrong one ends nothing"
        );
        assert!(flow.take("right").is_some());
        assert!(flow.take("right").is_none());
        // Too late.
        flow.begin("a", Duration::ZERO, ticket());
        assert!(flow.take("right").is_none());
        assert!(flow.of("a") == failed(LATE));
        // Another one is on.
        let old = flow.begin("a", LASTS, ticket());
        flow.begin("b", LASTS, None);
        assert!(!flow.is_now(old));
        assert!(flow.of("a") == failed(REPLACED));
        assert!(flow.take("right").is_none());
    }
}
