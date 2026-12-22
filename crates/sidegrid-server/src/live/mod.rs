//! The live connections: who is there, and what each one listens to.
mod feed;
mod hearing;

pub use feed::Feed;
use hearing::Hearing;

use crate::displays::Caller;
use crate::http::Writing;
use crate::logic::told::Told;
use crate::stop::Stop;
use crate::store::{Hears, disk};
use crate::values::Values;
use crate::values::pattern::{Asked, Pattern};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::sync::{Notify, watch};

/// The most at a time. Each takes one of the places there are for connections.
pub const MOST: usize = 64;
/// The most of one display: a page that loads again overlaps with itself. One more, and the oldest ends.
const OF_ONE: usize = 3;

struct Page {
    asked: Arc<Asked>,
    /// The number of the last request that was taken.
    seq: u64,
    /// Told when it listens to something else, and when it has to end.
    new: Arc<Notify>,
    /// Who opened it, and as the how manieth.
    caller: Caller,
    number: u64,
    /// It is a display's, and shows what the coding agents ask.
    shows_asks: bool,
    ended: Option<Ended>,
}

/// Why a connection ends before the other side has enough.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// Its display was sent away, or has another key.
    SentAway,
    /// Its display has opened too many since.
    Replaced,
}

/// `moved` has the port where the server is, once it has gone to another one.
#[derive(Default)]
pub struct Connections {
    pages: Mutex<HashMap<String, Page>>,
    opened: AtomicU64,
    pub moved: watch::Sender<Option<u16>>,
}

/// Why a page doesn't listen to something else.
pub enum NotTaken {
    /// There is no such connection.
    Gone,
    /// A later request was taken already: its number.
    Late(u64),
}

impl Connections {
    fn all(&self) -> MutexGuard<'_, HashMap<String, Page>> {
        self.pages.lock().unwrap_or_else(PoisonError::into_inner)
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

    /// Has a page listen to these names instead of what it did. Only whoever opened the connection can.
    pub fn ask(
        &self,
        id: &str,
        caller: &Caller,
        seq: u64,
        patterns: Vec<Pattern>,
    ) -> Result<(), NotTaken> {
        let mut all = self.all();
        let page = all.get_mut(id).filter(|page| page.caller == *caller);
        let page = page.ok_or(NotTaken::Gone)?;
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

    /// Whether this one is there, and this caller's.
    pub fn is_of(&self, id: &str, caller: &Caller) -> bool {
        let all = self.all();
        let page = all.get(id);
        page.is_some_and(|page| page.caller == *caller && page.ended.is_none())
    }

    /// Ends those of the displays that `stays` doesn't know with their key.
    pub fn keep(&self, stays: impl Fn(&str, &str) -> bool) {
        for page in self.all().values_mut() {
            if let Caller::Display { id, key } = &page.caller
                && !stays(id, key)
            {
                page.ended = Some(Ended::SentAway);
                page.new.notify_one();
            }
        }
    }

    /// How many a display has open.
    pub fn of(&self, display: &str) -> usize {
        let all = self.all();
        let of_it = |p: &&Page| matches!(&p.caller, Caller::Display { id, .. } if id == display);
        all.values().filter(of_it).count()
    }

    /// Whether a page of this display is open that shows what the coding agents ask.
    pub fn shows_asks(&self, display: &str) -> bool {
        let all = self.all();
        all.values().any(|page| {
            let is_its = matches!(&page.caller, Caller::Display { id, .. } if id == display);
            is_its && page.shows_asks && page.ended.is_none()
        })
    }

    fn ended(&self, id: &str) -> Option<Ended> {
        self.all().get(id).and_then(|page| page.ended)
    }

    fn enter(
        &self,
        patterns: Vec<Pattern>,
        caller: Caller,
        shows_asks: bool,
    ) -> Option<(String, Arc<Notify>)> {
        let mut name = [0; 8];
        getrandom::fill(&mut name).ok()?;
        let (id, new) = (disk::hex(&name), Arc::new(Notify::new()));
        let mut all = self.all();
        if matches!(caller, Caller::Display { .. }) {
            let open = |p: &&mut Page| p.caller == caller && p.ended.is_none();
            let mut own: Vec<_> = all.values_mut().filter(open).collect();
            own.sort_by_key(|page| page.number);
            let more = (own.len() + 1).saturating_sub(OF_ONE);
            for page in own.into_iter().take(more) {
                page.ended = Some(Ended::Replaced);
                page.new.notify_one();
            }
        }
        if all.len() >= MOST {
            return None;
        }
        let page = Page {
            asked: Arc::new(patterns.into()),
            seq: 0,
            new: Arc::clone(&new),
            caller,
            shows_asks,
            number: self.opened.fetch_add(1, Ordering::Relaxed),
            ended: None,
        };
        all.insert(id.clone(), page);
        Some((id, new))
    }

    fn leave(&self, id: &str) {
        self.all().remove(id);
    }
}

/// A new connection that listens to these names. None when there are too many. `writing` is set while the other side takes nothing.
/// `told` is what the display it is for is told, and `shows_asks` that its page has a place for what the coding agents ask.
/// `files`: it is told of the files that change, which only the app is. It came by this port.
pub fn connect(
    values: &Arc<Values>,
    patterns: Vec<Pattern>,
    (caller, told): (Caller, Option<watch::Receiver<Arc<Told>>>),
    shows_asks: bool,
    files: Option<Hears>,
    line: (Arc<Writing>, u16),
    stop: Stop,
) -> Option<Feed> {
    let is_shut_in = caller != Caller::App;
    // What an agent asks is only for a display, and never for the app that looks at one.
    let shows_asks = shows_asks && matches!(caller, Caller::Display { .. });
    let asks = shows_asks.then(|| values.asks.hear());
    let (id, new) = values.connections.enter(patterns, caller, shows_asks)?;
    let told = told.map(|told| Hearing::new(told, is_shut_in, asks));
    let files = files.filter(|_| !is_shut_in);
    let hears = (told, files);
    Some(Feed::new(Arc::clone(values), id, new, hears, line, stop))
}
