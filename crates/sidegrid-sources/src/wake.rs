//! The PC woke up. What was open before is dead, or soon found to be, and the waits after what failed meanwhile are long: nothing had a
//! network. So whoever waits begins again. Only the server hears of it from Windows, and says so here.
use crate::net::Net;
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// Windows can say it twice.
const ONCE: Duration = Duration::from_secs(5);

static WOKE: LazyLock<watch::Sender<u64>> = LazyLock::new(|| watch::channel(0).0);
static LAST: Mutex<Option<Instant>> = Mutex::new(None);

/// Says that the PC woke up.
pub fn came() {
    let now = Instant::now();
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if last.is_some_and(|last| now.duration_since(last) < ONCE) {
        return;
    }
    *last = Some(now);
    // First, so that whoever hears of it isn't told to wait.
    Net::woke_all();
    WOKE.send_modify(|count| *count += 1);
}

/// How often it did, for whoever looks now and then.
pub fn count() -> u64 {
    *WOKE.borrow()
}

/// For one who waits. It is made before the first wait, and also hears of what came between two.
pub struct Wakes(watch::Receiver<u64>);

impl Default for Wakes {
    fn default() -> Self {
        Self(WOKE.subscribe())
    }
}

impl Wakes {
    /// Comes back once the PC woke up. Whoever stops waiting for it misses nothing.
    pub async fn next(&mut self) {
        if self.0.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }

    /// The same, and [`Wakes::is_new`] still says so after it.
    pub async fn seen(&mut self) {
        self.next().await;
        self.0.mark_changed();
    }

    /// Whether it did since the last time.
    pub fn is_new(&mut self) -> bool {
        let is_new = self.0.has_changed().unwrap_or(false);
        self.0.mark_unchanged();
        is_new
    }

    /// Waits this long, or until then. Whether it woke up.
    pub async fn rest(&mut self, time: Duration) -> bool {
        tokio::select! {
            biased;
            () = self.next() => true,
            () = tokio::time::sleep(time) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_wait_ends_when_the_pc_wakes_also_when_that_was_a_moment_before() {
        let (woke, seen) = watch::channel(0);
        let mut wakes = Wakes(seen);
        let began = tokio::time::Instant::now();
        assert!(!wakes.rest(Duration::from_secs(300)).await);
        woke.send_modify(|count| *count += 1);
        assert!(wakes.rest(Duration::from_secs(300)).await);
        assert_eq!(began.elapsed(), Duration::from_secs(300));
        assert!(!wakes.is_new());
    }
}
