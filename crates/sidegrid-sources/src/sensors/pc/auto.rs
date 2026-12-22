//! Which device is the one that is shown when nobody chose one, and what is remembered for that from one answer to the next.
use super::mean;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// How long a graphics card's load counts when two are asked which does the work.
const WORK: Duration = Duration::from_secs(60);
/// How long another network card has to lead before it is the one that is shown.
pub const LEAD: Duration = Duration::from_secs(10);
/// The same for a graphics card, and by how much of its load: two that take turns are not worth a jump.
pub const LONG_LEAD: Duration = Duration::from_secs(300);
pub const AHEAD: f64 = 20.0;
/// A graphics card that is not in the answer is waited for this long before another one is shown.
const GONE: Duration = Duration::from_secs(10);

/// What is kept from one answer to the next.
#[derive(Debug, Default)]
pub struct Memory {
    loads: HashMap<String, VecDeque<(Instant, f64)>>,
    pub net: Shown,
    pub gpu: Shown,
}

/// The device that is shown, and the one that may be next.
#[derive(Debug, Default)]
pub struct Shown {
    key: Option<String>,
    challenger: Option<(String, Instant)>,
    missing: Option<Instant>,
}

impl Shown {
    pub fn key(&self) -> Option<&str> {
        self.key.as_deref()
    }

    /// The one that is shown: the one that was, until another has led for `lead`.
    pub fn follow(&mut self, leader: &str, among: &[&str], now: Instant, lead: Duration) -> String {
        let keeps = self.key.as_deref().filter(|s| among.contains(s));
        let Some(shown) = keeps.map(str::to_string) else {
            return self.take(leader);
        };
        if shown == leader {
            self.challenger = None;
            return shown;
        }
        match &self.challenger {
            Some((id, since)) if id == leader && now.duration_since(*since) >= lead => {
                self.take(leader)
            }
            Some((id, _)) if id == leader => shown,
            _ => {
                self.challenger = Some((leader.to_string(), now));
                shown
            }
        }
    }

    pub fn take(&mut self, key: &str) -> String {
        self.challenger = None;
        self.key.insert(key.to_string()).clone()
    }

    /// Whether the one that was shown is not among these, and may still come back.
    pub fn is_awaited(&mut self, among: &[&str], now: Instant) -> bool {
        let is_there = self.key().is_none_or(|key| among.contains(&key));
        if is_there {
            self.missing = None;
            return false;
        }
        now.duration_since(*self.missing.get_or_insert(now)) < GONE
    }
}

impl Memory {
    /// Lets go of the loads of the cards that are not among these.
    pub fn only(&mut self, among: &[&str]) {
        self.loads.retain(|key, _| among.contains(&key.as_str()));
    }

    /// The mean load of a card over the last minute.
    pub fn work(&mut self, key: &str, load: Option<f64>, now: Instant) -> f64 {
        let seen = self.loads.entry(key.to_string()).or_default();
        if let Some(load) = load {
            seen.push_back((now, load));
        }
        while seen
            .front()
            .is_some_and(|(at, _)| now.duration_since(*at) > WORK)
        {
            seen.pop_front();
        }
        mean(&seen.iter().map(|(_, l)| *l).collect::<Vec<_>>()).unwrap_or(0.0)
    }
}
