#![forbid(unsafe_code)]
//! The sources that Sidegrid reads itself, each publishing the values its `source.json` declares.
//!
//! A [`Source`] runs as a task of its own, so none can hold up another, and is started again when it ends or crashes. It
//! knows nothing of the server: what it needs is a [`Host`], which the server fills in. A reading that is not what its
//! source.json declares is dropped and logged once. Not known is a null reading, never 0.
mod clock;
mod declared;
mod host;
mod reading;
mod recorder;
mod run;
mod sensors;

pub use clock::Clock;
pub use declared::Declared;
pub use host::{Context, Host, Run, Source};
pub use reading::{Command, Described, Kind, Reading, State, Stop, finite};
pub use recorder::Recorder;
pub use run::{Running, start};
pub use sensors::SensorApi;

use std::sync::Arc;

/// Every source that is written so far.
pub fn all() -> Vec<Arc<dyn Source>> {
    vec![Arc::new(Clock), Arc::new(SensorApi::default())]
}
