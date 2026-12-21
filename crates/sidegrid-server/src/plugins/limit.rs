//! How much a service allows, held back here: never more than so many requests in so much time.
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

pub struct Limit {
    requests: usize,
    within: Duration,
    /// When the last ones were sent.
    sent: Mutex<VecDeque<Instant>>,
}

impl Limit {
    /// From plugin.json. None: there is no limit.
    pub fn read(limit: &Value) -> Option<Self> {
        let requests = limit["requests"].as_u64()?.max(1);
        let within = limit["seconds"].as_f64()?;
        Some(Self {
            requests: requests as usize,
            within: Duration::try_from_secs_f64(within).ok()?,
            sent: Mutex::default(),
        })
    }

    pub fn is(&self, other: &Self) -> bool {
        (self.requests, self.within) == (other.requests, other.within)
    }

    /// Counts one as sent now, or says how long there is no room for one.
    fn count(&self, now: Instant) -> Result<(), Duration> {
        let mut sent = self.sent.lock().unwrap_or_else(PoisonError::into_inner);
        while sent.front().is_some_and(|at| *at + self.within <= now) {
            sent.pop_front();
        }
        match sent.front().filter(|_| sent.len() >= self.requests) {
            Some(first) => Err(*first + self.within - now),
            None => {
                sent.push_back(now);
                Ok(())
            }
        }
    }

    /// Waits until there is room for one more. False when that takes longer than this.
    pub async fn turn(&self, longest: Duration) -> bool {
        let last = Instant::now() + longest;
        loop {
            match self.count(Instant::now()) {
                Ok(()) => return true,
                Err(wait) if Instant::now() + wait > last => return false,
                Err(wait) => tokio::time::sleep(wait).await,
            }
        }
    }
}

#[test]
fn no_more_go_out_than_the_service_allows() {
    let limit = Limit::read(&serde_json::json!({ "requests": 2, "seconds": 10 }));
    let limit = limit.expect("a limit");
    let start = Instant::now();
    let at = |seconds| start + Duration::from_secs(seconds);
    assert_eq!(limit.count(at(0)), Ok(()));
    assert_eq!(limit.count(at(4)), Ok(()));
    assert_eq!(limit.count(at(5)), Err(Duration::from_secs(5)));
    assert_eq!(limit.count(at(10)), Ok(()));
    assert_eq!(limit.count(at(11)), Err(Duration::from_secs(3)));
}
