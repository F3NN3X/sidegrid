//! What is playing, as Windows' media session says it. The session is read on a thread of its own (`win.rs`) and changes by
//! Windows' events; what this file does is turn those changes into values, and the people's commands into acts.
pub(crate) mod beside;
pub(crate) mod cover;
mod length;
pub(crate) mod tint;

use crate::host::{Context, Run, Source};
use crate::reading::{Asked, Command, Reading, State, Stop, finite};
use beside::{Beside, Did, Hears};
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout};

/// A position that is this far from where the last one leads is a jump, and is published at once.
const JUMP: f64 = 1.5;

/// How long a player has to do what was asked. After that it isn't asked any more, and whoever waits hears so.
const ANSWERS: Duration = Duration::from_secs(4);

/// The current session at one moment.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Track {
    /// Says which track it is: the same key is the same track.
    pub key: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub app: String,
    /// Whether that app is Spotify, by its id and not by its name.
    pub in_spotify: bool,
    pub playing: bool,
    /// How fast it plays, when its player says so: 2 is twice as fast.
    pub rate: Option<f64>,
    /// Seconds, as its player says it: what of it counts is said in `length.rs`.
    pub length: Option<f64>,
    /// Seconds, as of when it was read.
    pub position: Option<f64>,
    /// The cover that goes with this track and which one it is: a new number is a new cover, 0 is none.
    pub cover: (u64, Option<Arc<Vec<u8>>>),
    /// The colour of that cover, as `#rrggbb`, when it has one.
    pub tint: Option<String>,
}

/// What a person asked the session to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    PlayPause,
    Play,
    Pause,
    Next,
    Back,
    Seek(f64),
    /// This one, and only if Spotify is the current one when it is done.
    InSpotify(Box<Act>, beside::Hears),
}

/// A way to the session: what Windows gives, and what is asked of it.
pub struct Link {
    /// None is no session at all.
    pub tracks: watch::Receiver<Option<Track>>,
    pub send: Box<dyn Fn(Act, Option<Hears>) + Send + Sync>,
    /// Whether a call into Windows has hung for a while.
    pub hung: Box<dyn Fn() -> bool + Send + Sync>,
    /// Kept for as long as the link is, and stops what runs behind it when it goes.
    pub guard: Box<dyn Send + Sync>,
}

/// Where the session comes from. Windows is the one that matters; a test has a made-up one.
pub trait Machine: Send + Sync + 'static {
    fn open(&self) -> Result<Link, Stop>;
}

pub struct Media<M: Machine = System>(M, Arc<Beside>);

#[cfg(windows)]
pub type System = crate::win::media::System;
/// Where there is no Windows, there is no session.
#[cfg(not(windows))]
#[derive(Default)]
pub struct System;
#[cfg(not(windows))]
impl Machine for System {
    fn open(&self) -> Result<Link, Stop> {
        Err(Stop::new("unavailable", "There is no media session here."))
    }
}

impl Media {
    /// `beside`: for who reads one of the players by itself.
    pub fn new(beside: Arc<Beside>) -> Self {
        Self(System::default(), beside)
    }
}

impl<M: Machine> Media<M> {
    pub fn on(machine: M) -> Self {
        Self(machine, Arc::default())
    }
}

impl<M: Machine> Source for Media<M> {
    fn id(&self) -> &'static str {
        "media"
    }

    fn declares(&self) -> &'static [&'static str] {
        &["media"]
    }

    fn answers(&self) -> bool {
        true
    }

    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(async move {
            let mut link = self.0.open()?;
            let mut shown = Shown::default();
            // Once it reads no more it knows of nothing.
            let _gone = Gone(&self.1);
            self.1.show(link.tracks.borrow().as_ref());
            shown.publish(context, link.tracks.borrow_and_update().clone());
            context.state(State::Ok { note: None });
            let mut alive = crate::ticker::every(Duration::from_secs(1));
            let mut waiting = false;
            let mut waits = JoinSet::new();
            loop {
                let tick = shown.next_tick();
                tokio::select! {
                    changed = link.tracks.changed() => {
                        if changed.is_err() {
                            return Err(Stop::new("gone", "The media session reader ended."));
                        }
                        let track = link.tracks.borrow_and_update().clone();
                        self.1.show(track.as_ref());
                        shown.publish(context, track);
                    }
                    act = self.1.asked() => (link.send)(act, None),
                    Some(Ok((asked, went))) = waits.join_next(), if !waits.is_empty() => {
                        let asked: Asked = asked;
                        if let Err(why) = &went {
                            context.log(&format!("{}: {why}", asked.command.name));
                        }
                        asked.answer(went);
                    }
                    _ = alive.tick() => {
                        // A call that hangs makes the source say so, and ok when it is back.
                        let hung = (link.hung)();
                        if hung != waiting {
                            waiting = hung;
                            context.state(if hung { State::Waiting } else { State::Ok { note: None } });
                        }
                    }
                    asked = context.asked() => match asked {
                        Some(asked) => match act_of(&asked.command, shown.track.as_ref()) {
                            Ok(act) => {
                                let is_pause = act == Act::Pause;
                                let (hears, mut heard) = Hears::new();
                                (link.send)(act, Some(hears));
                                waits.spawn(async move {
                                    let did = timeout(ANSWERS, heard.recv()).await;
                                    (asked, went_of(did.ok().flatten(), is_pause))
                                });
                            }
                            Err(why) => {
                                context.log(&format!("{}: {why}", asked.command.name));
                                asked.answer(Err(format!("The player can't do this: {why}.")));
                            }
                        },
                        None => return Ok(()),
                    },
                    on = context.pause(tick) => {
                        if !on {
                            return Ok(());
                        }
                        shown.tick(context);
                    }
                }
            }
        })
    }
}

