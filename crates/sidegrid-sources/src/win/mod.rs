//! What only Windows can give, on threads of their own. This is the one place of the crate where unsafe code is allowed: every
//! block has its reason beside it, and the rest of the crate sees only safe types.
#![allow(unsafe_code)]
pub mod audio;
mod capture;
pub mod echo;
mod endpoints;
pub mod front;
pub mod icons;
pub mod locale;
pub mod media;
pub mod names;
pub mod notices;
mod notify;
pub mod packages;
pub mod pipes;
mod policy;
pub mod ports;
pub mod registry;
pub mod shell;
pub mod system;
pub mod wallpaper;

/// Whether a call into Windows has been going on for too long: a thread says when it begins one and when it is done.
pub struct Busy {
    origin: std::time::Instant,
    /// Milliseconds after `origin` at which the call began, plus one; 0 when no call is going on.
    since: std::sync::atomic::AtomicU64,
}

impl Busy {
    pub fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            origin: std::time::Instant::now(),
            since: std::sync::atomic::AtomicU64::new(0),
        })
    }

    pub fn begin(&self) {
        let at = self.origin.elapsed().as_millis() as u64 + 1;
        self.since.store(at, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn end(&self) {
        self.since.store(0, std::sync::atomic::Ordering::SeqCst);
    }

    /// Makes one call into Windows, and says so while it lasts: the time counts from this call and not from an earlier one.
    pub fn call<T>(&self, call: impl FnOnce() -> T) -> T {
        self.begin();
        let made = call();
        self.end();
        made
    }

    /// A call that has lasted more than `limit`.
    pub fn hung(&self, limit: std::time::Duration) -> bool {
        match self.since.load(std::sync::atomic::Ordering::SeqCst) {
            0 => false,
            at => self.origin.elapsed().as_millis() as u64 + 1 - at > limit.as_millis() as u64,
        }
    }
}

/// How long a call may last before the source says that it is waiting.
pub const HUNG: std::time::Duration = std::time::Duration::from_secs(5);
