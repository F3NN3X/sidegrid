//! The live connections: who is there, and what each one listens to.
mod feed;

pub use feed::Feed;

use crate::http::Writing;
use crate::stop::Stop;
use crate::store::disk;
use crate::values::Values;
use crate::values::pattern::{Asked, Pattern};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::sync::Notify;

/// The most at a time. Each takes one of the places there are for connections.
pub const MOST: usize = 64;

struct Page {
    asked: Arc<Asked>,
    /// The number of the last request that was taken.
    seq: u64,
    /// Told when it listens to something else.
    new: Arc<Notify>,
}

#[derive(Default)]
pub struct Connections(Mutex<HashMap<String, Page>>);

/// Why a page doesn't listen to something else.
pub enum NotTaken {
    /// There is no such connection.
    Gone,
    /// A later request was taken already: its number.
    Late(u64),
}

impl Connections {
    fn all(&self) -> MutexGuard<'_, HashMap<String, Page>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether any page asks for a name that fits. One that asks for all there are names none of them.
    pub fn want(&self, pattern: &Pattern) -> bool {
        let all = self.all();
        all.values().any(|page| page.asked.names_some(pattern))
    }

    /// What each page asks for.
    pub fn asked(&self) -> Vec<Arc<Asked>> {
        let all = self.all();
        all.values().map(|page| Arc::clone(&page.asked)).collect()
    }

    /// Has a page listen to these names instead of what it did.
    pub fn ask(&self, id: &str, seq: u64, patterns: Vec<Pattern>) -> Result<(), NotTaken> {
        let mut all = self.all();
        let page = all.get_mut(id).ok_or(NotTaken::Gone)?;
        if seq <= page.seq {
            return Err(NotTaken::Late(page.seq));
        }
        page.seq = seq;
        page.asked = Arc::new(patterns.into());
        page.new.notify_one();
        Ok(())
    }

    fn asked_by(&self, id: &str) -> Arc<Asked> {
        let page = self.all().get(id).map(|page| Arc::clone(&page.asked));
        page.unwrap_or_default()
    }

    fn enter(&self, patterns: Vec<Pattern>) -> Option<(String, Arc<Notify>)> {
        let mut name = [0; 8];
        getrandom::fill(&mut name).ok()?;
        let (id, new) = (disk::hex(&name), Arc::new(Notify::new()));
        let mut all = self.all();
        if all.len() >= MOST {
            return None;
        }
        let page = Page {
            asked: Arc::new(patterns.into()),
            seq: 0,
            new: Arc::clone(&new),
        };
        all.insert(id.clone(), page);
        Some((id, new))
    }

    fn leave(&self, id: &str) {
        self.all().remove(id);
    }
}

/// A new connection that listens to these names. None when there are too many. `writing` is set while the other side takes nothing.
pub fn connect(
    values: &Arc<Values>,
    patterns: Vec<Pattern>,
    writing: Arc<Writing>,
    stop: Stop,
) -> Option<Feed> {
    let (id, new) = values.connections.enter(patterns)?;
    Some(Feed::new(Arc::clone(values), id, new, writing, stop))
}
