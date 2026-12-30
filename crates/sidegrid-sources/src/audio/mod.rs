//! This PC's sound: every output, microphone and app with a volume, as `audio.channels`, and how loud it is while a page looks.
//! Windows is read on threads of its own (`win.rs`, `capture/`) and tells by Core Audio's notifications when something changes;
//! this file turns that into values, and the commands into acts.
pub(crate) mod average;
pub(crate) mod follow;
mod icon;
mod pitch;
pub(crate) mod solo;
pub(crate) mod spectrum;
#[cfg(feature = "stand-in")]
mod stand_in;

use crate::host::{Context, Run, Source};
use crate::reading::{Asked, Command, Reading, State, Stop, finite};
use crate::scale;
use serde_json::{Value, json};
use solo::{Memories, Turn};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::{oneshot, watch};
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout};

/// How long Windows has to do what was asked. After that it isn't done any more, and whoever asked hears so.
const ANSWERS: Duration = Duration::from_secs(4);
/// The same for a volume. A finger on a fader sends the next one after 100 ms, and never waits: what isn't refused by then counts as done.
const ANSWERS_LEVEL: Duration = Duration::from_millis(80);
/// How often it looks at whether a page wants the meters, so that they start within about a quarter of a second.
const WANTED_EVERY: Duration = Duration::from_millis(250);
/// How long Windows has to use a device that was chosen.
const TAKES: Duration = Duration::from_secs(3);
/// How long nobody has to want a measure before it is turned off, so that a page that comes and goes does not start and stop
/// the capture each time.
const LINGER: Duration = Duration::from_secs(2);
/// How long what was asked for stands in for what Windows says, which comes later.
const SETTLING: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Output,
    Input,
    App,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Self::Output => "output",
            Self::Input => "input",
            Self::App => "app",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Channel {
    /// Says which it is (`output:`, `input:` or `app:` and then Windows' own id, or the app's file), and stays the same over a
    /// restart where Windows keeps its ids.
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// 0 to 100.
    pub level: u8,
    pub muted: bool,
    /// The output that Windows plays on, or the microphone that it hears with.
    pub in_use: bool,
    /// The one of its kind that Windows gives to calls. It keeps that apart from the one for everything else.
    pub for_calls: bool,
}

impl Channel {
    /// Whether it is the output that is heard.
    pub fn is_playing(&self) -> bool {
        self.in_use && self.kind == Kind::Output
    }
}

/// What is asked of Windows.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Level { id: String, level: u8 },
    Mute { id: String, muted: bool, by: By },
    Use { id: String },
}

/// Why a channel is muted or not. An app can have several mutes in Windows, one for each output that it plays on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// Somebody wants it: all of them are so.
    Person,
    /// A solo begins or goes on. What each was is remembered.
    Solo,
    /// A solo ends: each is what it was.
    Back,
}

/// Why Windows didn't do one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum No {
    /// It isn't there any more.
    Gone,
    /// Or its sound is away altogether for now.
    Refused,
    /// It didn't say in time.
    Late,
}

/// How each of the acts went, in their order. Whoever waits for it and has gone doesn't want them any more.
pub type Hears = oneshot::Sender<Vec<Result<(), No>>>;

/// What is measured, and so what is read: costly, and only seen while a page shows it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Measure {
    pub meters: bool,
    /// The sound by pitch of the output that is heard.
    pub spectrum: bool,
    /// And of these outputs and microphones, by their channel ids. A microphone is open for as long as it is one of them.
    pub pitch: Vec<String>,
}

/// How loud one device is.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Level {
    pub id: String,
    /// The left and right meter, each 0 to 1.
    pub left: f64,
    pub right: f64,
    /// Both in dB, also where the meters show nothing any more. None for silence.
    pub db: [Option<f64>; 2],
    /// The average of the last moments, on the scale of the meters.
    pub average: f64,
}

/// How loud it is right now.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Levels {
    /// Outputs and inputs.
    pub devices: Vec<Level>,
    /// 0 to 100 each, from low to high pitch.
    pub bands: Vec<f64>,
    /// The same of each device that was chosen, by its channel id.
    pub pitch: Vec<(String, Vec<f64>)>,
    /// Windows' privacy settings keep a microphone that was chosen from being opened.
    pub refused: bool,
}

