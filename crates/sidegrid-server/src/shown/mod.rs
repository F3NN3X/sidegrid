//! Which of the two shows a display on a monitor of this PC: Sidegrid in a window of its own, or Rust Panel in a panel. Each asks the other over a
//! pipe (`messages.md`), and one takes a display over from the other so that both never show it: the first is gone before the second comes.
//! For that the app says again and again which windows it has, and is told which have to stay away.
pub mod ours;
pub mod theirs;
pub mod words;

use crate::http::Shared;
use crate::log;
use crate::pc::shown_pipe::Pipes;
use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::{OwnedMutexGuard, watch};
use tokio::time::timeout;

/// What the app said counts for so long. It says it every two seconds.
const COUNTS: Duration = Duration::from_secs(8);
/// How long the app has to close a window.
const CLOSES: Duration = Duration::from_secs(10);

/// One of the app's windows, by its display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Open {
    pub display: String,
    /// It is on its monitor. One that isn't is hidden until it is known where it belongs.
    pub is_seen: bool,
}

#[derive(Default)]
struct Now {
    windows: Vec<Open>,
    at: Option<Instant>,
    /// How often the app has said it.
    count: u64,
    /// Which app said it last, and which time that was for it.
    last: Option<(u64, u64)>,
    away: HashSet<String>,
}

pub struct Shown {
    pub pipes: Option<Pipes>,
    now: Mutex<Now>,
    told: watch::Sender<()>,
    turn: Arc<tokio::sync::Mutex<()>>,
}

fn lock(now: &Mutex<Now>) -> MutexGuard<'_, Now> {
    now.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shown {
    pub fn new(pipes: Option<Pipes>) -> Self {
        Self {
            pipes,
            now: Mutex::default(),
            told: watch::Sender::new(()),
            turn: Arc::default(),
        }
    }

    /// The app has these windows, and no others. Which displays may have none now. What this app said before what is known already came late,
    /// and there can be a window since.
    pub fn tell(&self, app: u64, number: u64, windows: Vec<Open>) -> Vec<String> {
        let mut now = lock(&self.now);
        let is_late = now.last.is_some_and(|(a, last)| a == app && number <= last);
        if !is_late {
            now.windows = windows;
            now.at = Some(Instant::now());
            now.count += 1;
            now.last = Some((app, number));
        }
        let away = now.away.iter().cloned().collect();
        drop(now);
        self.told.send_replace(());
        away
    }

    /// Whether the app's window is on its monitor, as far as it said lately.
    fn is_seen(&self, display: &str) -> bool {
        let now = lock(&self.now);
        let is_fresh = now.at.is_some_and(|at| at.elapsed() < COUNTS);
        let mut windows = now.windows.iter();
        is_fresh && windows.any(|one| one.is_seen && one.display == display)
    }

    fn count(&self) -> u64 {
        lock(&self.now).count
    }

    /// Whether no window may open for it now.
    pub fn is_away(&self, display: &str) -> bool {
        lock(&self.now).away.contains(display)
    }

    /// From here on the app closes its window and gets no key for another one, until what comes back is dropped.
    fn keep_away(self: &Arc<Self>, display: &str) -> Away {
        let mut now = lock(&self.now);
        now.away.insert(display.to_string());
        Away {
            shown: Arc::clone(self),
            display: display.to_string(),
            since: now.count,
        }
    }

    /// Waits until this is so, and says whether it is.
    async fn until(&self, within: Duration, is_so: impl Fn(&Now) -> bool) -> bool {
        let mut told = self.told.subscribe();
        let is_so = async {
            while !is_so(&lock(&self.now)) {
                // It cannot fail: the sender is held here.
                let _ = told.changed().await;
            }
        };
        timeout(within, is_so).await.is_ok()
    }

    /// Whose turn it is to take a display over. None while another one is on its way: there is one at a time.
    fn turn(&self) -> Option<OwnedMutexGuard<()>> {
        Arc::clone(&self.turn).try_lock_owned().ok()
    }
}

/// A display whose window stays away as long as this is held.
struct Away {
    shown: Arc<Shown>,
    display: String,
    since: u64,
}

impl Away {
    /// Whether the app has closed it. Only what it said after it had to counts: it opens and closes them one after the other, so a window whose
    /// key it had before is in there.
    async fn is_closed(&self) -> bool {
        let is_gone = |now: &Now| {
            let mut windows = now.windows.iter();
            now.count > self.since && windows.all(|one| one.display != self.display)
        };
        self.shown.until(CLOSES, is_gone).await
    }
}

impl Drop for Away {
    fn drop(&mut self) {
        lock(&self.shown.now).away.remove(&self.display);
    }
}

/// Runs something that writes the displays, and has everyone told. Whether it is written.
async fn write<T: Send + 'static, E: std::fmt::Debug + Send + 'static>(
    shared: &Arc<Shared>,
    work: impl FnOnce(&Shared) -> Result<T, E> + Send + 'static,
) -> Option<T> {
    let own = Arc::clone(shared);
    let done = tokio::task::spawn_blocking(move || work(&own)).await.ok()?;
    let done = done.map_err(|why| log::say(&format!("a display isn't taken over: {why:?}")));
    // Whoever is told late has it all the same.
    let _ = shared.tell().await;
    done.ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_what_the_app_says_after_it_had_to_close_one_counts() {
        let shown = Arc::new(Shown::new(None));
        let open = || {
            let (display, is_seen) = ("desk".to_string(), true);
            vec![Open { display, is_seen }]
        };
        shown.tell(1, 2, open());
        let away = shown.keep_away("desk");
        // It was said before there was a window, and came late.
        assert_eq!(shown.tell(1, 1, Vec::new()), ["desk"]);
        assert!(shown.is_seen("desk"));
        shown.tell(1, 3, open());
        let soon = Duration::from_millis(10);
        assert!(timeout(soon, away.is_closed()).await.is_err());
        shown.tell(1, 4, Vec::new());
        assert!(away.is_closed().await);
        drop(away);
        assert!(!shown.is_away("desk"));
        // Another app counts from the beginning.
        shown.tell(2, 1, open());
        assert!(shown.is_seen("desk"));
    }
}
