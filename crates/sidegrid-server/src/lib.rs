//! The server behind every display and the studio: its files, its routes, and how it and the desktop app keep each other running.
pub mod agents;
pub mod app;
pub mod came;
pub mod client;
pub mod clock;
pub mod connections;
pub mod displays;
pub mod folder;
mod google_fonts;
pub mod history;
pub mod http;
pub mod listen;
pub mod live;
pub mod log;
pub mod logic;
pub mod market;
pub mod outside;
pub mod packages;
pub mod pc;
pub mod plugins;
pub mod programs;
pub mod run_file;
pub mod secure;
pub mod serve;
pub mod shown;
pub mod stop;
pub mod store;
pub mod themes;
pub mod values;

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Also when somebody panicked with it.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
