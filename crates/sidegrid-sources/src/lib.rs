// Unsafe code is allowed only in the small `win.rs` modules, which give the rest of the crate a safe face.
#![deny(unsafe_code)]
//! The sources that Sidegrid reads itself, each publishing the values its `source.json` declares.
//!
//! A [`Source`] runs as a task of its own, so none can hold up another, and is started again when it ends or crashes. It
//! knows nothing of the server: what it needs is a [`Host`], which the server fills in. A reading that is not what its
//! source.json declares is dropped and logged once. Not known is a null reading, never 0.
mod audio;
mod blocking;
mod calendar;
mod clock;
mod connection;
mod declared;
mod host;
mod machine;
mod media;
mod net;
mod notices;
mod obs;
mod reading;
mod recorder;
mod run;
mod scale;
mod sensors;
mod ticker;
mod timer;
mod wavelink;
mod weather;
#[cfg(windows)]
mod win;

pub use audio::Audio;
pub use calendar::Calendar;
pub use clock::Clock;
pub use connection::{Connection, Secret};
pub use declared::Declared;
pub use host::{Context, Host, Run, Source};
pub use machine::{Machine, NAMES as WINDOWS_NAMES};
pub use media::Media;
pub use net::Net;
pub use notices::Notices;
pub use obs::Obs;
pub use reading::{Command, Described, Kind, Notice, Reading, State, Stop, finite};
pub use recorder::Recorder;
pub use run::{Asks, Running, start};
pub use sensors::SensorApi;
pub use timer::TimerSource;
pub use wavelink::WaveLink;
pub use weather::{Weather, find_places};

use std::sync::Arc;

/// Every source that is written so far.
pub fn all() -> Vec<Arc<dyn Source>> {
    vec![
        Arc::new(Clock),
        Arc::new(SensorApi::default()),
        Arc::new(Audio::default()),
        Arc::new(Machine::default()),
        Arc::new(Media::default()),
        Arc::new(Notices::default()),
        Arc::new(TimerSource::default()),
        Arc::new(WaveLink::default()),
        Arc::new(Weather),
        Arc::new(Calendar),
        Arc::new(Obs),
    ]
}
