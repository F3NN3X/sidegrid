//! The PC goes to sleep. What Sidegrid holds elsewhere is let go of first, as when it quits, and taken up again once the PC is awake. Only
//! the server hears of it from Windows, and says so here.
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{broadcast, watch};

/// Windows goes to sleep after about 2 seconds, whoever isn't done. What hasn't let go by then is given up, as at the end.
const LAST: Duration = Duration::from_secs(1);
/// Windows can say it twice.
const ONCE: Duration = Duration::from_secs(5);
/// Windows says each wake. Should one be missed, it is over after this. Time goes on while the PC sleeps, so then it is over at the wake.
const LONGEST: Duration = Duration::from_secs(600);

/// One sleep, for one who holds something. The PC waits until this is dropped, or until [`Sleep::over`] is waited for.
#[derive(Debug, Clone)]
pub(crate) struct Sleep {
    _holds: mpsc::Sender<()>,
    /// The PC waits no longer than this.
    pub until: Instant,
    /// The other side goes when the PC wakes.
    woke: watch::Receiver<()>,
}

impl Sleep {
    /// All is let go of. Comes back once the PC is awake, at once when it is already.
    pub async fn over(self) {
        let Self {
            _holds, mut woke, ..
        } = self;
        drop(_holds);
        let _ = tokio::time::timeout(LONGEST, woke.changed()).await;
    }
}

struct Nights {
    told: broadcast::Sender<Sleep>,
    /// When the last one began, as long as nobody said that it is over.
    now: Mutex<Option<(Instant, watch::Sender<()>)>>,
}

impl Nights {
    fn new() -> Self {
        Self {
            told: broadcast::channel(1).0,
            now: Mutex::new(None),
        }
    }

    /// What comes back is cut off when everybody has let go. None: it was said already.
    fn begins(&self, last: Duration) -> Option<Receiver<()>> {
        let mut now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        if now.as_ref().is_some_and(|(at, _)| at.elapsed() < ONCE) {
            return None;
        }
        let (holds, wait) = mpsc::channel();
        let (sender, woke) = watch::channel(());
        *now = Some((Instant::now(), sender));
        // An error: nobody holds anything.
        let _ = self.told.send(Sleep {
            _holds: holds,
            until: Instant::now() + last,
            woke,
        });
        Some(wait)
    }

    fn ends(&self) {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

#[cfg(not(test))]
fn nights() -> &'static Nights {
    static NIGHTS: std::sync::LazyLock<Nights> = std::sync::LazyLock::new(Nights::new);
    &NIGHTS
}

/// Each test has a thread of its own, and sends none of the others to sleep.
#[cfg(test)]
fn nights() -> &'static Nights {
    thread_local! {
        static NIGHTS: &'static Nights = Box::leak(Box::new(Nights::new()));
    }
    NIGHTS.with(|own| *own)
}

/// Says that the PC goes to sleep, and waits until all is let go of, or [`LAST`]. False: something was given up. Not to be called from a
/// task.
pub fn begins() -> bool {
    let wait = nights().begins(LAST);
    wait.is_none_or(|wait| wait.recv_timeout(LAST) != Err(RecvTimeoutError::Timeout))
}

/// Says that the PC is awake, also when nobody said that it went to sleep.
pub fn ends() {
    nights().ends();
}

/// For one who holds something. It is there only as long as that is: the PC waits for everybody who has one.
pub(crate) struct Sleeps(broadcast::Receiver<Sleep>);

impl Default for Sleeps {
    fn default() -> Self {
        Self(nights().told.subscribe())
    }
}

impl Sleeps {
    /// Comes back when the PC goes to sleep. Whoever stops waiting for it misses nothing.
    pub async fn next(&mut self) -> Sleep {
        loop {
            match self.0.recv().await {
                Ok(sleep) => return sleep,
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => std::future::pending().await,
            }
        }
    }
}

/// For the tests of who holds something: the PC goes to sleep, and everybody lets go in time.
#[cfg(test)]
pub(crate) async fn falls() {
    let last = Duration::from_secs(8);
    let wait = nights().begins(last).expect("it is awake");
    let wait = tokio::task::spawn_blocking(move || wait.recv_timeout(last));
    let went = wait.await.expect("it waits");
    assert_eq!(went, Err(RecvTimeoutError::Disconnected), "all is let go");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_pc_waits_for_who_holds_something_and_never_for_long() {
        // A wake that no sleep came before, and nobody who holds anything.
        ends();
        assert!(begins());
        ends();

        let mut sleeps = Sleeps::default();
        let began = Instant::now();
        assert!(!begins(), "it is given up");
        assert!(began.elapsed() < Duration::from_millis(1800));
        let began = Instant::now();
        assert!(begins(), "said twice, it is waited for once");
        assert!(began.elapsed() < Duration::from_millis(500));

        // Heard only after the wake, it doesn't wait for another one.
        ends();
        ends();
        let late = sleeps.next().await;
        let over = tokio::time::timeout(Duration::from_secs(5), late.over());
        over.await.expect("it is over");
    }
}