pub struct Link {
    /// None is no sound system.
    pub channels: watch::Receiver<Option<Vec<Channel>>>,
    pub levels: watch::Receiver<Levels>,
    /// `None`: nobody waits to hear how it went.
    pub send: Box<dyn Fn(Vec<Act>, Option<Hears>) + Send + Sync>,
    pub measure: Box<dyn Fn(Measure) + Send + Sync>,
    /// Whether a call into Windows has hung for a while.
    pub hung: Box<dyn Fn() -> bool + Send + Sync>,
    /// Kept for as long as the link is, and stops what runs behind it when it goes.
    pub guard: Box<dyn Send + Sync>,
}

/// Where the sound comes from. Windows is the one that matters; a test has a made-up one.
pub trait Machine: Send + Sync + 'static {
    fn open(&self) -> Result<Link, Stop>;
    /// Shows Windows' own page for sound on this PC. Always that one page: nothing says which.
    fn settings(&self);
}

#[cfg(windows)]
pub type System = crate::win::audio::System;
/// Where there is no Windows, there is no sound to read.
#[cfg(not(windows))]
#[derive(Default)]
pub struct System;
#[cfg(not(windows))]
impl Machine for System {
    fn open(&self) -> Result<Link, Stop> {
        Err(Stop::new(
            "unavailable",
            "No audio system available. Check Windows sound settings.",
        ))
    }

    fn settings(&self) {}
}

/// This PC's sound. In the program for the browser tests a made-up one, when it is asked for.
pub fn source() -> std::sync::Arc<dyn Source> {
    #[cfg(feature = "stand-in")]
    if std::env::var_os("SIDEGRID_TEST_SOUND").is_some() {
        return std::sync::Arc::new(Audio::on(stand_in::MadeUp));
    }
    std::sync::Arc::new(Audio::default())
}

pub struct Audio<M: Machine = System> {
    machine: M,
    /// A solo is kept here, so that it can be given back after the source started again.
    solos: Mutex<Memories>,
    /// The mutes that were asked for: until Windows says so they are what a channel is.
    asked: Mutex<HashMap<String, Wish>>,
    /// The solos of the commands that wait, by their numbers. Kept here, so that none is lost when the source ends before the answer.
    turns: Mutex<HashMap<u64, Turn>>,
}

/// A mute that was asked for.
struct Wish {
    muted: bool,
    /// Since when it isn't waited for any more. A second later it counts no longer.
    at: Instant,
    /// The number of the command that still waits for it.
    of: Option<u64>,
}

impl Default for Audio {
    fn default() -> Self {
        Self::on(System::default())
    }
}

impl<M: Machine> Audio<M> {
    pub fn on(machine: M) -> Self {
        Self {
            machine,
            solos: Mutex::default(),
            asked: Mutex::default(),
            turns: Mutex::default(),
        }
    }

