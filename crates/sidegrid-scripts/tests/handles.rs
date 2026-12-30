//! Helpers that start and stop leave nothing open here. Alone in its file: it counts the handles of the whole program.
#![cfg(windows)]
use crate::common;

use common::helper;
use sidegrid_scripts::{Helper, Limits, Script, probe};
use std::time::{Duration, Instant};

#[test]
fn starts_and_stops_leave_no_handles() {
    let none: [&str; 0] = [];
    let other = |program: &str| Helper::new("handles", program, none).passing();
    // One that works, one that ends before it is ready, and one that is not there.
    let helpers = [
        (helper("handles", &[]), true),
        (other("C:\\Windows\\System32\\whoami.exe"), false),
        (other("C:\\not\\there.exe"), false),
    ];
    let round = || {
        for (helper, works) in &helpers {
            let loaded = Script::load("export const a = 1;", Limits::default(), helper);
            assert_eq!(loaded.is_ok(), *works, "{loaded:?}");
        }
    };
    // What the system opens once and keeps is open after a few.
    for _ in 0..3 {
        round();
    }
    std::thread::sleep(Duration::from_secs(1));
    let before = probe::handles();
    for _ in 0..30 {
        round();
    }
    // One lost at each start or each failure would be thirty at least.
    let after = settled(before + 5);
    assert!(after <= before + 5, "{before} handles became {after}");
}

/// The count of handles, once it is no more than `most` or has had its time to come down: a helper's two threads end by
/// themselves, a moment after it.
fn settled(most: u32) -> u32 {
    let started = Instant::now();
    let mut least = probe::handles();
    while least > most && started.elapsed() < Duration::from_secs(15) {
        std::thread::sleep(Duration::from_millis(5));
        least = least.min(probe::handles());
    }
    least
}
