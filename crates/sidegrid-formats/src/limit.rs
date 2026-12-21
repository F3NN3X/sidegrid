//! How long checking one package may take. A package can be made to take hours, and nobody waits for that.
use std::cell::Cell;
use std::time::{Duration, Instant};

thread_local! {
    /// When what this thread checks has to be done.
    static ENDS: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Does it, and says whether it was done in time. What was done after that is not all of it.
pub(crate) fn within<T>(most: Option<Duration>, work: impl FnOnce() -> T) -> (T, bool) {
    let before = ENDS.replace(most.map(|most| Instant::now() + most));
    let done = work();
    let in_time = !is_over();
    ENDS.set(before);
    (done, in_time)
}

/// Whether the time is over: whoever goes through a package asks this at every part of it, and leaves off.
pub(crate) fn is_over() -> bool {
    ENDS.get().is_some_and(|ends| Instant::now() >= ends)
}
