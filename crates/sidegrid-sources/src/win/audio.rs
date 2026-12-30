//! Core Audio on a thread of its own, which owns every COM object. It reads everything when a notification says something
//! changed, applies the acts it is sent, and measures only while it is asked to. The source never waits for this thread: it
//! only hears from it.
use super::capture::{Deaf, Loopback, Meter};
use super::endpoints::Sound;
use super::notify::{Msg, Waker};
use super::{Busy, HUNG};
use crate::audio::average::Average;
use crate::audio::follow::Follow;
use crate::audio::spectrum::{self, WINDOW};
use crate::audio::{Act, Channel, Hears, Kind, Level, Levels, Link, Machine, Measure, No};
use crate::reading::Stop;
use crate::scale;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::watch;
use windows::Win32::Media::Audio::{
    IMMDevice, IMMDeviceEnumerator, IMMNotificationClient, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};

/// How often the levels are measured while they are wanted: 20 a second.
const LEVEL_EVERY: Duration = Duration::from_millis(50);
/// A look at everything even when no notification came, in case one was missed.
const SAFETY: Duration = Duration::from_secs(10);
/// How long to leave a meter or a loopback alone after it could not be opened.
const RETRY: Duration = Duration::from_secs(2);
/// The same for a microphone that Windows' privacy settings keep shut. The user has to go there first.
const RETRY_REFUSED: Duration = Duration::from_secs(30);
/// A volume that waited longer than this is stale, and is not set.
const STALE: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct System;

/// Stops the thread when the link goes. It is not waited for: a call that hangs there holds up nothing here.
struct Guard {
    stop: Arc<AtomicBool>,
    wake: Sender<Msg>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = self.wake.send(Msg::Changed);
    }
}

impl Machine for System {
    fn open(&self) -> Result<Link, Stop> {
        let busy = Busy::new();
        let (channels, seen) = watch::channel(None);
        let (levels, heard) = watch::channel(Levels::default());
        let (wake, inbox) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        {
            let (wake, stop, thread_busy) = (wake.clone(), stop.clone(), busy.clone());
            std::thread::Builder::new()
                .name("audio-windows".into())
                .spawn(move || run(&channels, &levels, &inbox, &wake, &stop, &thread_busy))
                .map_err(|e| Stop::new("thread", e.to_string()))?;
        }
        let (send_to, measure_to) = (Mutex::new(wake.clone()), Mutex::new(wake.clone()));
        Ok(Link {
            channels: seen,
            levels: heard,
            send: Box::new(move |acts, hears| {
                let _ = send_to
                    .lock()
                    .map(|w| w.send(Msg::Acts(acts, Instant::now(), hears)));
            }),
            measure: Box::new(move |on| {
                let _ = measure_to.lock().map(|w| w.send(Msg::Measure(on)));
            }),
            hung: Box::new(move || busy.hung(HUNG)),
            guard: Box::new(Guard { stop, wake }),
        })
    }

    /// It isn't waited for: Windows takes its time to start its settings.
    fn settings(&self) {
        std::thread::spawn(|| super::shell::open("ms-settings:sound"));
    }
}

/// What is measured now, and what it needs kept open. A test has made-up meters and loopbacks.
struct Measuring<M = Meter, L = Loopback> {
    on: Measure,
    meters: HashMap<String, (M, Average)>,
    /// The output that the sound by pitch is of.
    follow: Follow,
    /// The outputs and microphones that are heard, by channel id. One that is followed and chosen too is heard once.
    heard: HashMap<String, Heard<L>>,
    /// When what could not be opened is tried again, by channel id.
    retry: HashMap<String, Instant>,
    heard_retry: HashMap<String, Instant>,
    /// The microphones that Windows' privacy settings keep shut.
    refused: HashSet<String>,
}

/// A device that is heard, and the last of what it played.
struct Heard<L> {
    loopback: L,
    samples: Vec<f32>,
    last: Option<Instant>,
}

