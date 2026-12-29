//! The live connections: who is there, and what each one listens to.
mod feed;
mod hearing;
mod reading;
mod remote;

pub use feed::Feed;
use hearing::Hearing;
pub use reading::Reading;
pub use remote::{Heard, Remote};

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
use std::time::Duration;
use tokio::sync::{Notify, watch};
use tokio::time::Instant;

/// The most at a time. Each takes one of the places there are for connections.
pub const MOST: usize = 64;
/// The most of all remotes. They are counted apart, so they never take the place of a display.
pub const MOST_REMOTES: usize = 32;
/// The most of one display or remote: a page that loads again overlaps with itself. One more, and the oldest ends.
const OF_ONE: usize = 3;

/// So long after a page last asked for its names the microphone it named is still open. One that is seen asks again every 3 seconds.
const LEASE: Duration = Duration::from_secs(8);

struct Page {
    asked: Arc<Asked>,
    /// When it last asked, also for the same.
    heard: Instant,
    /// Whether it takes what is said to it, and what it may see now. None: it was only just let in, or it may see everything.
    writing: Option<Arc<Writing>>,
    told: Option<watch::Receiver<Arc<Told>>>,
    /// The number of the last request that was taken.
    seq: u64,
    /// Told when it listens to something else, and when it has to end.
    new: Arc<Notify>,
    /// Who opened it, and as the how manieth.
    caller: Caller,
    number: u64,
    /// It is on another device than this PC.
    is_far: bool,
    /// It came by https.
    is_secure: bool,
    /// It is a display's, and shows what the coding agents ask.
    shows_asks: bool,
    /// It is to load anew, and wasn't told yet.
    reloads: bool,
    /// The name it is to show, and wasn't told yet.
    named: Option<String>,
    /// Why something failed after its touch was answered, and wasn't told yet.
    failed: Option<String>,
    /// It is told what a remote is told, and only the values that a remote may read.
    for_remote: bool,
    /// Of a remote that may read no values any more: nothing is read for what it asked for.
    is_shut: bool,
    ended: Option<Ended>,
}

/// Why a connection ends before the other side has enough.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// Its display or remote was sent away, or has another key.
    SentAway,
    /// It has opened too many since.
    Replaced,
}

/// `moved` has the port where the server is, once it has gone to another one.
#[derive(Default)]
pub struct Connections {
    pages: Mutex<HashMap<String, Page>>,
    opened: AtomicU64,
    pub moved: watch::Sender<Option<u16>>,
    /// Told when a page of a display comes or goes.
    pub came: watch::Sender<()>,
    /// Told when any page asks for other names.
    pub asks: watch::Sender<()>,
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
    /// `for_remotes`: whether a remote may read a value. What else a remote asks for isn't read because of it.
    pub fn want(&self, pattern: &Pattern, for_remotes: impl Fn(&str) -> bool) -> bool {
        let all = self.all();
        all.values().any(|page| {
            if page.for_remote {
                return !page.is_shut && page.asked.names_one(pattern, &for_remotes);
            }
            page.asked.names_some(pattern)
        })
    }

    /// What each page asks for.
    pub fn asked(&self) -> Vec<Arc<Asked>> {
        let all = self.all();
        all.values()
            .filter(|page| !page.is_shut)
            .map(|page| Arc::clone(&page.asked))
            .collect()
    }

    /// What each page asks for that shows something, the oldest first. A remote shows nothing.
    pub fn shown(&self) -> Vec<Arc<Asked>> {
        let all = self.all();
        let mut pages: Vec<_> = all
            .values()
            .filter(|page| !page.for_remote && !page.is_shut)
            .collect();
        pages.sort_by_key(|page| page.number);
        pages.iter().map(|page| Arc::clone(&page.asked)).collect()
    }

    /// Whether a page is looked at that names this microphone itself. Its last word isn't enough: a tablet that sleeps says nothing more, and
    /// one whose card is gone may not ask for it any more.
    pub fn hears(&self, microphone: &str) -> bool {
        let may = |page: &Page| match (&page.caller, &page.told) {
            (Caller::App, _) => true,
            (Caller::Display { .. }, Some(told)) => told.borrow().may.value(microphone),
            _ => false,
        };
        self.all().values().any(|page| {
            let is_there = page.ended.is_none() && !page.for_remote && !page.is_shut;
            is_there
                && page.heard.elapsed() < LEASE
                && page.asked.names().any(|name| name == microphone)
                && page.writing.as_ref().is_some_and(|w| !w.is_stuck())
                && may(page)
        })
    }

