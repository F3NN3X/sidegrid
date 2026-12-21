//! Core Audio on a thread of its own, which owns every COM object. It reads everything when a notification says something
//! changed, applies the acts it is sent, and measures only while it is asked to. The source never waits for this thread: it
//! only hears from it.
use super::capture::{Loopback, Meter};
use super::endpoints::Sound;
use super::notify::{Msg, Waker};
use crate::audio::spectrum::{self, WINDOW};
use crate::audio::{Act, Channel, Kind, Levels, Link, Machine, Measure};
use crate::reading::Stop;
use crate::scale;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::watch;
use windows::Win32::Media::Audio::{
    IMMDeviceEnumerator, IMMNotificationClient, MMDeviceEnumerator,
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
/// A command that waited longer than this is stale, and is not carried out.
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
        let (channels, seen) = watch::channel(None);
        let (levels, heard) = watch::channel(Levels::default());
        let (wake, inbox) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        {
            let (wake, stop) = (wake.clone(), stop.clone());
            std::thread::Builder::new()
                .name("audio-windows".into())
                .spawn(move || run(&channels, &levels, &inbox, &wake, &stop))
                .map_err(|e| Stop::new("thread", e.to_string()))?;
        }
        let (send_to, measure_to) = (Mutex::new(wake.clone()), Mutex::new(wake.clone()));
        Ok(Link {
            channels: seen,
            levels: heard,
            send: Box::new(move |act| {
                let _ = send_to
                    .lock()
                    .map(|w| w.send(Msg::Act(act, Instant::now())));
            }),
            measure: Box::new(move |on| {
                let _ = measure_to.lock().map(|w| w.send(Msg::Measure(on)));
            }),
            guard: Box::new(Guard { stop, wake }),
        })
    }
}

/// What is measured now, and what it needs kept open.
#[derive(Default)]
struct Measuring {
    on: Measure,
    meters: HashMap<String, Meter>,
    loopback: Option<(String, Loopback)>,
    samples: Vec<f32>,
    last: Option<Instant>,
    /// When what could not be opened is tried again, by channel id.
    retry: HashMap<String, Instant>,
    loopback_retry: Option<Instant>,
}

impl Measuring {
    fn levels(&mut self, sound: &Sound, channels: &[Channel]) -> Levels {
        let mut levels = Levels::default();
        if self.on.meters {
            self.meters
                .retain(|id, _| channels.iter().any(|c| &c.id == id));
            for c in channels.iter().filter(|c| c.kind != Kind::App) {
                if !self.meters.contains_key(&c.id) {
                    if self.retry.get(&c.id).is_some_and(|at| *at > Instant::now()) {
                        continue;
                    }
                    let meter =
                        c.id.split_once(':')
                            .and_then(|(_, id)| sound.device(id))
                            .and_then(|d| Meter::open(&d));
                    match meter {
                        Some(meter) => {
                            self.meters.insert(c.id.clone(), meter);
                        }
                        None => {
                            self.retry.insert(c.id.clone(), Instant::now() + RETRY);
                            continue;
                        }
                    }
                }
                // A meter that has died is taken away, and opened anew at the next look.
                match self.meters.get(&c.id).and_then(Meter::peaks) {
                    Some((l, r)) => levels.devices.push((
                        c.id.clone(),
                        scale::meter_of_amplitude(l),
                        scale::meter_of_amplitude(r),
                    )),
                    None => {
                        self.meters.remove(&c.id);
                        self.retry.insert(c.id.clone(), Instant::now() + RETRY);
                    }
                }
            }
        } else {
            self.meters.clear();
            self.retry.clear();
        }
        if self.on.spectrum {
            levels.bands = self.spectrum(sound, channels);
        } else {
            self.loopback = None;
            self.loopback_retry = None;
        }
        levels
    }

    fn spectrum(&mut self, sound: &Sound, channels: &[Channel]) -> Vec<f64> {
        let playing = channels
            .iter()
            .find(|c| c.in_use)
            .and_then(|c| c.id.split_once(':'))
            .map(|(_, id)| id.to_string());
        if self.loopback.as_ref().map(|(id, _)| id) != playing.as_ref() {
            if self.loopback_retry.is_some_and(|at| at > Instant::now()) {
                return Vec::new();
            }
            self.samples.clear();
            self.loopback = playing.and_then(|id| {
                let loopback = Loopback::open(&sound.device(&id)?)?;
                Some((id, loopback))
            });
            self.loopback_retry = self.loopback.is_none().then(|| Instant::now() + RETRY);
        }
        let Some((_, loopback)) = &self.loopback else {
            return Vec::new();
        };
        let before = self.samples.len();
        if !loopback.drain(&mut self.samples) {
            self.loopback = None;
            self.loopback_retry = Some(Instant::now() + RETRY);
            return Vec::new();
        }
        // A loopback sends nothing while nothing plays: the time that went by is silence.
        if self.samples.len() == before {
            let quiet = self.last.map_or(0.0, |t| t.elapsed().as_secs_f32());
            self.samples
                .resize(before + ((quiet * loopback.rate) as usize).min(WINDOW), 0.0);
        }
        self.last = Some(Instant::now());
        let keep = self.samples.len().saturating_sub(WINDOW);
        self.samples.drain(..keep);
        spectrum::bands(&self.samples, loopback.rate)
    }
}

fn run(
    channels: &watch::Sender<Option<Vec<Channel>>>,
    levels: &watch::Sender<Levels>,
    inbox: &Receiver<Msg>,
    wake: &Sender<Msg>,
    stop: &AtomicBool,
) {
    // SAFETY: balanced by the CoUninitialize below, on this same thread.
    if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
        return;
    }
    {
        // SAFETY: the enumerator lives on this thread only, and so does everything taken from it.
        let enumerator: Option<IMMDeviceEnumerator> =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.ok();
        if let Some(enumerator) = enumerator {
            let waker = Waker(wake.clone());
            let client: IMMNotificationClient = waker.clone().into();
            // SAFETY: a COM call on this thread's interface.
            let registered =
                unsafe { enumerator.RegisterEndpointNotificationCallback(&client) }.is_ok();
            let mut sound = Sound::new(enumerator, waker);
            listen(&mut sound, channels, levels, inbox, stop);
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

fn listen(
    sound: &mut Sound,
    channels: &watch::Sender<Option<Vec<Channel>>>,
    levels: &watch::Sender<Levels>,
    inbox: &Receiver<Msg>,
    stop: &AtomicBool,
) {
    let mut measuring = Measuring::default();
    let mut now = sound.read();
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
        match inbox.recv_timeout(wait) {
            Ok(first) => {
                let mut messages = vec![first];
                std::thread::sleep(Duration::from_millis(30));
                messages.extend(inbox.try_iter());
                for message in messages {
                    match message {
                        Msg::Changed => dirty = true,
                        // A level that waited too long is dropped; a mute has an exact value, and is always given.
                        Msg::Act(act, at)
                            if at.elapsed() <= STALE || matches!(act, Act::Mute { .. }) =>
                        {
                            sound.apply(&act);
                            dirty = true;
                        }
                        Msg::Act(..) => {}
                        Msg::Measure(on) => {
                            first_levels |= on != measuring.on && on != Measure::default();
                            measuring.on = on;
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
            let read = sound.read();
            if read != now {
                now = read;
                channels.send_replace(Some(now.clone()));
            }
        }
        if measuring.on != Measure::default() && Instant::now() >= next_level {
            next_level = Instant::now() + LEVEL_EVERY;
            let heard = measuring.levels(sound, &now);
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
