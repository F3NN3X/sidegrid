//! Calls into Windows that may wait. One is made at a time: while the last is still out, also after it was given up on, no new one
//! is made, so that a call that hangs does not pile up threads.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// How long a call is waited for.
const LIMIT: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct Calls {
    out: Arc<AtomicBool>,
}

/// Says that a call is no longer out, however it ends.
struct Back(Arc<AtomicBool>);

impl Drop for Back {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl Calls {
    /// The call on a thread that may wait. None when one is still out, or this one did not come back in time.
    pub async fn ask<S: Send + Sync + 'static, T: Send + 'static>(
        &self,
        on: &Arc<S>,
        call: impl FnOnce(&S) -> T + Send + 'static,
    ) -> Option<T> {
        if self.out.swap(true, Ordering::SeqCst) {
            return None;
        }
        let (on, back) = (on.clone(), Back(self.out.clone()));
        let task = tokio::task::spawn_blocking(move || {
            let _back = back;
            call(&on)
        });
        tokio::time::timeout(LIMIT, task).await.ok()?.ok()
    }
}
