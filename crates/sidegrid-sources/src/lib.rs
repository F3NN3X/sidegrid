// Unsafe code is allowed only in the small `win.rs` modules, which give the rest of the crate a safe face.
#![deny(unsafe_code)]
//! The sources that Sidegrid reads itself, each publishing the values its `source.json` declares.
//!
//! A [`Source`] runs as a task of its own, so none can hold up another, and is started again when it ends or crashes. It
//! knows nothing of the server: what it needs is a [`Host`], which the server fills in. A reading that is not what its
//! source.json declares is dropped and logged once. Not known is a null reading, never 0.
#[cfg(all(feature = "stand-in", not(debug_assertions)))]
compile_error!("the feature stand-in is for tests only: with it nothing is asked of the internet");

pub mod accounts;
pub mod agents;
mod audio;
mod blocking;
mod calendar;
mod chat;
mod clock;
mod connection;
pub mod deck;
mod declared;
mod discord;
mod energy;
pub mod games;
mod host;
mod internet;
mod just;
mod machine;
mod media;
mod meld;
mod net;
mod news;
mod notices;
mod obs;
mod onair;
pub mod openrgb;
mod ping;
pub mod programs;
mod reading;
mod recorder;
mod run;
mod scale;
mod sensors;
pub mod snmp;
mod spotify;
mod steam;
mod streamerbot;
mod ticker;
mod timer;
mod twitch;
pub mod wake;
pub mod wallpaper;
mod wavelink;
mod weather;
#[cfg(windows)]
mod win;
mod words;
mod youtube;

pub use audio::Audio;
pub use calendar::Calendar;
pub use chat::Chat;
pub use clock::Clock;
pub use connection::{Connection, Secret};
pub use declared::Declared;
pub use discord::{Discord, holds_mute};
pub use games::Games;
pub use host::{Context, Host, PictureFile, Run, Source, Token, Unread};
pub use machine::{Machine, NAMES as WINDOWS_NAMES};
pub use media::Media;
pub use meld::Meld;
pub use net::Net;
/// What somebody else than a source of ours asks for goes out by the same rules.
pub mod asking {
    pub use crate::host::{PICTURE_LARGEST, media_type};
    pub use crate::net::certificate::is_fingerprint;
    pub use crate::net::live::{Effort, Event, Events, Heard, Live, Lost};
    pub use crate::net::range::{Part, Wanted};
    pub use crate::net::service::{Ask, KNOWN, Said, Sent, Stream, basic};
    pub use crate::net::{
        Answer, Fail, Got, Pace, Reach, Validators, is_no_host, is_past, is_stand_in,
    };
}
pub use energy::Energy;
pub use internet::Internet;
#[cfg(feature = "stand-in")]
pub use net::stand_in;
pub use news::News;
pub use notices::Notices;
pub use obs::Obs;
pub use onair::OnAir;
pub use openrgb::OpenRgb;
pub use ping::Ping;
pub use reading::{
    Command, Described, Found, Kind, NOT_RUNNING, Notice, Reading, State, Stop, finite,
};
pub use recorder::Recorder;
pub use run::{Asks, Running, start};
/// InfoPanel 2: what its connection belongs to, the secret in it, and how that is made from what somebody pastes.
pub mod infopanel {
    pub use crate::sensors::infopanel::{ID, KEY, LEFT, PLACE, key_of};
}
/// Rust Panel on another PC: what its connection belongs to, the secret in it, and how that is had for a code.
pub mod rust_panel {
    pub use crate::sensors::rust_panel::{ID, KEY, key_of};
}
/// Rust Panel on other PCs beside this one: what their connections belong to, and how many there can be.
pub mod other_pcs {
    pub use crate::sensors::others::{ID, LEFT, MOST, STILL, attempt, key_of};
}
pub use sensors::{
    Extra as SensorExtra, OtherPcs, Program as SensorProgram, Refusal as SensorRefusal, SensorApi,
    Share as SensorShare, attempt as try_sensors, programs as sensor_programs,
};
pub use spotify::Spotify;
pub use steam::Steam;
pub use streamerbot::StreamerBot;
pub use timer::TimerSource;
pub use twitch::Twitch;
pub use wavelink::WaveLink;
pub use weather::{Weather, find_places};
pub use youtube::YouTube;

use std::sync::Arc;

/// Asks once with a connection that isn't saved. When it doesn't work: why, in a sentence, and never what was typed.
pub async fn attempt(source: &str, connection: &Connection) -> Result<(), String> {
    match source {
        "weather" => weather::attempt(connection).await,
        "calendar" => calendar::attempt(connection).await,
        "obs" => onair::link::attempt::<Obs>(connection).await,
        "meld" => onair::link::attempt::<Meld>(connection).await,
        "openrgb" => openrgb::attempt(connection).await,
        "news" => news::attempt(connection).await,
        "ping" => ping::attempt(connection).await,
        "steam" => steam::attempt(connection).await,
        "streamerbot" => streamerbot::attempt(connection).await,
        infopanel::ID => sensors::infopanel::attempt(connection).await,
        _ => Err("This can't be tried.".into()),
    }
}

/// Every source that is written so far.
pub fn all() -> Vec<Arc<dyn Source>> {
    // YouTube and the chat are asked with one quota, and for the same broadcast.
    let stage = Arc::new(youtube::Stage::default());
    let began = twitch::Began::default();
    // What OBS and Meld Studio say, for a card that shows whichever is on air.
    let air = Arc::new(onair::Air::default());
    // One sensor program is read as the main one, and each of the two by its own name.
    let sensors = Arc::new(SensorShare::default());
    // Of the players on this PC only Spotify is asked for by its own source.
    let beside = Arc::default();
    vec![
        Arc::new(Clock),
        Arc::new(SensorApi::default().sharing(&sensors)),
        Arc::new(SensorExtra::rust_panel(Arc::clone(&sensors))),
        Arc::new(SensorExtra::infopanel(Arc::clone(&sensors))),
        Arc::new(Energy::new(Arc::clone(&sensors))),
        Arc::new(OtherPcs::new(sensors)),
        Arc::new(Audio::default()),
        Arc::new(Machine::default()),
        Arc::new(Media::new(Arc::clone(&beside))),
        Arc::new(Spotify::new(beside)),
        Arc::new(Notices::default()),
        Arc::new(TimerSource::default()),
        Arc::new(WaveLink::default()),
        Arc::new(Weather),
        Arc::new(Calendar),
        Arc::new(Obs::new(Arc::clone(&air))),
        Arc::new(Meld::new(Arc::clone(&air))),
        Arc::new(Discord::new(air.watch())),
        Arc::new(OnAir::new(air)),
        Arc::new(News::default()),
        Arc::new(OpenRgb),
        Arc::new(Internet::default()),
        Arc::new(Ping::default()),
        Arc::new(deck::StreamDeck::default()),
        Arc::new(Steam),
        Arc::new(StreamerBot),
        Arc::new(Games),
        Arc::new(Twitch::new(Arc::clone(&began), Arc::clone(&stage.crowd))),
        Arc::new(YouTube::new(Arc::clone(&stage))),
        Arc::new(Chat::new(stage, began)),
        Arc::new(agents::CodingAgents),
    ]
}