impl Heard<Loopback> {
    /// None when the stream is gone.
    fn bands(&mut self) -> Option<Vec<f64>> {
        let before = self.samples.len();
        if !self.loopback.drain(&mut self.samples) {
            return None;
        }
        // A loopback sends nothing while nothing plays: the time that went by is silence.
        if self.samples.len() == before {
            let quiet = self.last.map_or(0.0, |t| t.elapsed().as_secs_f32());
            self.samples.resize(
                before + ((quiet * self.loopback.rate) as usize).min(WINDOW),
                0.0,
            );
        }
        self.last = Some(Instant::now());
        let keep = self.samples.len().saturating_sub(WINDOW);
        self.samples.drain(..keep);
        Some(spectrum::bands(&self.samples, self.loopback.rate))
    }
}

/// The device of a channel, by Windows' own id.
fn device_of(sound: &Sound, channel: &str) -> Option<IMMDevice> {
    let (_, id) = channel.split_once(':')?;
    sound.device(id)
}

impl Measure {
    /// Whether this one's meter is read. To follow the sound, those of all outputs are.
    fn meter_of(&self, channel: &Channel) -> bool {
        match channel.kind {
            Kind::Output => self.meters || self.spectrum,
            Kind::Input => self.meters,
            Kind::App => false,
        }
    }
}

impl<M, L> Measuring<M, L> {
    fn new() -> Self {
        Self {
            on: Measure::default(),
            meters: HashMap::new(),
            follow: Follow::default(),
            heard: HashMap::new(),
            retry: HashMap::new(),
            heard_retry: HashMap::new(),
            refused: HashSet::new(),
        }
    }

    /// Takes another wish, and closes what nobody asks for any more: after the last one no levels are read that would do it.
    fn want(&mut self, on: Measure, channels: &[Channel]) {
        self.on = on;
        let metered = |id: &String| channels.iter().any(|c| c.id == *id && self.on.meter_of(c));
        self.meters.retain(|id, _| metered(id));
        self.retry.retain(|id, _| metered(id));
        if !self.on.spectrum {
            self.follow.forget();
        }
        self.close_others(channels);
    }

    /// The output that is followed, or the one in use before anything was measured.
    fn playing(&self, channels: &[Channel]) -> Option<String> {
        let is_it = |c: &&Channel| match self.follow.id() {
            Some(id) => c.id == id,
            None => c.is_playing(),
        };
        let playing = channels.iter().find(is_it).filter(|_| self.on.spectrum);
        playing.map(|c| c.id.clone())
    }

    /// Closes every device but the output that is followed and those that were chosen, as far as they are there. Gives those.
    /// A microphone that was muted meanwhile is closed too.
    fn close_others(&mut self, channels: &[Channel]) -> Vec<String> {
        let is_heard = |c: &Channel| c.kind != Kind::Input || !c.muted;
        let is_there = |id: &&String| channels.iter().any(|c| c.id == **id && is_heard(c));
        let mut wanted: Vec<String> = self.playing(channels).into_iter().collect();
        for id in self.on.pitch.iter().filter(is_there) {
            if !wanted.contains(id) {
                wanted.push(id.clone());
            }
        }
        self.heard.retain(|id, _| wanted.contains(id));
        self.heard_retry.retain(|id, _| wanted.contains(id));
        self.refused.retain(|id| wanted.contains(id));
        wanted
    }
}

