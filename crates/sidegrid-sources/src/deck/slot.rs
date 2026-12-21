//! The place of one deck: one link after another, for as long as there is something to do for it.
use super::Ask;
use super::desk::Desk;
use super::fingers::Fingers;
use super::session::{self, End};
use super::shown::Doing;
use std::time::Duration;
use tokio::sync::mpsc::Receiver;
use tokio::time::{Instant, sleep_until};

/// So many seconds. A test doesn't wait that long.
const fn seconds(seconds: u64) -> Duration {
    if cfg!(test) {
        Duration::from_millis(seconds * 20)
    } else {
        Duration::from_secs(seconds)
    }
}

/// The wait after a link that broke, the first time and at most.
const FIRST: Duration = seconds(1);
const LONGEST: Duration = seconds(30);
/// How often it is looked whether the app runs.
const ABSENT: Duration = seconds(5);

/// Gives its id back when there is nothing more to do.
pub async fn run(desk: &Desk<'_>, id: String, mut asks: Receiver<Ask>) -> String {
    let mut fingers = Fingers::default();
    let mut wait = FIRST;
    while desk.ids().contains(&id) {
        let mut want = desk.want.subscribe();
        let (doing, pause) = match session::run(desk, &id, &mut asks, &mut fingers).await {
            End::Other => {
                desk.doing(&id, Doing::Opening);
                continue;
            }
            End::Absent => (Doing::Absent, ABSENT),
            End::Refused => (Doing::Unknown, FIRST),
            End::Failed(why, was_open) => {
                let pause = if was_open { FIRST } else { wait };
                wait = (pause * 2).min(LONGEST);
                (Doing::Wrong(why), pause)
            }
        };
        desk.doing(&id, doing);
        let until = Instant::now() + pause;
        // What is asked now isn't done. Whoever wants something else, or presses Pair, doesn't wait.
        loop {
            tokio::select! {
                () = sleep_until(until) => break,
                _ = want.changed() => break,
                Some(_) = asks.recv() => {}
            }
        }
    }
    id
}