    fn solos(&self) -> MutexGuard<'_, Memories> {
        self.solos.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn asked(&self) -> MutexGuard<'_, HashMap<String, Wish>> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn turns(&self) -> MutexGuard<'_, HashMap<u64, Turn>> {
        self.turns.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What waited when the source ended wasn't done, as far as anybody knows.
    fn begin(&self) {
        self.asked().clear();
        for (_, turn) in self.turns().drain() {
            solo::went(turn, false, &mut self.solos());
        }
    }

    /// The channels as they are with what was asked for and not yet heard from Windows.
    fn effective(&self, channels: &[Channel]) -> Vec<Channel> {
        let mut asked = self.asked();
        asked.retain(|id, wish| {
            let is_new = |c: &Channel| c.id == *id && c.muted != wish.muted;
            wish.of.is_some() || wish.at.elapsed() < SETTLING && channels.iter().any(is_new)
        });
        channels
            .iter()
            .map(|c| Channel {
                muted: asked.get(&c.id).map_or(c.muted, |wish| wish.muted),
                ..c.clone()
            })
            .collect()
    }

    /// What sounds alone now, and how many are muted for it.
    fn solo_readings(&self, channels: &[Channel]) -> Vec<Reading> {
        let (channels, solos) = (self.effective(channels), self.solos());
        let alone = solo::alone(&channels, &solos);
        vec![
            Reading::new("audio.soloed", alone.map(|(id, _)| id)),
            Reading::new("audio.silenced", alone.map(|(_, count)| count)),
        ]
    }

    /// `of`: the number of the command that waits for these.
    fn remember(&self, acts: &[Act], of: Option<u64>) {
        for act in acts {
            if let Act::Mute { id, muted, .. } = act {
                let (muted, at) = (*muted, Instant::now());
                self.asked().insert(id.clone(), Wish { muted, at, of });
            }
        }
    }

    /// This command waits for it no longer. What wasn't done isn't what a channel is.
    fn settle(&self, act: &Act, of: u64, is_done: bool) {
        let Act::Mute { id, .. } = act else { return };
        let mut asked = self.asked();
        // Another command can have asked since.
        if let Some(wish) = asked.get_mut(id).filter(|wish| wish.of == Some(of)) {
            (wish.of, wish.at) = (None, Instant::now());
            if !is_done {
                asked.remove(id);
            }
        }
    }

    /// Windows has said how it went, or didn't in time. Why it isn't done, in words.
    fn hear(&self, sent: &Sent, went: Option<Vec<Result<(), No>>>) -> Result<(), String> {
        let is_level = sent.is_level();
        let went = went.unwrap_or_else(|| {
            let late = if is_level { Ok(()) } else { Err(No::Late) };
            vec![late; sent.acts.len()]
        });
        let turn = self.turns().remove(&sent.number);
        let mut why = None;
        for (act, went) in sent.acts.iter().zip(went) {
            self.settle(act, sent.number, went.is_ok());
            let Err(no) = went else { continue };
            // A solo is of whatever is still there.
            if no != No::Gone || turn.is_none() {
                why.get_or_insert_with(|| sent.say(act, no));
            }
        }
        if let Some(turn) = turn {
            solo::went(turn, why.is_none(), &mut self.solos());
        }
        why.map_or(Ok(()), Err)
    }

    /// What a command does: the acts, or why it does nothing. `channels` are as `effective` says.
    fn acts(
        &self,
        command: &Command,
        channels: &[Channel],
    ) -> Result<(Vec<Act>, Option<Turn>), String> {
        let (name, with) = (command.name.as_str(), &command.with);
        let id = with
            .get("channel")
            .and_then(Value::as_str)
            .ok_or("it needs the channel as text")?;
        let id = id.to_string();
        // A solo that is on can be turned off whether or not its channel is still there.
        if name == "audio.solo" || name == "audio.solo-all" {
            let everything = name == "audio.solo-all";
            let mut solos = self.solos();
            let asked = solo::ask(channels, &id, everything, command.on(), &mut solos);
            let (mutes, turn) = asked.ok_or("that channel is gone")?;
            let acts = mutes.into_iter().map(|(id, muted)| {
                let by = if turn.is_about(&id, &solos) {
                    By::Solo
                } else {
                    By::Back
                };
                Act::Mute { id, muted, by }
            });
            return Ok((acts.collect(), Some(turn)));
        }
        let channel = channels
            .iter()
            .find(|c| c.id == id)
            .ok_or("that channel is gone")?;
        let act = match name {
            "audio.level" => {
                let value = with
                    .get("value")
                    .and_then(Value::as_f64)
                    .filter(|v| v.is_finite())
                    .ok_or("it needs a number as value")?;
                let level = value.round().clamp(0.0, 100.0) as u8;
                Ok(Act::Level { id, level })
            }
            "audio.mute" => Ok(Act::Mute {
                id,
                muted: command.on().unwrap_or(!channel.muted),
                by: By::Person,
            }),
            "audio.use" if channel.kind != Kind::App => Ok(Act::Use { id }),
            "audio.use" => Err("an app cannot be chosen as the output or microphone"),
            _ => Err("it is not a command of the sound source"),
        };
        Ok((vec![act?], None))
    }
}

/// What Windows was asked to do for a command, until it is known how that went.
struct Sent {
    number: u64,
    asked: Asked,
    acts: Vec<Act>,
    /// What the channel of each is called.
    names: Vec<String>,
}

impl Sent {
    fn is_level(&self) -> bool {
        matches!(self.acts.as_slice(), [Act::Level { .. }])
    }

