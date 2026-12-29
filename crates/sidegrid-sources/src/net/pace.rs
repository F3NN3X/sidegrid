//! What a person asks for forgets the waits after a failure, so this keeps them from asking an address too often.
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::time::Instant;

/// The least time between two asks of one address.
pub const APART: Duration = Duration::from_millis(if IS_TEST { 300 } else { 2000 });
const IS_TEST: bool = cfg!(any(test, feature = "stand-in"));

/// When each address was asked last. An address can hold a key, so it is never shown.
static ASKED: Mutex<BTreeMap<String, Instant>> = Mutex::new(BTreeMap::new());

fn asked() -> MutexGuard<'static, BTreeMap<String, Instant>> {
    let mut all = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
    all.retain(|_, at| at.elapsed() < APART);
    all
}

/// Counts an address as asked now.
pub fn note(address: &str) {
    asked().insert(address.to_string(), Instant::now());
}

/// Whether an address with this in it is held.
#[cfg(test)]
pub fn holds(part: &str) -> bool {
    let all = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
    all.keys().any(|address| address.contains(part))
}

/// Waits until this address may be asked again, and counts it as asked.
pub async fn turn(address: &str) {
    loop {
        let last = {
            let mut all = asked();
            let last = all.get(address).copied();
            if last.is_none() {
                all.insert(address.to_string(), Instant::now());
            }
            last
        };
        match last {
            Some(at) => tokio::time::sleep_until(at + APART).await,
            None => return,
        }
    }
}
