//! The one task that has all of the logic. It looks when a value changes that something reads, when one of the machines asked for it,
//! and when somebody did something. It never waits for the disk itself: what it reads and writes there goes on beside it.
use super::brain::{Act, Brain, No, decided_by, left_in, names_of};
use super::files::Files;
use super::history::{self, History};
use super::locks::{self, Locks};
use super::most::PROGRAMS;
use super::start::Start;
use super::time::Clock;
use super::{Alerts, Ask, Done, LONGEST, Logic, Parts, lock};
use crate::log;
use crate::stop::Stop;
use crate::store::Store;
use crate::values::Values;
use crate::values::known::Known;
use serde_json::Value;
use sidegrid_logic::alerts::Notice;
use std::collections::BTreeSet;
use std::future::pending;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{OwnedMutexGuard, mpsc, oneshot};
use tokio::task::{JoinHandle, spawn_blocking};
use tokio::time::sleep_until;

/// How often it is looked whether a file was changed by hand.
const FILES: Duration = Duration::from_secs(2);
/// Values that change are looked at this often at most.
const VALUES: Duration = Duration::from_millis(100);
/// Locks that could not be written are tried again after this long.
const LOCKS: Duration = Duration::from_secs(10);

/// Something that goes on where it can wait for the disk. One of a kind at a time.
pub(super) struct Beside<T> {
    work: Option<JoinHandle<T>>,
    /// When the last one was done.
    pub ended: Instant,
}

impl<T: Send + 'static> Beside<T> {
    pub fn new() -> Self {
        Self {
            work: None,
            ended: Instant::now(),
        }
    }

    pub fn is_free(&self) -> bool {
        self.work.is_none()
    }

    pub fn begin(&mut self, work: impl FnOnce() -> T + Send + 'static) {
        self.work = Some(spawn_blocking(work));
    }

    /// When it is done: what came of it, and None when it broke. While there is nothing, for ever.
    pub async fn done(&mut self) -> Option<T> {
        let Some(work) = &mut self.work else {
            return pending().await;
        };
        let done = work.await.ok();
        self.work = None;
        self.ended = Instant::now();
        done
    }
}

/// Waits until then; without a time, for ever.
async fn at(time: Option<Instant>) {
    match time {
        Some(time) => sleep_until(time.into()).await,
        None => pending().await,
    }
}

/// What waits until the files are read again.
#[derive(Default)]
struct Wish {
    /// Something was saved, so all of it is read.
    saved: bool,
    done: Vec<oneshot::Sender<()>>,
    /// The screens that are read beside those the displays are given.
    needs: BTreeSet<String>,
    /// What needs a screen or a display that isn't known yet, in the order it was asked.
    acts: Vec<(Option<String>, Vec<Act>, Done)>,
}

/// What came of the file with the history.
enum Kept {
    Read(Option<Vec<Value>>),
    Written(bool),
}

pub struct Run {
    logic: Arc<Logic>,
    store: Arc<Store>,
    values: Arc<Values>,
    files: Files,
    reading: Beside<Files>,
    /// What the read that goes on is for, and what the next one is.
    read_for: Wish,
    wish: Option<Wish>,
    brain: Brain,
    clock: Clock,
    /// Until the sources have said something.
    start: Option<Start>,
    known: Known,
    keeping: Beside<Kept>,
    /// The locks as they were written last, or are being written. None when that failed.
    locked: Option<Locks>,
    locking: Beside<bool>,
    /// When one of the machines wants to look.
    next: Option<Instant>,
    /// The values `alerts` and `alerts.history` are there.
    has_told: bool,
    asked: OwnedMutexGuard<mpsc::Receiver<Ask>>,
    notices: OwnedMutexGuard<mpsc::Receiver<sidegrid_sources::Notice>>,
}