impl Measuring {
    fn levels(&mut self, sound: &Sound, channels: &[Channel]) -> Levels {
        let mut levels = Levels::default();
        if self.on.meters || self.on.spectrum {
            self.meters
                .retain(|id, _| channels.iter().any(|c| &c.id == id));
            for c in channels.iter().filter(|c| self.on.meter_of(c)) {
                if !self.meters.contains_key(&c.id) {
                    if self.retry.get(&c.id).is_some_and(|at| *at > Instant::now()) {
                        continue;
                    }
                    match device_of(sound, &c.id).and_then(|d| Meter::open(&d)) {
                        Some(meter) => {
                            self.meters
                                .insert(c.id.clone(), (meter, Average::default()));
                        }
                        None => {
                            self.retry.insert(c.id.clone(), Instant::now() + RETRY);
                            continue;
                        }
                    }
                }
                // A meter that has died is taken away, and opened anew at the next look.
                let own = self.meters.get_mut(&c.id);
                let read = own.and_then(|(meter, average)| {
                    let (left, right) = meter.peaks()?;
                    Some((left, right, average.add(left, right, Instant::now())))
                });
                match read {
                    Some((left, right, average)) => levels.devices.push(Level {
                        id: c.id.clone(),
                        left: scale::meter_of_amplitude(left),
                        right: scale::meter_of_amplitude(right),
                        db: [left, right].map(scale::amplitude_db),
                        average: scale::meter_of_amplitude(average),
                    }),
                    None => {
                        self.meters.remove(&c.id);
                        self.retry.insert(c.id.clone(), Instant::now() + RETRY);
                    }
                }
            }
        }
        if self.on.spectrum {
            let is_output = |id: &str| {
                let mut all = channels.iter();
                all.any(|c| c.kind == Kind::Output && c.id == id)
            };
            let own = levels.devices.iter().filter(|level| is_output(&level.id));
            let own: Vec<_> = own
                .map(|level| (level.id.as_str(), level.left.max(level.right)))
                .collect();
            let in_use = channels
                .iter()
                .find(|c| c.is_playing())
                .map(|c| c.id.as_str());
            self.follow.look(&own, in_use, Instant::now());
        }
        if !self.on.meters {
            levels.devices.clear();
        }
        self.pitch(sound, channels, &mut levels);
        levels
    }

    /// Hears the output that is followed and those that were chosen, and closes all others.
    fn pitch(&mut self, sound: &Sound, channels: &[Channel], levels: &mut Levels) {
        let playing = self.playing(channels);
        for id in self.close_others(channels) {
            let bands = self.bands(sound, &id).unwrap_or_default();
            if self.on.pitch.contains(&id) {
                levels.pitch.push((id.clone(), bands.clone()));
            }
            if playing.as_ref() == Some(&id) {
                levels.bands = bands;
            }
        }
        levels.refused = !self.refused.is_empty();
    }

    /// None while it can't be heard. It is tried again after a while.
    fn bands(&mut self, sound: &Sound, id: &str) -> Option<Vec<f64>> {
        if !self.heard.contains_key(id) {
            if self
                .heard_retry
                .get(id)
                .is_some_and(|at| *at > Instant::now())
            {
                return None;
            }
            let is_input = id.starts_with("input:");
            let device = device_of(sound, id).ok_or(Deaf::Other);
            let opened = device.and_then(|d| Loopback::open(&d, is_input));
            self.refused.remove(id);
            if is_input && matches!(opened, Err(Deaf::Refused)) {
                self.refused.insert(id.to_string());
            }
            if let Ok(loopback) = opened {
                let heard = Heard {
                    loopback,
                    samples: Vec::new(),
                    last: None,
                };
                self.heard.insert(id.to_string(), heard);
            }
        }
        let bands = self.heard.get_mut(id).and_then(Heard::bands);
        if bands.is_none() {
            self.heard.remove(id);
            let wait = if self.refused.contains(id) {
                RETRY_REFUSED
            } else {
                RETRY
            };
            self.heard_retry
                .insert(id.to_string(), Instant::now() + wait);
        }
        bands
    }
}

