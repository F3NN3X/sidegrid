//! Whether the data folder can be written to, found by trying.
use super::{Refused, disk};
use sidegrid_formats::types::WireDataState;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long an answer holds: anyone can ask, and nobody can make the disk work by asking.
const HOLDS: Duration = Duration::from_secs(10);

#[derive(Default)]
pub struct Health(Mutex<Option<(Instant, WireDataState)>>);

impl Health {
    pub fn state(&self, root: &Path) -> WireDataState {
        let mut last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((when, state)) = *last
            && when.elapsed() < HOLDS
        {
            return state;
        }
        let state = look(root);
        *last = Some((Instant::now(), state));
        state
    }

    /// Why something was not done: Windows also says no for now where it always does.
    pub fn why(&self, root: &Path, refused: Refused) -> Refused {
        if !matches!(refused, Refused::Busy) {
            return refused;
        }
        let state = look(root);
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some((Instant::now(), state));
        match state {
            WireDataState::ReadOnly => Refused::ReadOnly,
            WireDataState::Full => Refused::Full,
            WireDataState::Ok => refused,
        }
    }
}

fn look(root: &Path) -> WireDataState {
    // A new file each time, so nobody holds it. Large enough to need room of its own: a few bytes also fit on a full disk.
    let made = disk::make_new(root, &root.join("cache/room"), &[b' '; 16 * 1024]);
    match made.map(|new| disk::remove(root, &new)) {
        Ok(_) => WireDataState::Ok,
        Err(e) => match disk::refused(&e) {
            Refused::Full => WireDataState::Full,
            _ if e.raw_os_error() == Some(32) => WireDataState::Ok,
            _ => WireDataState::ReadOnly,
        },
    }
}
