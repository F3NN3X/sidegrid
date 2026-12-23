//! A touchscreen read over USB, past Windows: which there are, and what the fingers on one do. Nothing else in Sidegrid knows of USB.
//!
//! `chosen` is the one way to the real ones. A debug build, and so every test and every scratch server, has a folder of recordings in their
//! place, or none at all.
mod descriptor;
mod parts;
mod read;
mod stand_in;
#[cfg(test)]
mod tests;
mod usb;

pub use read::Reader;

use std::ffi::OsStr;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// In a debug build: a folder of recordings that are the touchscreens there are, or `usb` for the real ones. Nothing else reads it.
pub const INSTEAD: &str = "SIDEGRID_TOUCH";

/// A touchscreen that is plugged in.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// Where it is plugged in, which stays the same as long as it is there.
    pub port: String,
    /// What it calls itself.
    pub title: Option<String>,
    /// Its numbers, such as 222A:0001.
    pub usb: String,
    pub driver: Option<String>,
    /// It has the driver that lets a program read it. Otherwise Windows reads it.
    pub is_ready: bool,
    /// Only a part of it has that driver. It can't be read that way, and Windows doesn't have all of it either.
    pub is_part: bool,
}

/// Why one isn't open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotOpen {
    /// Nothing is plugged in there, or no longer.
    Missing,
    /// A sentence for the user.
    Wrong(String),
}

/// The touchscreens of this PC, or what stands in their place.
pub trait Touchscreens: Send + Sync {
    /// Looks which there are, and opens none.
    fn all(&self) -> Result<Vec<Found>, String>;
    /// Opens the one at this port and no other.
    fn open(&self, port: &str) -> Result<Box<dyn Reports>, NotOpen>;
}

/// One that is open. It is let go when this is dropped.
pub trait Reports: Send {
    /// What it says of itself and its reports: its HID report descriptor.
    fn descriptor(&self) -> &[u8];
    /// Since when it is open. All times are told from here on.
    fn began(&self) -> Instant;
    /// Its next report, and when it was sent. None when none came in this time.
    fn next(&mut self, wait: Duration) -> Result<Option<Report>, NotOpen>;
}

pub struct Report {
    pub at: Instant,
    pub bytes: Vec<u8>,
}

/// How the glass lies over what the display shows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mapping {
    /// Degrees to the right: 0, 90, 180 or 270.
    pub turn: u16,
    pub flip_x: bool,
    pub flip_y: bool,
    pub points: Option<[Point; 4]>,
}

/// One of the four places that were touched to set it right. Both are shares of the whole, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// Where the touchscreen said the finger was, turned and flipped.
    pub touch: [f32; 2],
    /// Where it was.
    pub at: [f32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Is {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finger {
    pub id: u32,
    pub is: Is,
    /// Shares of the display, from 0 to 1.
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Connected,
    Missing,
    /// A sentence for the user.
    Wrong(String),
}

/// What a reader says. With each state, also the same one again, every finger there was is gone without having gone up.
#[derive(Debug, Clone, PartialEq)]
pub enum Told {
    State(State),
    /// All that was before this was told, since it was opened: what comes next was then, or later. It is said before any fingers, and as long
    /// as one is there, also where that lies still. Whoever hears it may be late, and knows by this how long a finger was there.
    At(Duration),
    Fingers(Vec<Finger>),
}

/// The real ones in what is shipped. In a debug build only for whoever asks for them by name.
pub fn chosen() -> Arc<dyn Touchscreens> {
    let instead = std::env::var_os(INSTEAD);
    if is_real(cfg!(debug_assertions), instead.as_deref()) {
        Arc::new(usb::Usb)
    } else {
        Arc::new(stand_in::Folder(instead.map(Into::into)))
    }
}

fn is_real(is_debug: bool, instead: Option<&OsStr>) -> bool {
    !is_debug || instead.is_some_and(|instead| instead == "usb")
}