    fn say(&self, act: &Act, no: No) -> String {
        let at = self.acts.iter().position(|own| own == act);
        let name = at.map_or("it", |at| self.names[at].as_str());
        match (no, act) {
            (No::Gone, _) => format!("{name} is gone."),
            (No::Late, _) => {
                format!("Windows didn't answer. Check {name} before you go on.")
            }
            (_, Act::Level { .. }) => format!("Windows didn't change the volume of {name}."),
            (_, Act::Mute { muted: true, .. }) => format!("Windows didn't mute {name}."),
            (_, Act::Mute { .. }) => format!("Windows didn't unmute {name}."),
            (_, Act::Use { .. }) => format!("Windows didn't switch to {name}."),
        }
    }

    /// Waits for how it went. None: Windows didn't say in time.
    async fn hear(
        self,
        hears: oneshot::Receiver<Vec<Result<(), No>>>,
    ) -> (Self, Option<Vec<Result<(), No>>>) {
        let most = if self.is_level() {
            ANSWERS_LEVEL
        } else {
            ANSWERS
        };
        let went = timeout(most, hears).await;
        (self, went.ok().and_then(Result::ok))
    }
}

impl<M: Machine> Source for Audio<M> {
    fn id(&self) -> &'static str {
        "audio"
    }

    fn declares(&self) -> &'static [&'static str] {
        &["audio"]
    }

    fn answers(&self) -> bool {
        true
    }

    /// Windows' own page is there too when its sound can't be read, and somebody may want it just then.
    fn at_once(&self, command: &Command) -> bool {
        let is_it = command.name == "audio.settings";
        if is_it {
            self.machine.settings();
        }
        is_it
    }

    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(async move {
            self.begin();
            let mut link = self.machine.open()?;
            let mut channels = link
                .channels
                .borrow_and_update()
                .clone()
                .unwrap_or_default();
            let mut measuring = Measure::default();
            let mut off_since = (None::<Instant>, None::<Instant>);
            let mut chosen = pitch::Chosen::default();
            let mut wanted = crate::ticker::every(WANTED_EVERY);
            let (mut waiting, mut refused) = (false, false);
            let mut used = None;
            let (mut waits, mut number) = (JoinSet::new(), 0);
            context.publish(channel_readings(&channels));
            context.publish(self.solo_readings(&channels));
            context.state(state_of(waiting, refused));
            loop {
                tokio::select! {
                    changed = link.channels.changed() => {
                        if changed.is_err() {
                            return Err(Stop::new("gone", "The sound reader ended."));
                        }
                        channels = link.channels.borrow_and_update().clone().unwrap_or_default();
                        context.publish(channel_readings(&channels));
                        // An app that begins during a solo is silenced too, and given back with the rest.
                        let joined = solo::joined(&self.effective(&channels), &mut self.solos());
                        let acts: Vec<Act> = joined.into_iter().map(|(id, muted)| Act::Mute { id, muted, by: By::Solo }).collect();
                        self.remember(&acts, None);
                        if !acts.is_empty() {
                            (link.send)(acts, None);
                        }
                        context.publish(self.solo_readings(&channels));
                    }
                    Some(Ok((sent, went))) = waits.join_next(), if !waits.is_empty() => {
                        let done = self.hear(&sent, went);
                        if done.is_err() {
                            context.log(&format!("{}: Windows didn't do it", sent.asked.command.name));
                        }
                        context.publish(self.solo_readings(&channels));
                        sent.asked.answer(done);
                    }
                    changed = link.levels.changed() => {
                        if changed.is_err() {
                            return Err(Stop::new("gone", "The sound reader ended."));
                        }
                        let levels = link.levels.borrow_and_update().clone();
                        context.publish(level_readings(&levels, &channels, &measuring));
                        if levels.refused != refused {
                            refused = levels.refused;
                            context.state(state_of(waiting, refused));
                        }
                    }
                    asked = context.asked() => match asked {
                        Some(asked) => match self.acts(&asked.command, &self.effective(&channels)) {
                            Ok((acts, turn)) => {
                                number += 1;
                                self.remember(&acts, Some(number));
                                self.turns().extend(turn.map(|turn| (number, turn)));
                                if let [Act::Use { id }] = acts.as_slice() {
                                    used = Some((id.clone(), Instant::now()));
                                }
                                let name = |act: &Act| {
                                    let (Act::Level { id, .. } | Act::Mute { id, .. } | Act::Use { id }) = act;
                                    let own = channels.iter().find(|c| c.id == *id);
                                    own.map_or_else(|| "it".to_string(), |c| c.name.clone())
                                };
                                let names = acts.iter().map(name).collect();
                                let sent = Sent { number, asked, acts, names };
                                if sent.acts.is_empty() {
                                    let done = self.hear(&sent, Some(Vec::new()));
                                    sent.asked.answer(done);
                                } else {
                                    let (hears, heard) = oneshot::channel();
                                    (link.send)(sent.acts.clone(), Some(hears));
                                    waits.spawn(sent.hear(heard));
                                }
                                context.publish(self.solo_readings(&channels));
                            }
                            Err(why) => {
                                context.log(&format!("{}: {why}", asked.command.name));
                                asked.answer(Err(format!("Windows' sound can't do this: {why}.")));
                            }
                        },
                        None => return Ok(()),
                    },
                    _ = wanted.tick() => {
                        // A call that hangs makes the source say so, and ok when it is back.
                        let hung = (link.hung)();
                        if hung != waiting {
                            waiting = hung;
                            context.state(state_of(waiting, refused));
                        }
                        if not_taken(&mut used, &channels) {
                            context.log("audio.use: Windows didn't take the device that was chosen, for everything or for calls");
                        }
                        let (meters, spectrum) = (context.wanted("audio.devices"), context.wanted("audio.spectrum"));
                        let before = measuring.clone();
                        let (m, sp) = (
                            linger(&mut measuring.meters, &mut off_since.0, meters),
                            linger(&mut measuring.spectrum, &mut off_since.1, spectrum),
                        );
                        let was_over = chosen.is_over;
                        let gone = chosen.look(&channels, |name| context.wanted(name), |name| context.seen(name));
                        if chosen.is_over && !was_over {
                            context.log(&format!("more than {} devices are asked for by pitch, and the others stay empty", pitch::MOST));
                        }
                        measuring.pitch = chosen.ids();
                        if measuring != before {
                            (link.measure)(measuring.clone());
                        }
                        // What goes off leaves nothing old behind for a page that looks later.
                        if m == Some(false) || sp == Some(false) || !gone.is_empty() {
                            context.publish(emptied(&channels, m == Some(false), sp == Some(false), &gone));
                        }
                        // One that is muted isn't opened: it is silent.
                        if !chosen.newly_muted.is_empty() {
                            let silent = |id: &String| Reading::new(pitch::name_of(id), vec![0.0; spectrum::BANDS]);
                            context.publish(chosen.newly_muted.iter().map(silent).collect());
                        }
                        // Nothing is measured any more that would say that it is let in.
                        if refused && !chosen.has_input(&channels) {
                            refused = false;
                            context.state(state_of(waiting, refused));
                        }
                    }
                    on = context.pause(Duration::from_secs(3600)) => {
                        if !on {
                            return Ok(());
                        }
                    }
                }
            }
        })
    }
}

