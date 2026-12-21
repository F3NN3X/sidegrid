//! The clocks of the logic. The machines count on one that never goes back, never jumps and stands still while the PC sleeps; what is
//! told to a page is in the time of the PC's clock.
use super::LONGEST;
use crate::clock;
use crate::pc::local_time;
use std::time::{Duration, Instant};

/// The PC's clock is only looked at anew when it is this far from what it was, in milliseconds.
const JUMP: u64 = 2000;
/// The logic looks at least every [`LONGEST`]. When the last look is longer ago than this the PC slept, and that time is not counted.
const AWAKE: Duration = LONGEST.saturating_add(Duration::from_secs(5));

/// One moment.
#[derive(Clone, Copy)]
pub struct Time {
    pub at: Instant,
    /// Milliseconds since the logic began, on the clock of the machines.
    pub now: u64,
    /// Minutes since midnight, where this PC is.
    pub minute: u32,
    /// The same moment on the PC's clock.
    wall: u64,
}

impl Time {
    /// A moment of the machines as a time of the PC's clock.
    pub fn wall(&self, at: u64) -> u64 {
        self.wall.saturating_add(at).saturating_sub(self.now)
    }
}

pub struct Clock {
    /// When it began, as if the PC had never slept.
    began: Instant,
    /// The last look.
    last: Instant,
    /// What the PC's clock said when it began.
    wall: u64,
}

impl Clock {
    pub fn start() -> Self {
        Self::start_at(Instant::now(), clock::millis())
    }

    pub fn start_at(at: Instant, wall: u64) -> Self {
        Self {
            began: at,
            last: at,
            wall,
        }
    }

    pub fn time(&mut self) -> Time {
        self.time_at(Instant::now(), clock::millis(), local_time::minute())
    }

    /// The moment it is, by the steady clock, by the PC's, and by the hands of the one on the wall.
    pub fn time_at(&mut self, at: Instant, wall: u64, minute: u32) -> Time {
        let step = at.saturating_duration_since(self.last);
        if step > AWAKE {
            self.began += step;
        }
        self.last = at;
        let now = at.saturating_duration_since(self.began).as_millis() as u64;
        if wall.abs_diff(self.wall + now) > JUMP {
            self.wall = wall.saturating_sub(now);
        }
        Time {
            at,
            now,
            minute,
            wall: self.wall + now,
        }
    }
}
