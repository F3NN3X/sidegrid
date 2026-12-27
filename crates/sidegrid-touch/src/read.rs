//! The thread that reads one touchscreen: finds it, says what its fingers do, and finds it again when it was gone. Whatever goes wrong ends
//! every finger, and none of them goes up by that: a finger that goes up has pressed something.
use crate::{Finger, Is, Mapping, NotOpen, State, Told, Touchscreens, descriptor};
use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use touch_core::hid::{self, Kind, ReportDescriptor};
use touch_core::touch::Layout;
use touch_core::{CalPoint, GestureConfig, Output, PanelConfig, Pipeline, PointerKind, Rotation};

pub(crate) const NONE: &str = "What is plugged in there doesn't say that it is a touchscreen.";
const POINTS: &str = "The four points it was set right with don't fit. Set them again.";
const NOISE: &str = "The touchscreen sends nothing that can be read.";
const FAILED: &str = "Reading the touchscreen failed. It is tried again in a minute.";

/// The longest it waits for a report, and so the longest until it hears that it is to end.
const WAIT: Duration = Duration::from_millis(100);
/// How long until it looks for one that is gone, for one that couldn't be opened, and after a fault of ours.
const SOON: Duration = Duration::from_secs(1);
const LATER: Duration = Duration::from_secs(5);
const LAST: Duration = Duration::from_secs(60);
/// A touchscreen reports about a hundred times a second as long as a finger is on it, also one that lies still.
const SILENT: Duration = Duration::from_secs(2);
/// How often the time is told while a finger is there that says nothing, and how long that goes on after the last one went.
const TELLS: Duration = Duration::from_millis(20);
const AFTER: Duration = Duration::from_millis(100);
/// The longest a reader waits for the one before it to let its touchscreen go.
const MOMENT: Duration = Duration::from_secs(1);
/// So many times nothing at all in no time is a device that fails, and would take a whole core.
const EMPTY: u32 = 200;
/// No touchscreen says more fingers than this in one report.
const MOST: i64 = 64;
/// Two of the four points that are no further apart than this, as a share of the whole, are the same place.
const SAME: f32 = 0.01;
/// The library works in px. With these its numbers are shares of the whole, whatever the display is like.
const WHOLE: f32 = 10_000.0;

#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Life {
    Reads,
    /// It was told to end.
    Ends,
    /// The device is free.
    Gone,
}

struct Steer {
    mapping: Mutex<Mapping>,
    life: Mutex<Life>,
    changes: Condvar,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Steer {
    /// Whether it is to end, asked for as long as this.
    fn ends_within(&self, wait: Duration) -> bool {
        self.is_within(Life::Ends, wait)
    }

    fn is_within(&self, life: Life, wait: Duration) -> bool {
        let now = lock(&self.life);
        let waited = self
            .changes
            .wait_timeout_while(now, wait, |now| *now < life);
        *waited.unwrap_or_else(PoisonError::into_inner).0 >= life
    }

    fn set(&self, life: Life) {
        let mut now = lock(&self.life);
        if *now < life {
            *now = life;
        }
        drop(now);
        self.changes.notify_all();
    }
}

/// Reads until it is dropped. The device is free a moment after that.
pub struct Reader(Arc<Steer>);

impl Reader {
    /// `hear` is called on the thread that reads, so it must be quick. `before` are those that this takes the place of: they are told to
    /// end at once, and nothing is opened until they have, or a moment has gone by.
    pub fn start<'a>(
        screens: Arc<dyn Touchscreens>,
        port: String,
        mapping: Mapping,
        before: impl IntoIterator<Item = &'a Self>,
        hear: impl Fn(Told) + Send + 'static,
    ) -> std::io::Result<Self> {
        let steer = Arc::new(Steer {
            mapping: Mutex::new(mapping),
            life: Mutex::new(Life::Reads),
            changes: Condvar::new(),
        });
        let own = Arc::clone(&steer);
        let before = before.into_iter().map(|before| Arc::clone(&before.0));
        let before: Vec<_> = before.collect();
        before.iter().for_each(|before| before.set(Life::Ends));
        let thread = std::thread::Builder::new().name("touchscreen".into());
        thread.spawn(move || {
            for before in before {
                before.is_within(Life::Gone, MOMENT);
            }
            if !own.ends_within(Duration::ZERO) {
                run(screens.as_ref(), &port, &own, &hear);
            }
            own.set(Life::Gone);
        })?;
        Ok(Self(steer))
    }