fn state_of(is_waiting: bool, is_refused: bool) -> State {
    if is_waiting {
        return State::Waiting;
    }
    let note = "Allow Sidegrid to access the microphone in Windows Settings › Privacy & security › Microphone.";
    State::Ok {
        note: is_refused.then(|| note.to_string()),
    }
}

/// Whether the device that was chosen still isn't the one Windows uses, as when it was unplugged in between. Said once. Whoever asked
/// heard that Windows took it.
fn not_taken(used: &mut Option<(String, Instant)>, channels: &[Channel]) -> bool {
    let Some((id, since)) = used else {
        return false;
    };
    let is_taken = |c: &Channel| c.id == *id && c.in_use && c.for_calls;
    let is_over = channels.iter().any(is_taken);
    let is_late = !is_over && since.elapsed() >= TAKES;
    if is_over || is_late {
        *used = None;
    }
    is_late
}

/// Follows what is wanted: on at once, off after `LINGER`. Some(on) when it changed.
fn linger(on: &mut bool, since: &mut Option<Instant>, wanted: bool) -> Option<bool> {
    if wanted {
        *since = None;
        return (!std::mem::replace(on, true)).then_some(true);
    }
    if *on && since.get_or_insert_with(Instant::now).elapsed() >= LINGER {
        *on = false;
        *since = None;
        return Some(false);
    }
    None
}

