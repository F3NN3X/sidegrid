//! When Codex is asked for its limits, and why there are none.
use sidegrid_agent::numbers::Limit;
use std::time::Duration;
use tokio::time::Instant;

/// How often it is asked at most, and the longest wait after failures.
const EVERY: Duration = Duration::from_secs(5 * 60);
const LONGEST: Duration = Duration::from_secs(60 * 60);
/// How soon it is looked again when there was nobody to ask.
const LOOK: Duration = Duration::from_secs(60);

/// Why there are no limits, in a sentence.
#[derive(Debug, PartialEq)]
pub enum Not {
    /// Nothing was asked: there is nobody to ask.
    Unasked(&'static str),
    /// It didn't work this time. What is known already stays.
    Now(String),
    /// What is known already can't be right any more.
    Never(&'static str),
    /// The same, and it is over as soon as the user has signed in: it is asked again soon, however often that was so.
    SignedOut(&'static str),
}

impl Not {
    /// Whether what is known already can't be right any more: of an answer that says so, and of an account that isn't signed in.
    pub fn is_over(&self) -> bool {
        matches!(self, Self::Never(_) | Self::SignedOut(_))
    }

    pub fn say(&self) -> &str {
        match self {
            Self::Unasked(say) | Self::Never(say) | Self::SignedOut(say) => say,
            Self::Now(say) => say,
        }
    }
}

/// When it can be asked again. It goes on while this is switched off, so switching it never has it asked more often.
#[derive(Default)]
pub struct Turn {
    not_before: Option<Instant>,
    failures: u32,
}

impl Turn {
    pub fn is_now(&self) -> bool {
        self.not_before.is_none_or(|at| at <= Instant::now())
    }

    /// It is asked now.
    pub fn begin(&mut self) {
        self.not_before = Some(Instant::now() + EVERY);
    }

    pub fn end(&mut self, said: &Result<Vec<Limit>, Not>) {
        let wait = match said {
            Ok(_) => {
                self.failures = 0;
                EVERY
            }
            Err(Not::Unasked(_)) => LOOK,
            Err(Not::SignedOut(_)) => EVERY,
            Err(_) => {
                self.failures = (self.failures + 1).min(8);
                (EVERY * 2u32.pow(self.failures)).min(LONGEST)
            }
        };
        self.not_before = Some(Instant::now() + wait);
    }
}

#[tokio::test(start_paused = true)]
async fn it_is_asked_less_often_after_a_failure() {
    let mut turn = Turn::default();
    let mut waits = |said: Result<Vec<Limit>, Not>| {
        turn.end(&said);
        turn.not_before.expect("set") - Instant::now()
    };
    let failed = || Err(Not::Now("no answer".into()));
    let signed_out = || Err(Not::SignedOut("not signed in"));
    assert_eq!(waits(Ok(Vec::new())), EVERY);
    assert_eq!(waits(failed()), EVERY * 2);
    assert_eq!(waits(failed()), EVERY * 4);
    assert_eq!(waits(signed_out()), EVERY);
    assert_eq!(waits(signed_out()), EVERY);
    assert_eq!((0..9).map(|_| waits(failed())).last(), Some(LONGEST));
    assert_eq!(waits(Ok(Vec::new())), EVERY);
}
