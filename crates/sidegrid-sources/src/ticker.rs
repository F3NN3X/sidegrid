//! The one way to make an interval in this crate. After a PC has slept, tokio's own makes up every tick that was missed, all at once;
//! this one lets the next tick come a whole period after the late one.
use std::time::Duration;
use tokio::time::{Interval, MissedTickBehavior, interval};

/// An interval whose first tick is at once, and that does not catch up.
pub fn every(period: Duration) -> Interval {
    let mut ticker = interval(period);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
    ticker
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_long_sleep_gives_one_tick_and_not_all_that_were_missed() {
        let mut ticker = every(Duration::from_secs(1));
        ticker.tick().await;
        tokio::time::sleep(Duration::from_secs(8 * 3600)).await;
        ticker.tick().await;
        // The next one is a whole period after, not at once.
        let before = tokio::time::Instant::now();
        ticker.tick().await;
        assert_eq!(before.elapsed(), Duration::from_secs(1));
    }
}