fn run(
    channels: &watch::Sender<Option<Vec<Channel>>>,
    levels: &watch::Sender<Levels>,
    inbox: &Receiver<Msg>,
    wake: &Sender<Msg>,
    stop: &AtomicBool,
    busy: &Busy,
) {
    // SAFETY: balanced by the CoUninitialize below, on this same thread.
    if busy
        .call(|| unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) })
        .is_err()
    {
        return;
    }
    {
        // SAFETY: the enumerator lives on this thread only, and so does everything taken from it.
        let enumerator: Option<IMMDeviceEnumerator> = busy
            .call(|| unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) })
            .ok();
        if let Some(enumerator) = enumerator {
            let waker = Waker(wake.clone());
            let client: IMMNotificationClient = waker.clone().into();
            // SAFETY: a COM call on this thread's interface.
            let registered = busy
                .call(|| unsafe { enumerator.RegisterEndpointNotificationCallback(&client) })
                .is_ok();
            let mut sound = Sound::new(enumerator, waker);
            listen(&mut sound, channels, levels, inbox, stop, busy);
            // SAFETY: the same call, undoing the one above, while every object is still alive.
            if registered {
                let _ = unsafe {
                    sound
                        .enumerator
                        .UnregisterEndpointNotificationCallback(&client)
                };
            }
            channels.send_replace(None);
        }
    }
    // SAFETY: pairs the successful CoInitializeEx above; every COM object is dropped by now.
    unsafe { CoUninitialize() };
}

/// Does them one after another, as long as they are wanted, and says how each went. Whether any was done.
fn does(
    acts: &[Act],
    at: Instant,
    hears: Option<Hears>,
    mut apply: impl FnMut(&Act) -> Result<(), No>,
) -> bool {
    let wanted = acts
        .iter()
        .take_while(|act| is_wanted(act, at, hears.as_ref()));
    let went: Vec<_> = wanted.map(&mut apply).collect();
    let is_any = !went.is_empty();
    if let Some(hears) = hears {
        let _ = hears.send(went);
    }
    is_any
}

/// Whether this is still to be done. A volume that waited too long isn't, nor anything else once whoever asked was told that it wasn't
/// done: a microphone would open after that.
fn is_wanted(act: &Act, at: Instant, hears: Option<&Hears>) -> bool {
    match act {
        Act::Level { .. } => at.elapsed() <= STALE,
        _ => hears.is_none_or(|hears| !hears.is_closed()),
    }
}

