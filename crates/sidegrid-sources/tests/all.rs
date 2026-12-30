//! All tests of this crate that see it from outside, as one program: each file as one of its own was linked again, and ran alone.
//! A new file is named here, or it isn't run (tools/check.mjs says so).
mod infopanel;
mod other_pcs;
mod running;
mod rust_panel;
mod sensor_api;

use std::time::Duration;

/// Waits until `done` is true, and fails the test when it takes too long.
async fn until(what: &str, done: impl Fn() -> bool) {
    for _ in 0..500 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("{what} did not happen in ten seconds");
}