impl Run {
    /// Reads everything and looks for the first time. None when one runs already, or when it broke.
    pub async fn begin(logic: Arc<Logic>, parts: Parts) -> Option<Self> {
        let asked = Arc::clone(&logic.asked).try_lock_owned().ok()?;
        let notices = Arc::clone(&parts.values.new_notices);
        let notices = notices.try_lock_owned().ok()?;
        let (store, values) = (Arc::clone(&parts.store), Arc::clone(&parts.values));
        let is_first = lock(&logic.history).is_none();
        let store_of_locks = Arc::clone(&store);
        let read = spawn_blocking(move || {
            let history = is_first.then(|| history::read(&parts.store));
            let mut files = Files::new(parts.store, parts.values, parts.displays);
            let locks = locks::read(&store_of_locks);
            files.look(&BTreeSet::new(), true);
            (files, history, locks)
        });
        let (files, history, locks) = read.await.ok()?;
        let mut clock = Clock::start();
        let time = clock.time();
        let mut brain = Brain::new(files.found.clone(), locks.clone(), time);
        {
            let mut kept = lock(&logic.history);
            match (kept.as_mut(), history) {
                (Some(kept), _) => brain.carried = kept.again(time),
                (None, found) => *kept = Some(History::new(found.flatten())),
            }
        }
        let mut run = Self {
            brain,
            clock,
            start: Some(Start::new(time.at)),
            known: Known::default(),
            keeping: Beside::new(),
            locked: Some(locks),
            locking: Beside::new(),
            store,
            files,
            reading: Beside::new(),
            read_for: Wish::default(),
            wish: None,
            next: None,
            has_told: false,
            asked,
            notices,
            logic,
            values,
        };
        run.logic.choose(run.files.choices());
        run.read_values();
        run.look();
        Some(run)
    }

    /// Until the server is to stop.
    pub async fn until(mut self, stop: Stop) {
        let (mut slow, mut fast) = (self.values.slow.subscribe(), self.values.fast.subscribe());
        let mut looked = Instant::now();
        // Something can have changed since it began.
        let mut has_news = true;
        loop {
            let news = async {
                if has_news {
                    sleep_until((looked + VALUES).into()).await;
                } else {
                    // Their senders are held by the values, so neither ends.
                    tokio::select! {
                        _ = slow.changed() => {}
                        _ = fast.changed() => {}
                    }
                }
            };
            let (next, write) = (at(self.next), at(self.write_at()));
            let files = self.reading.ended + FILES;
            tokio::select! {
                biased;
                () = stop.wait() => break,
                () = next => self.look(),
                Some(ask) = self.asked.recv() => self.ask(ask),
                read = self.reading.done() => self.have_read(read),
                kept = self.keeping.done() => self.have_kept(kept),
                kept = self.locking.done() => self.have_locked(kept),
                Some(notice) = self.notices.recv() => {
                    let notice = Notice { app: notice.app, title: notice.title, text: notice.text };
                    let time = self.clock.time();
                    self.brain.notice(&notice, &self.known, time);
                    self.look();
                }
                () = news => {
                    if !has_news {
                        has_news = true;
                        continue;
                    }
                    has_news = false;
                    looked = Instant::now();
                    if self.known.look(&self.values) || self.start.is_some() {
                        self.look();
                    }
                }
                () = write => self.keep(),
                () = sleep_until(files.into()), if self.reading.is_free() => {
                    self.wish.get_or_insert_default();
                    self.read();
                    self.keep();
                }
            }
        }
        if !self.keeping.is_free() {
            let kept = self.keeping.done().await;
            self.have_kept(kept);
        }
        if !self.locking.is_free() {
            let kept = self.locking.done().await;
            self.have_locked(kept);
        }
        self.keep_locks(true);
        if !self.locking.is_free() {
            let _ = self.locking.done().await;
        }
    }

    /// Does something with the history.
    fn history<T>(&self, work: impl FnOnce(&mut History) -> T) -> Option<T> {
        lock(&self.logic.history).as_mut().map(work)
    }