struct Gone<'a>(&'a Beside);

impl Drop for Gone<'_> {
    fn drop(&mut self) {
        self.0.show(None);
    }
}

/// What is said of how it went. With no player open there is nothing to pause, and that is fine.
fn went_of(did: Option<Did>, is_pause: bool) -> Result<(), String> {
    Err(match did {
        Some(Did::Done) => return Ok(()),
        Some(Did::Not) if is_pause => return Ok(()),
        Some(Did::Not) => "No player is open.".into(),
        Some(Did::Refused) => "The player didn't do this.".into(),
        Some(Did::Unknown) | None => "Windows didn't say whether this was done.".into(),
    })
}

/// A command as an act. One with something wrong in it is why it is not.
fn act_of(command: &Command, track: Option<&Track>) -> Result<Act, String> {
    let with = &command.with;
    match command.name.as_str() {
        // What it was last seen doing can be old, so it is told also when it seems to be so already.
        "media.play" => Ok(match command.on() {
            None => Act::PlayPause,
            Some(true) => Act::Play,
            Some(false) => Act::Pause,
        }),
        "media.next" => Ok(Act::Next),
        "media.back" => Ok(Act::Back),
        "media.seek" => {
            let to = with
                .get("value")
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite())
                .ok_or("it needs a number of seconds as value")?;
            let track = track.ok_or("nobody knows what it plays")?;
            let top = track.length.unwrap_or(f64::MAX);
            Ok(Act::Seek(to.clamp(0.0, top)))
        }
        _ => Err("it is not a command of the media source".into()),
    }
}

/// What has been published, so that only what changed goes out again, and where the position is going.
#[derive(Default)]
struct Shown {
    track: Option<Track>,
    /// The position that was published last and when, while there is one.
    anchor: Option<(Instant, f64)>,
    cover: u64,
    /// What was seen of the length, by the time since `began`.
    length: Option<length::Seen>,
    began: Option<Instant>,
}

impl Shown {
    fn position_now(&self) -> Option<f64> {
        let (at, position) = self.anchor?;
        let moving = self.track.as_ref().is_some_and(|t| t.playing);
        let top = self.track.as_ref().and_then(|t| t.length);
        let now = position
            + if moving {
                let rate = self.track.as_ref().and_then(|t| t.rate);
                at.elapsed().as_secs_f64() * rate.unwrap_or(1.0)
            } else {
                0.0
            };
        Some(top.map_or(now, |top| now.min(top)))
    }

    /// How long until the position is published again: a second after the last, while it moves.
    fn next_tick(&self) -> Duration {
        match (&self.track, self.anchor) {
            (Some(track), Some((at, _))) if track.playing => {
                Duration::from_secs(1).saturating_sub(at.elapsed())
            }
            _ => Duration::from_secs(3600),
        }
    }

    fn tick(&mut self, context: &Context) {
        if let Some(position) = self.position_now() {
            self.anchor = Some((Instant::now(), position));
            context.publish(vec![Reading::new("media.position", seconds(position))]);
        }
    }

    fn publish(&mut self, context: &Context, mut next: Option<Track>) {
        let now = self.began.get_or_insert_with(Instant::now).elapsed();
        let seen = self.length.take();
        self.length = (next.as_ref()).and_then(|t| length::look(seen, t, now.as_secs_f64()));
        if let Some(track) = &mut next {
            track.length = length::length_of(self.length.as_ref());
        }
        let mut readings = Vec::new();
        let same = self
            .track
            .as_ref()
            .zip(next.as_ref())
            .is_some_and(|(a, b)| a.key == b.key && a.playing == b.playing && a.rate == b.rate);
        let t = next.clone().unwrap_or_default();
        readings.push(Reading::new("media.playing", t.playing));
        for (name, text) in [
            ("media.title", &t.title),
            ("media.artist", &t.artist),
            ("media.album", &t.album),
            ("media.app", &t.app),
        ] {
            readings.push(match next {
                Some(_) if !text.is_empty() => Reading::new(name, text.as_str()),
                _ => Reading::empty(name),
            });
        }
        readings.push(match t.length {
            Some(length) => Reading::new("media.length", seconds(length)),
            None => Reading::empty("media.length"),
        });
        if t.cover.0 != self.cover || next.is_none() {
            self.cover = t.cover.0;
            let address = t
                .cover
                .1
                .as_ref()
                .and_then(|bytes| context.picture("media.cover", bytes.to_vec()));
            readings.push(match address {
                Some(address) => Reading::new("media.cover", address),
                None => Reading::empty("media.cover"),
            });
            readings.push(match t.tint {
                Some(tint) => Reading::new("media.tint", tint),
                None => Reading::empty("media.tint"),
            });
        }
        // The position is published again when it jumped away from where the last one was leading, or the track or play changed.
        let jumped = match (self.position_now(), t.position) {
            (Some(led), Some(read)) => (read - led).abs() >= JUMP,
            _ => true,
        };
        if !same || jumped {
            match t.position {
                Some(position) => {
                    self.anchor = Some((Instant::now(), position));
                    readings.push(Reading::new("media.position", seconds(position)));
                }
                None => {
                    self.anchor = None;
                    readings.push(Reading::empty("media.position"));
                }
            }
        }
        self.track = next;
        context.publish(readings);
    }
}

/// Seconds to a tenth.
fn seconds(s: f64) -> Value {
    finite((s * 10.0).round() / 10.0)
}

#[cfg(test)]
mod tests;