    /// From here on the glass lies like this.
    pub fn map(&self, mapping: Mapping) {
        *lock(&self.0.mapping) = mapping;
    }

    /// Tells it to end, and doesn't wait for that.
    pub fn stop(&self) {
        self.0.set(Life::Ends);
    }

    /// Ends it, and comes back when the device is free, or after a moment.
    pub fn end(self) {
        self.stop();
        self.0.is_within(Life::Gone, MOMENT);
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run(screens: &dyn Touchscreens, port: &str, steer: &Steer, hear: &dyn Fn(Told)) {
    let mut said = None;
    loop {
        let read = || read(screens, port, steer, hear, &mut said);
        let (state, again) = match catch_unwind(AssertUnwindSafe(read)) {
            Ok(None) => return,
            Ok(Some(NotOpen::Missing)) => (State::Missing, SOON),
            Ok(Some(NotOpen::Wrong(why))) => (State::Wrong(why), LATER),
            Err(_) => (State::Wrong(FAILED.into()), LAST),
        };
        if said.as_ref() != Some(&state) {
            hear(Told::State(state.clone()));
            said = Some(state);
        }
        if steer.ends_within(again) {
            return;
        }
    }
}

fn config(mapping: &Mapping) -> PanelConfig {
    let px = |share: f32| share * (WHOLE - 1.0);
    let point = |point: crate::Point| CalPoint {
        touch: point.touch,
        panel: point.at.map(px),
    };
    PanelConfig {
        width_px: WHOLE as u32,
        height_px: WHOLE as u32,
        rotation: match mapping.turn {
            90 => Rotation::R90,
            180 => Rotation::R180,
            270 => Rotation::R270,
            _ => Rotation::R0,
        },
        flip_x: mapping.flip_x,
        flip_y: mapping.flip_y,
        calibration: mapping.points.map(|points| points.map(point)),
    }
}

/// Whether two of the points are one place, on the glass or on the display. The library would have every finger come down there.
fn has_same(mapping: &Mapping) -> bool {
    let is_same = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) <= SAME;
    let points = mapping.points.iter().flatten().enumerate();
    points.clone().any(|(i, one)| {
        let mut others = points.clone().skip(i + 1);
        others.any(|(_, other)| is_same(one.touch, other.touch) || is_same(one.at, other.at))
    })
}

/// Whether a report is one of touches and all there. What is missing would be read as nothing, and so as a finger that went up.
fn is_whole(about: &ReportDescriptor, layout: &Layout, report: &[u8]) -> bool {
    let (id, payload) = about.split(report);
    let Some(touches) = layout.reports.get(&id) else {
        return false;
    };
    let count = touches.contact_count;
    let count = count.map_or(0, |(field, i)| about.fields[field].read(payload, i));
    report.len() >= about.report_len(Kind::Input, id) && (0..=MOST).contains(&count)
}

fn fingers(outputs: Vec<Output>) -> Vec<Finger> {
    let outputs = outputs.into_iter();
    let one = |output| match output {
        Output::Pointer(at) => Some(Finger {
            id: at.id,
            is: match at.kind {
                PointerKind::Down => Is::Down,
                PointerKind::Move => Is::Move,
                PointerKind::Up => Is::Up,
            },
            x: at.x / (WHOLE - 1.0),
            y: at.y / (WHOLE - 1.0),
        }),
        // What fingers mean is read by the page, for these as for any other.
        Output::Gesture(_) | Output::Ignored { .. } => None,
    };
    outputs.filter_map(one).collect()
}

/// Reads it as long as it is there. None when it is to end, or else why it doesn't go on.
fn read(
    screens: &dyn Touchscreens,
    port: &str,
    steer: &Steer,
    hear: &dyn Fn(Told),
    said: &mut Option<State>,
) -> Option<NotOpen> {
    let mut reports = match screens.open(port) {
        Ok(reports) => reports,
        Err(why) => return Some(why),
    };
    let wrong = |why: &str| Some(NotOpen::Wrong(why.into()));
    if !descriptor::is_small(reports.descriptor()) {
        return wrong(NONE);
    }
    let Ok(about) = hid::parse(reports.descriptor()) else {
        return wrong(NONE);
    };
    let layout = Layout::from_descriptor(&about);
    // How many fingers one report has is said in it, but not by every device.
    let is_many = |fingers: usize| fingers > MOST as usize;
    let mut each = layout.reports.values();
    if layout.reports.is_empty() || each.any(|report| is_many(report.slots.len())) {
        return wrong(NONE);
    }
    let mut mapping = lock(&steer.mapping).clone();
    let gestures = GestureConfig::default();
    if has_same(&mapping) {
        return wrong(POINTS);
    }
    let Ok(mut pipeline) = Pipeline::new(about.clone(), &config(&mapping), &gestures) else {
        return wrong(POINTS);
    };
    let connected = || hear(Told::State(State::Connected));
    connected();
    *said = Some(State::Connected);
    let (began, mut heard, mut empty) = (reports.began(), Instant::now(), 0);
    // The time that was told last, and until when it is told though no finger is there. Not until it is that late: this may be late itself.
    let (mut told, mut ends) = (Duration::ZERO, Duration::ZERO);
    // Those that whoever hears of them has, and those that nobody has any more though they may still be on the glass.
    let (mut down, mut stale) = (HashSet::new(), HashSet::new());
    while !steer.ends_within(Duration::ZERO) {
        let now = lock(&steer.mapping).clone();
        let is_lost = !down.is_empty() && heard.elapsed() > SILENT;
        if now != mapping || is_lost {
            // The library goes on having them, so it says when they are lifted: until then they are nothing. As new ones they would come
            // down where nobody touched it, and press that when they go.
            stale.extend(down.drain());
            if has_same(&now) || pipeline.reconfigure(&config(&now), &gestures).is_err() {
                return wrong(POINTS);
            }
            mapping = now;
            connected();
        }
        let asked = Instant::now();
        let is_there = !down.is_empty() || told < ends;
        let wait = if is_there { TELLS } else { WAIT };
        let report = match reports.next(wait) {
            Ok(report) => report,
            Err(why) => return Some(why),
        };
        let Some(report) = report else {
            let is_early = asked.elapsed() < Duration::from_millis(1);
            empty = if is_early { empty + 1 } else { 0 };
            if empty > EMPTY {
                return wrong(NOISE);
            }
            if is_there && !is_early {
                // Waiting can take longer than that, and then something may have come since.
                let until = Instant::now().min(asked + wait);
                told = until.saturating_duration_since(began);
                hear(Told::At(told));
            }
            continue;
        };
        empty = 0;
        let at = report.at.saturating_duration_since(began);
        if !is_whole(&about, &layout, &report.bytes) {
            if is_there {
                told = at;
                hear(Told::At(at));
            }
            continue;
        }
        heard = Instant::now();
        let mut fingers = fingers(pipeline.feed(at, &report.bytes));
        fingers.retain(|finger| {
            let is_stale = stale.contains(&finger.id);
            if is_stale && finger.is == Is::Up {
                stale.remove(&finger.id);
            }
            !is_stale
        });
        if is_there || !fingers.is_empty() {
            told = at;
            hear(Told::At(at));
        }
        for finger in &fingers {
            ends = at + AFTER;
            match finger.is {
                Is::Up => _ = down.remove(&finger.id),
                _ => _ = down.insert(finger.id),
            }
        }
        if !fingers.is_empty() {
            hear(Told::Fingers(fingers));
        }
    }
    None
}