    /// When the history is to be written. While something goes on with it, not yet.
    fn write_at(&self) -> Option<Instant> {
        let is_free = self.keeping.is_free();
        self.history(|h| h.write_at()).flatten().filter(|_| is_free)
    }

    fn ask(&mut self, ask: Ask) {
        match ask {
            Ask::Saved(done) => {
                let wish = self.wish.get_or_insert_default();
                wish.saved = true;
                wish.done.push(done);
                self.read();
            }
            Ask::Rules(screen, said) => {
                let time = self.clock.time();
                let _ = said.send(self.brain.rules(&screen, time));
            }
            Ask::Stands(said) => {
                let time = self.clock.time();
                let _ = said.send(self.brain.stands(time));
            }
            Ask::Act(display, acts, done) => {
                let is_new = display.as_ref().is_some_and(|id| !self.brain.has(id));
                let is_there = |act: &Act| match act {
                    Act::Screen(Some(screen)) => self.files.found.screens.contains_key(screen),
                    _ => true,
                };
                let all_there = !is_new && acts.iter().all(is_there);
                if all_there && !self.waits(display.as_deref()) {
                    let _ = done.send(self.act(display.as_deref(), &acts));
                    return;
                }
                let wish = self.wish.get_or_insert_default();
                // It can have been let in this very moment.
                wish.saved |= is_new;
                wish.acts.push((display, acts, done));
                self.read();
            }
        }
    }

    /// Whether something for this display waits for the files already: what is asked after that is done after it.
    fn waits(&self, display: Option<&str>) -> bool {
        let wishes = [Some(&self.read_for), self.wish.as_ref()];
        let mut acts = wishes.into_iter().flatten().flat_map(|wish| &wish.acts);
        acts.any(|(other, ..)| match (display, other.as_deref()) {
            (Some(display), Some(other)) => display == other,
            _ => true,
        })
    }

    fn act(&mut self, display: Option<&str>, acts: &[Act]) -> Result<(), No> {
        let time = self.clock.time();
        self.known.look(&self.values);
        let done = self.brain.act(display, acts, &self.known, time);
        self.look();
        done
    }

    /// Reads the files for what is wished for, when no read goes on.
    fn read(&mut self) {
        if !self.reading.is_free() {
            return;
        }
        let Some(mut wish) = self.wish.take() else {
            return;
        };
        wish.needs = self.brain.needs();
        for act in wish.acts.iter().flat_map(|(_, acts, _)| acts) {
            if let Act::Screen(Some(screen)) = act {
                wish.needs.insert(screen.clone());
            }
        }
        let (mut files, needs) = (self.files.clone(), wish.needs.clone());
        let saved = wish.saved;
        self.read_for = wish;
        self.reading.begin(move || {
            files.look(&needs, saved);
            files
        });
    }

    /// The files are read: looks at everything again when they are others, and then does what waited for them.
    fn have_read(&mut self, files: Option<Files>) {
        match files {
            Some(mut files) => {
                // One that somebody chose while they were read is still the one of before.
                for name in self.brain.needs().difference(&self.read_for.needs) {
                    if let Some(old) = self.files.found.screens.remove(name) {
                        files.found.screens.entry(name.clone()).or_insert(old);
                    }
                }
                self.files = files;
                self.logic.choose(self.files.choices());
            }
            None => log::say("the displays and their screens could not be read"),
        }
        self.known.call(&self.values);
        let found = self.files.found.clone();
        if !self.brain.is_from(&found) {
            // First what is known now of what they read, so none of it is taken for something that isn't there.
            self.read_values();
            self.known.look(&self.values);
            let time = self.clock.time();
            self.brain.set(found, &self.known, time);
            self.look();
        }
        let wish = std::mem::take(&mut self.read_for);
        for (display, acts, done) in wish.acts {
            let _ = done.send(self.act(display.as_deref(), &acts));
        }
        for done in wish.done {
            let _ = done.send(());
        }
        self.read();
    }

