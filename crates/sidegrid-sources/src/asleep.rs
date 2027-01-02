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
/// Windows says each wake. Should one be missed, the PC counts as awake after this, so that what was let go of isn't gone for good. A PC that
/// really sleeps so long without stopping this program has its lights on again then, though nobody is there.
const LONGEST: Duration = Duration::from_secs(600);

/// One sleep, for one who holds something: the PC waits until this is dropped.
#[derive(Debug, Clone)]
pub(crate) struct Sleep {
    _holds: mpsc::Sender<()>,
    /// The PC waits no longer than this.
    pub until: Instant,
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
        // The other side goes at the wake.
        *now = Some((Instant::now(), watch::Sender::new(())));
        // An error: nobody holds anything.
        let _ = self.told.send(Sleep {
            _holds: holds,
            until: Instant::now() + last,
        });
        Some(wait)
    }

    /// Until when the sleep lasts at most, and what ends with it. None: the PC is awake.
    fn now(&self) -> Option<(Instant, watch::Receiver<()>)> {
        let now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        let (until, woke) = now
            .as_ref()
            .map(|(at, woke)| (*at + LONGEST, woke.subscribe()))?;
        (until > Instant::now()).then_some((until, woke))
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

/// Whether the PC sleeps, or is about to.
pub(crate) fn is_on() -> bool {
    nights().now().is_some()
}

/// Comes back once the PC is awake, at once when it is already.
pub(crate) async fn over() {
    if let Some((until, mut woke)) = nights().now() {
        let _ = tokio::time::timeout_at(until.into(), woke.changed()).await;
    }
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

        assert!(is_on());
        sleeps.next().await;
        ends();
        ends();
        assert!(!is_on());
        let over = tokio::time::timeout(Duration::from_secs(5), over());
        over.await.expect("it is over");
    }
}