fn listen(
    sound: &mut Sound,
    channels: &watch::Sender<Option<Vec<Channel>>>,
    levels: &watch::Sender<Levels>,
    inbox: &Receiver<Msg>,
    stop: &AtomicBool,
    busy: &Busy,
) {
    let mut measuring = Measuring::new();
    let mut now = busy.call(|| sound.read());
    channels.send_replace(Some(now.clone()));
    let mut next_level = Instant::now();
    // The first levels after the meters go on are sent even if they equal the last.
    let mut first_levels = false;
    // Everything is read again at this time, measuring or not, to put right what was missed.
    let mut next_look = Instant::now() + SAFETY;
    while !stop.load(Ordering::SeqCst) {
        let until = if measuring.on == Measure::default() {
            next_look
        } else {
            next_level.min(next_look)
        };
        let wait = until.saturating_duration_since(Instant::now());
        let mut dirty = false;
        let received = inbox.recv_timeout(wait);
        match received {
            Ok(first) => {
                let mut messages = vec![first];
                std::thread::sleep(Duration::from_millis(30));
                messages.extend(inbox.try_iter());
                for message in messages {
                    match message {
                        Msg::Changed => dirty = true,
                        Msg::Acts(acts, at, hears) => {
                            let apply = |act: &Act| busy.call(|| sound.apply(act));
                            dirty |= does(&acts, at, hears, apply);
                        }
                        Msg::Measure(on) => {
                            first_levels |= on != measuring.on && on != Measure::default();
                            busy.call(|| measuring.want(on, &now));
                        }
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if Instant::now() >= next_look {
            next_look = Instant::now() + SAFETY;
            dirty = true;
        }
        if dirty {
            let read = busy.call(|| sound.read());
            if read != now {
                now = read;
                channels.send_replace(Some(now.clone()));
            }
        }
        if measuring.on != Measure::default() && Instant::now() >= next_level {
            next_level = Instant::now() + LEVEL_EVERY;
            let heard = busy.call(|| measuring.levels(sound, &now));
            if std::mem::take(&mut first_levels) {
                levels.send_replace(heard);
            } else {
                levels.send_if_modified(|was| {
                    if *was == heard {
                        return false;
                    }
                    *was = heard;
                    true
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    #[test]
    fn what_was_given_up_is_not_done_later() {
        let mute = Act::Mute {
            id: "input:m".into(),
            muted: false,
            by: crate::audio::By::Back,
        };
        let level = Act::Level {
            id: "input:m".into(),
            level: 5,
        };
        let now = Instant::now();
        let (hears, heard) = tokio::sync::oneshot::channel();
        assert!(is_wanted(&mute, now, Some(&hears)) && is_wanted(&mute, now, None));
        drop(heard);
        assert!(!is_wanted(&mute, now, Some(&hears)));
        assert!(is_wanted(&level, now, Some(&hears)), "nobody waits for it");

        // Whoever asked gives up while the first of two microphones takes its time.
        let (hears, heard) = tokio::sync::oneshot::channel();
        let (mut heard, mut done) = (Some(heard), 0);
        does(&[mute.clone(), mute], now, Some(hears), |_| {
            heard.take();
            done += 1;
            Ok(())
        });
        assert_eq!(done, 1);
    }

    /// Made-up meters and loopbacks: what is dropped is closed, and no device is opened.
    #[test]
    fn what_nobody_asks_for_any_more_is_closed_at_once() {
        let output = |id: &str, in_use| Channel {
            id: id.into(),
            name: String::new(),
            kind: Kind::Output,
            level: 0,
            muted: false,
            in_use,
            for_calls: in_use,
        };
        let channels = [output("a", true), output("b", false), output("c", false)];
        let (meter, loopback) = (Rc::new(()), Rc::new(()));
        let mut measuring = Measuring::<Rc<()>, Rc<()>>::new();
        let pitch = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();
        let all = Measure {
            meters: true,
            spectrum: true,
            pitch: pitch(&["b", "c"]),
        };
        measuring.want(all.clone(), &channels);
        for id in ["a", "b", "c"] {
            let heard = Heard {
                loopback: loopback.clone(),
                samples: Vec::new(),
                last: None,
            };
            measuring.heard.insert(id.into(), heard);
            let own = (meter.clone(), Average::default());
            measuring.meters.insert(id.into(), own);
        }
        let open = || {
            (
                Rc::strong_count(&meter) - 1,
                Rc::strong_count(&loopback) - 1,
            )
        };
        let mut on = all.clone();
        measuring.want(on.clone(), &channels);
        assert_eq!(open(), (3, 3), "all of it is wanted");
        on.pitch = pitch(&["b"]);
        measuring.want(on.clone(), &channels);
        assert_eq!(open(), (3, 2), "one that was chosen isn't any more");
        on.meters = false;
        measuring.want(on.clone(), &channels);
        assert_eq!(open(), (3, 2), "the sound is followed by the meters");
        on.spectrum = false;
        measuring.want(on, &channels);
        assert_eq!(open(), (0, 1), "nothing is followed");
        measuring.want(Measure::default(), &channels);
        assert_eq!(open(), (0, 0), "nobody looks");

        // A microphone that is muted is closed though it is still asked for.
        let mut mic = output("input:m", false);
        mic.kind = Kind::Input;
        measuring.want(
            Measure {
                pitch: pitch(&["input:m"]),
                ..Measure::default()
            },
            std::slice::from_ref(&mic),
        );
        let heard = Heard {
            loopback: loopback.clone(),
            samples: Vec::new(),
            last: None,
        };
        measuring.heard.insert("input:m".into(), heard);
        measuring.close_others(std::slice::from_ref(&mic));
        assert_eq!(open(), (0, 1));
        mic.muted = true;
        measuring.close_others(&[mic]);
        assert_eq!(open(), (0, 0));
    }
}