    /// Has a page listen to these names instead of what it did. Only whoever opened the connection can. `seq`: the number of the request,
    /// or None when the last one that comes counts.
    pub fn ask(
        &self,
        id: &str,
        caller: &Caller,
        seq: Option<u64>,
        patterns: Vec<Pattern>,
    ) -> Result<(), NotTaken> {
        let mut all = self.all();
        let page = all.get_mut(id).filter(|page| page.caller == *caller);
        let page = page.ok_or(NotTaken::Gone)?;
        let seq = seq.unwrap_or(page.seq + 1);
        if seq <= page.seq {
            return Err(NotTaken::Late(page.seq));
        }
        page.seq = seq;
        page.heard = Instant::now();
        let asked = Asked::from(patterns);
        // A remote that asks again is told all of them once more.
        if *page.asked == asked && !page.for_remote {
            return Ok(());
        }
        page.asked = Arc::new(asked);
        page.new.notify_one();
        drop(all);
        self.asks.send_replace(());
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

    /// Ends those of whoever isn't let in any more.
    pub fn keep(&self, stays: impl Fn(&Caller) -> bool) {
        for page in self.all().values_mut() {
            if !stays(&page.caller) {
                page.ended = Some(Ended::SentAway);
                page.new.notify_one();
            }
        }
    }

    /// Has the remotes hear what they may from now on: those that may read values, by this, and the others.
    pub fn let_read(&self, reads: impl Fn(&Caller) -> bool) {
        for page in self.all().values_mut().filter(|page| page.for_remote) {
            let is_shut = !reads(&page.caller);
            if page.is_shut != is_shut {
                page.is_shut = is_shut;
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

    /// Whether a display is open, and this is so of all its pages.
    fn all_of(&self, display: &str, is: impl Fn(&Page) -> bool) -> bool {
        let all = self.all();
        let of_it = |p: &&Page| matches!(&p.caller, Caller::Display { id, .. } if id == display);
        let mut its = all.values().filter(of_it).peekable();
        its.peek().is_some() && its.all(is)
    }

    /// Whether a display is open, and only on other devices than this PC.
    pub fn is_far(&self, display: &str) -> bool {
        self.all_of(display, |page| page.is_far)
    }

    /// Whether a display is open, and only by https.
    pub fn is_secure(&self, display: &str) -> bool {
        self.all_of(display, |page| page.is_secure)
    }

    /// Whether a page of this display is open that shows what the coding agents ask.
    pub fn shows_asks(&self, display: &str) -> bool {
        let all = self.all();
        all.values().any(|page| {
            let is_its = matches!(&page.caller, Caller::Display { id, .. } if id == display);
            is_its && page.shows_asks && page.ended.is_none()
        })
    }

    /// Whether this remote, or this other PC that edits, is connected now.
    pub fn has_remote(&self, remote: &str) -> bool {
        let all = self.all();
        let mut callers = all.values().map(|page| &page.caller);
        callers.any(|caller| matches!(caller, Caller::Remote { id, .. } | Caller::Editor { id, .. } if id == remote))
    }

    /// Has the pages load anew that are open now, of one display or of all.
    pub fn reload(&self, display: Option<&str>) {
        for page in self.all().values_mut() {
            if let Caller::Display { id, .. } = &page.caller
                && display.is_none_or(|display| display == id)
            {
                page.reloads = true;
                page.new.notify_one();
            }
        }
    }

    /// Whether this one is to load anew. It is said once.
    fn reloads(&self, id: &str) -> bool {
        let mut all = self.all();
        let page = all.get_mut(id);
        page.is_some_and(|page| std::mem::take(&mut page.reloads))
    }

    /// Has the pages that are open now show the names of their displays, by their ids. Whether there is any.
    pub fn name(&self, names: &HashMap<&str, &str>) -> bool {
        let mut is_any = false;
        for page in self.all().values_mut() {
            if let Caller::Display { id, .. } = &page.caller
                && let Some(name) = names.get(id.as_str())
                && page.ended.is_none()
            {
                page.named = Some((*name).to_string());
                page.new.notify_one();
                is_any = true;
            }
        }
        is_any
    }

    /// The name that this one is to show. It is said once.
    fn named(&self, id: &str) -> Option<String> {
        self.all().get_mut(id).and_then(|page| page.named.take())
    }

    /// Has the pages of a display say that something failed.
    pub fn failed(&self, display: &str, say: &str) {
        for page in self.all().values_mut() {
            if matches!(&page.caller, Caller::Display { id, .. } if id == display) {
                let before = page.failed.take().map(|before| before + " ");
                page.failed = Some(before.unwrap_or_default() + say);
                page.new.notify_one();
            }
        }
    }

    /// What this one is to say of that. It is said once.
    fn has_failed(&self, id: &str) -> Option<String> {
        self.all().get_mut(id).and_then(|page| page.failed.take())
    }

    fn ended(&self, id: &str) -> Option<Ended> {
        self.all().get(id).and_then(|page| page.ended)
    }

    fn enter(
        &self,
        patterns: Vec<Pattern>,
        caller: Caller,
        shows_asks: bool,
        for_remote: bool,
    ) -> Option<(String, Arc<Notify>)> {
        let mut name = [0; 8];
        getrandom::fill(&mut name).ok()?;
        let (id, new) = (disk::hex(&name), Arc::new(Notify::new()));
        let mut all = self.all();
        if caller != Caller::App {
            let open = |p: &&mut Page| p.caller == caller && p.ended.is_none();
            let mut own: Vec<_> = all.values_mut().filter(open).collect();
            own.sort_by_key(|page| page.number);
            let more = (own.len() + 1).saturating_sub(OF_ONE);
            for page in own.into_iter().take(more) {
                page.ended = Some(Ended::Replaced);
                page.new.notify_one();
            }
        }
        let most = if for_remote { MOST_REMOTES } else { MOST };
        let of_its = |page: &&Page| page.for_remote == for_remote;
        if all.values().filter(of_its).count() >= most {
            return None;
        }
        let is_display = matches!(caller, Caller::Display { .. });
        let page = Page {
            asked: Arc::new(patterns.into()),
            heard: Instant::now(),
            writing: None,
            told: None,
            seq: 0,
            new: Arc::clone(&new),
            caller,
            is_far: false,
            is_secure: false,
            shows_asks,
            reloads: false,
            named: None,
            failed: None,
            for_remote,
            is_shut: false,
            number: self.opened.fetch_add(1, Ordering::Relaxed),
            ended: None,
        };
        all.insert(id.clone(), page);
        drop(all);
        self.asks.send_replace(());
        if is_display {
            self.came.send_replace(());
        }
        Some((id, new))
    }

    /// What says whether a page is still there and what it may see.
    fn follow(&self, id: &str, writing: &Arc<Writing>, told: Option<&watch::Receiver<Arc<Told>>>) {
        if let Some(page) = self.all().get_mut(id) {
            (page.writing, page.told) = (Some(Arc::clone(writing)), told.cloned());
        }
    }

    /// This one is on another device.
    fn set_far(&self, id: &str) {
        if let Some(page) = self.all().get_mut(id) {
            page.is_far = true;
        }
    }

    /// This one came by https.
    fn set_secure(&self, id: &str) {
        if let Some(page) = self.all().get_mut(id) {
            page.is_secure = true;
        }
    }

    fn leave(&self, id: &str) {
        let gone = self.all().remove(id);
        if gone.is_some_and(|page| matches!(page.caller, Caller::Display { .. })) {
            self.came.send_replace(());
        }
    }
}

/// A new connection that listens to these names. None when there are too many. `writing` is set while the other side takes nothing.
/// `told` is what the display it is for is told, and `shows_asks` that its page has a place for what the coding agents ask.
/// `files`: it is told of the files that change, which only the app is, and of its own kinds another PC that edits. That one is told the
/// values as a remote is. It came by this port.
pub fn connect(
    values: &Arc<Values>,
    patterns: Vec<Pattern>,
    (caller, told): (Caller, Option<watch::Receiver<Arc<Told>>>),
    shows_asks: bool,
    files: Option<Hears>,
    line: (Arc<Writing>, u16),
    stop: Stop,
) -> Option<Feed> {
    let is_editor = matches!(caller, Caller::Editor { .. });
    let is_shut_in = caller != Caller::App;
    // What an agent asks is only for a display, and never for the app that looks at one.
    let shows_asks = shows_asks && matches!(caller, Caller::Display { .. });
    let asks = shows_asks.then(|| values.asks.hear());
    let connections = &values.connections;
    let (id, new) = connections.enter(patterns, caller, shows_asks, is_editor)?;
    connections.follow(&id, &line.0, told.as_ref());
    let told = told.map(|told| Hearing::new(told, is_shut_in, asks));
    let files = files.filter(|_| !is_shut_in || is_editor);
    let hears = (told, files);
    let feed = Feed::new(Arc::clone(values), id, new, hears, line, stop);
    Some(if is_editor { feed.of_editor() } else { feed })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::about::About;
    use futures_util::FutureExt;
    use serde_json::json;

    /// A page that sleeps, that takes nothing, that was ended, or whose screen has no such card any more keeps no microphone open.
    #[tokio::test(start_paused = true)]
    async fn a_microphone_is_heard_only_as_long_as_a_page_goes_on_asking() {
        const MIC: &str = "audio.microphone.input-a";
        let seconds = |n| tokio::time::advance(Duration::from_secs(n));
        let names = || vec![Pattern::read(MIC).expect("a name")];
        let screen = |value: &str| {
            let card = json!({ "id": "a", "widget": "mine/one", "at": [0, 0, 1, 1], "values": { (value): {} } });
            let widget = json!({ "format": 1, "title": "One", "view": { "spectrum": value } });
            let root = std::env::temp_dir().join(format!("sidegrid-lease-{}", std::process::id()));
            let folder = root.join("mine/widgets/one");
            std::fs::create_dir_all(&folder).expect("a folder");
            std::fs::write(folder.join("widget.json"), widget.to_string()).expect("written");
            let doc =
                json!({ "theme": "sidegrid/classic", "pages": [{ "id": "one", "cards": [card] }] });
            let shown = sidegrid_formats::screen::shown(&root, doc);
            let _ = std::fs::remove_dir_all(&root);
            let may = Arc::new(crate::displays::may::May::of(
                &shown,
                &serde_json::Map::new(),
            ));
            Arc::new(Told {
                may,
                ..Told::default()
            })
        };
        let connections = Connections::default();
        let caller = Caller::Display {
            id: "desk".into(),
            key: "key".into(),
        };
        let (page, new) = connections
            .enter(names(), caller.clone(), false, false)
            .expect("room");
        assert!(!connections.hears(MIC), "nobody knows yet what it may see");
        let (told, hears) = watch::channel(screen(MIC));
        let writing = Arc::new(Writing::default());
        connections.follow(&page, &writing, Some(&hears));
        for _ in 0..5 {
            assert!(connections.hears(MIC));
            seconds(3).await;
            assert!(connections.ask(&page, &caller, None, names()).is_ok());
        }
        assert!(
            new.notified().now_or_never().is_none(),
            "the same names are no news"
        );
        seconds(7).await;
        assert!(connections.hears(MIC));
        seconds(1).await;
        assert!(!connections.hears(MIC), "it says nothing more");
        let again = || connections.ask(&page, &caller, None, names()).is_ok();
        assert!(again() && connections.hears(MIC));
        writing.set(true);
        assert!(!connections.hears(MIC));
        writing.set(false);
        told.send_replace(screen("audio.spectrum"));
        assert!(!connections.hears(MIC), "its card is gone");
        told.send_replace(screen(MIC));
        assert!(connections.hears(MIC) && !connections.hears("audio.microphone.input-b"));
        connections.keep(|_| false);
        assert!(!connections.hears(MIC));
    }

    #[test]
    fn a_remote_has_nothing_read_that_it_may_not_read() {
        let (connections, about) = (Connections::default(), About::default());
        let key = "key".to_string();
        let id = "deck".to_string();
        let caller = Caller::Remote { id, key };
        let (page, _) = connections
            .enter(Vec::new(), caller.clone(), false, true)
            .expect("room");
        let read = |name: &str| Pattern::read(name).expect("a pattern");
        let wants = |name: &str| connections.want(&read(name), |name| about.is_for_remotes(name));
        let asks = |names: &[&str]| {
            let names = names.iter().map(|name| read(name)).collect();
            assert!(connections.ask(&page, &caller, None, names).is_ok());
        };
        asks(&["calendar.next", "agents.claude.today", "chat"]);
        for name in ["calendar.next", "calendar.*", "agents.*", "chat", "*"] {
            assert!(!wants(name), "{name}");
        }
        asks(&["calendar.next", "ping.nas.ms"]);
        assert!(wants("ping.nas.ms") && wants("ping.nas.*") && wants("*"));
        assert!(!wants("calendar.next") && !wants("ping.box.*"));
    }
}
