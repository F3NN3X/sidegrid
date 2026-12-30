//! Has the logic run again when it broke. The rest of the server goes on without it meanwhile: the displays keep what they show.
use crate::log;
use crate::stop::Stop;
use std::future::Future;
use std::time::Duration;
use tokio::time::{Instant, sleep};

const AGAIN: Duration = Duration::from_secs(1);
/// No more often than this in a minute.
const MOST: usize = 5;
const MINUTE: Duration = Duration::from_secs(60);
/// What the log says of it, with how it ended in the gap. The report knows the line by it.
pub const BEGINS_AGAIN: &str = "the logic of the displays *, and begins again: waits after a touch and what a remote set are forgotten";

/// Runs what `begin` makes in a task of its own, and has it make another one when that ends, until the server is to stop. It says
/// whether it could begin at all.
pub async fn keep<B>(stop: Stop, mut begin: impl FnMut() -> B)
where
    B: Future<Output = bool> + Send + 'static,
{
    let mut ends: Vec<Instant> = Vec::new();
    loop {
        // Also what comes before it runs: reading a file can break it too.
        let how = match tokio::spawn(begin()).await {
            Ok(true) => "ended",
            Ok(false) => "could not begin",
            Err(_) => "broke",
        };
        if stop.begun() {
            return;
        }
        // What it broke on can be what an alert said, so none of it is told here.
        log::say(&BEGINS_AGAIN.replace('*', how));
        let now = Instant::now();
        ends.retain(|end| now.duration_since(*end) < MINUTE);
        ends.push(now);
        let wait = if ends.len() > MOST {
            MINUTE.saturating_sub(now.duration_since(ends[0]))
        } else {
            AGAIN
        };
        tokio::select! {
            () = stop.wait() => return,
            () = sleep(wait) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test(start_paused = true)]
    async fn it_begins_again_but_not_all_the_time() {
        let (stop, runs) = (Stop::default(), Arc::new(AtomicUsize::new(0)));
        let counts = Arc::clone(&runs);
        let begin = || {
            counts.fetch_add(1, Ordering::SeqCst);
            async { panic!("it broke before it ran") }
        };
        let look = async {
            sleep(Duration::from_secs(30)).await;
            assert_eq!(runs.load(Ordering::SeqCst), 6, "once, and five times again");
            sleep(Duration::from_secs(40)).await;
            assert!(runs.load(Ordering::SeqCst) > 6, "it doesn't give up");
            stop.begin();
        };
        tokio::join!(keep(stop.clone(), begin), look);
    }
}