    /// Has the values read that something here needs now. Whether those are others than before: then there is something to look at.
    fn read_values(&mut self) -> bool {
        let mut names = names_of(&self.files.found);
        if self.brain.asks_programs() && !names.iter().any(|name| name == PROGRAMS) {
            names.push(PROGRAMS.into());
        }
        self.known
            .read_with(names, &left_in(&self.files.found), &self.values)
    }

    fn look(&mut self) {
        let time = self.clock.time();
        let mut until = None;
        if let Some(start) = &mut self.start {
            // What has come in this very moment counts.
            self.known.look(&self.values);
            until = start.waits(
                &decided_by(&self.files.found),
                &self.known,
                &self.values,
                time.at,
            );
        }
        if until.is_none() {
            self.start = None;
        }
        self.brain.decides = self.start.is_none();
        let looked = self.brain.look(&self.known, time);
        let next = looked
            .next
            .map(|at| Duration::from_millis(at.saturating_sub(time.now)));
        let next = time.at + next.unwrap_or(LONGEST).min(LONGEST);
        self.next = Some(until.map_or(next, |until| next.min(until)));
        if self.read_values() {
            self.next = Some(time.at);
        }
        let rows = self.history(|history| {
            history.over(&looked.over, time);
            history.follow(self.brain.history(), time);
            history.rows()
        });
        let alerts = Alerts {
            open: self.brain.open(time),
            history: rows.unwrap_or_default(),
            muted: self.brain.muted(time),
        };
        self.keep_locks(false);
        let mut own = lock(&self.logic.alerts);
        let is_other = own.open != alerts.open
            || !Arc::ptr_eq(&own.history, &alerts.history)
            || !self.has_told;
        let is_counted = own.open.len() != alerts.open.len() || own.muted != alerts.muted;
        *own = alerts;
        drop(own);
        if is_counted {
            self.logic.changed.send_replace(());
        }
        self.logic.tell(looked.told);
        if is_other {
            self.has_told = true;
            let were = self.history(|history| history.shown());
            self.values
                .alerts(self.brain.rows(time), were.unwrap_or_default());
        }
    }

    /// Reads the history when that couldn't be done yet, or writes it when it is time to.
    fn keep(&mut self) {
        if !self.keeping.is_free() {
            return;
        }
        let store = Arc::clone(&self.store);
        if self.history(|h| h.is_unread()) == Some(true) {
            self.keeping
                .begin(move || Kept::Read(history::read(&store)));
        } else if let Some(file) = self.history(|h| h.due(Instant::now(), false)).flatten() {
            let write = move || Kept::Written(history::write(&store, &file));
            self.keeping.begin(write);
        }
    }

    /// Writes the locks when they are others, at once: whoever locked a page counts on it. `last`: there is no later.
    fn keep_locks(&mut self, last: bool) {
        let waits = self.locked.is_none() && self.locking.ended.elapsed() < LOCKS && !last;
        if !self.locking.is_free() || waits {
            return;
        }
        let locks = self.brain.locks();
        if self.locked.as_ref() == Some(&locks) {
            return;
        }
        self.locked = Some(locks.clone());
        let store = Arc::clone(&self.store);
        self.locking.begin(move || locks::write(&store, &locks));
    }

    fn have_locked(&mut self, kept: Option<bool>) {
        if kept != Some(true) {
            self.locked = None;
        }
        // They can be others by now.
        self.keep_locks(false);
    }

    fn have_kept(&mut self, kept: Option<Kept>) {
        match kept {
            Some(Kept::Read(found)) => _ = self.history(|h| h.take(found)),
            Some(Kept::Written(true)) => {}
            // It is written again. While nothing is read yet, that is what comes first.
            Some(Kept::Written(false)) | None => _ = self.history(|h| h.failed(Instant::now())),
        }
    }
}