fn emptied(channels: &[Channel], meters: bool, spectrum: bool, pitch: &[String]) -> Vec<Reading> {
    let mut readings = Vec::new();
    if meters {
        readings.push(Reading::new(
            "audio.devices",
            channels
                .iter()
                .filter(|c| c.kind != Kind::App)
                .map(|c| json!({ "id": c.id, "name": c.name, "kind": c.kind.word(), "level": c.level }))
                .collect::<Vec<_>>(),
        ));
    }
    if spectrum {
        readings.push(Reading::new("audio.spectrum", Vec::<f64>::new()));
    }
    let nothing = |id: &String| Reading::new(pitch::name_of(id), Vec::<f64>::new());
    readings.extend(pitch.iter().map(nothing));
    readings
}

fn row(c: &Channel) -> Value {
    json!({
        "id": c.id,
        "name": c.name,
        "kind": c.kind.word(),
        "level": c.level,
        "muted": c.muted,
        "state": if c.muted { "off" } else { "on" },
        "icon": icon::icon(c),
    })
}

fn channel_readings(channels: &[Channel]) -> Vec<Reading> {
    let of = |kind: Option<Kind>| -> Vec<Value> {
        channels
            .iter()
            .filter(|c| kind.is_none_or(|k| c.kind == k))
            .map(row)
            .collect()
    };
    let named = |id: &str, name: &str, own: Option<&Channel>| {
        let of = |value: &str, own: Option<&str>| {
            own.map_or_else(|| Reading::empty(value), |own| Reading::new(value, own))
        };
        [
            of(id, own.map(|c| c.id.as_str())),
            of(name, own.map(|c| c.name.as_str())),
        ]
    };
    let input = |is_it: fn(&&Channel) -> bool| {
        let mut inputs = channels.iter().filter(|c| c.kind == Kind::Input);
        inputs.find(is_it)
    };
    let output = channels.iter().find(|c| c.is_playing());
    let mut readings = vec![
        Reading::new("audio.channels", of(None)),
        Reading::new("audio.outputs", of(Some(Kind::Output))),
        Reading::new("audio.inputs", of(Some(Kind::Input))),
        Reading::new("audio.apps", of(Some(Kind::App))),
    ];
    readings.extend(named("audio.id", "audio.device", output));
    let own = input(|c| c.in_use);
    readings.extend(named("audio.input.id", "audio.input.name", own));
    let calls = input(|c| c.for_calls);
    readings.extend(named(
        "audio.input.calls.id",
        "audio.input.calls.name",
        calls,
    ));
    readings
}

fn level_readings(levels: &Levels, channels: &[Channel], measuring: &Measure) -> Vec<Reading> {
    let mut readings = Vec::new();
    if measuring.meters {
        let rows: Vec<Value> = channels
            .iter()
            .filter(|c| c.kind != Kind::App)
            .map(|c| {
                let silent = Level::default();
                let own = levels.devices.iter().find(|level| level.id == c.id);
                let Level { left, right, db: [left_db, right_db], average, .. } = own.unwrap_or(&silent);
                let db = |fraction: f64| scale::meter_db(fraction).map_or(Value::Null, finite);
                let mut meter = json!({ "left": finite(scale::round2(left * 100.0)), "right": finite(scale::round2(right * 100.0)) });
                for (side, db) in [("leftDb", left_db), ("rightDb", right_db)] {
                    if let Some(db) = db {
                        meter[side] = finite(*db);
                    }
                }
                json!({
                    "id": c.id,
                    "name": c.name,
                    "kind": c.kind.word(),
                    "level": c.level,
                    "meter": meter,
                    "peak": db(left.max(*right)),
                    "rms": db(*average),
                })
            })
            .collect();
        readings.push(Reading::new("audio.devices", rows));
    }
    if measuring.spectrum {
        readings.push(Reading::new("audio.spectrum", levels.bands.clone()));
    }
    let chosen = levels
        .pitch
        .iter()
        .filter(|(id, _)| measuring.pitch.contains(id));
    readings.extend(chosen.map(|(id, bands)| Reading::new(pitch::name_of(id), bands.clone())));
    readings
}

#[cfg(test)]
mod tests;
