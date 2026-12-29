//! `/api/panel`: the fingers on a display's own touchscreen, read over USB, for the page of that display. A touchscreen is open only as long
//! as its display has a panel and a page of it is there. `/api/touchscreens` says which there are.
use super::answer::{Answer, Wrong, json};
use super::live::{goes_on, too_many};
use super::patient::Writing;
use super::setup::Setups;
use super::several::{One, Several};
use super::{Shared, table};
use crate::displays::{Caller, known};
use crate::{clock, log};
use axum::extract::{ConnectInfo, Extension, State};
use axum::http::StatusCode;
use futures_util::stream;
use serde_json::{Value, json as value};
use sidegrid_formats::types::TouchPanel;
use sidegrid_sources::Host;
use sidegrid_touch::{
    Finger, Found, Is, Mapping, NotOpen, Point, Reader, Reports, State as Goes, Told, Touchscreens,
};
use std::collections::HashMap;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::{Instant, sleep, sleep_until};

type App = State<Arc<Shared>>;

/// The most pages of one display that wait for its fingers.
const MOST_PAGES: usize = 4;
/// What waits for a page that takes nothing. With more it has missed too much, and every finger ends.
const MOST_WAITING: usize = 500;
/// A finger that goes along is told once in so much of its own time to a page that is late, and not every place it was at.
const APART: Duration = Duration::from_millis(50);
/// How often it is looked whether the display's panel is another one, or none.
const LOOK: Duration = Duration::from_secs(1);
/// It says something at least this often.
const EVERY: Duration = Duration::from_secs(10);
/// A page that is loaded again is back sooner, and finds the touchscreen still open.
const STAYS: Duration = Duration::from_secs(3);

/// A display's `panel`.
#[derive(Clone, PartialEq)]
pub(super) struct Panel {
    pub port: String,
    /// The numbers of the one it was set up with. None: whichever is there.
    usb: Option<String>,
    mapping: Mapping,
    size: [Option<f64>; 2],
    /// Those it can be, while a set-up finds out which. All of them are read until one is touched. Otherwise none.
    among: Vec<One>,
    /// The settings say that none is read.
    is_off: bool,
}

/// Whether touchscreens are read at all.
pub(super) fn reads(shared: &Shared) -> bool {
    shared.values.setting("touch.read") != Some(Value::Bool(false))
}

/// None when there is none, or none that can be read: then nothing is opened. While its touch is set up that says which.
fn panel_of(shared: &Shared, display: &str) -> Option<Panel> {
    let its = || {
        let all = shared.displays.all();
        panel_from(&all.iter().find(|one| one["id"] == display)?["panel"])
    };
    let mut panel = shared.panels.setups.panel(display).unwrap_or_else(its)?;
    panel.is_off = !reads(shared);
    Some(panel)
}

pub(super) fn panel_from(panel: &Value) -> Option<Panel> {
    serde_json::from_value::<TouchPanel>(panel.clone()).ok()?;
    let share = |of: &Value, i: usize| of[i].as_f64().unwrap_or_default() as f32;
    let point = |i: usize| {
        let [touch, at] = [&panel["points"][i]["touch"], &panel["points"][i]["at"]];
        Point {
            touch: [share(touch, 0), share(touch, 1)],
            at: [share(at, 0), share(at, 1)],
        }
    };
    Some(Panel {
        port: panel["port"].as_str()?.to_string(),
        usb: panel["usb"].as_str().map(str::to_string),
        mapping: Mapping {
            turn: panel["turn"].as_u64().unwrap_or_default() as u16,
            flip_x: panel["flipX"] == true,
            flip_y: panel["flipY"] == true,
            points: panel["points"].is_array().then(|| [0, 1, 2, 3].map(point)),
        },
        size: ["width", "height"].map(|key| panel[key].as_f64()),
        among: Vec::new(),
        is_off: false,
    })
}

impl Panel {
    fn of(One { port, usb }: &One) -> Self {
        Self {
            port: port.clone(),
            usb: Some(usb.clone()),
            mapping: Mapping::default(),
            size: [None; 2],
            among: Vec::new(),
            is_off: false,
        }
    }

    /// Any of these, as they are. None when there is none.
    fn of_several(among: Vec<One>) -> Option<Self> {
        let first = Self::of(among.first()?);
        Some(Self {
            usb: None,
            among,
            ..first
        })
    }

    pub(super) fn is_at(&self, port: &str) -> bool {
        self.port == port || self.among.iter().any(|one| one.port == port)
    }

    /// Whether both are the same touchscreen, as far as is known.
    fn is_same(&self, other: &Self) -> bool {
        let is_other = matches!((&self.usb, &other.usb), (Some(own), Some(its)) if own != its);
        self.port == other.port && !is_other
    }
}

/// Those there are, but the one at a place is only opened when it is the one that was set up there.
pub(super) struct Only {
    screens: Arc<dyn Touchscreens>,
    usb: Usb,
}

/// Which numbers it has to have.
enum Usb {
    These(String),
    /// Those of the panel, as that is by then.
    Of(Arc<Line>),
}

impl Only {
    pub fn one(screens: Arc<dyn Touchscreens>, usb: String) -> Self {
        let usb = Usb::These(usb);
        Self { screens, usb }
    }
}

impl Touchscreens for Only {
    fn all(&self) -> Result<Vec<Found>, String> {
        self.screens.all()
    }

    fn open(&self, port: &str) -> Result<Box<dyn Reports>, NotOpen> {
        let usb = match &self.usb {
            Usb::These(usb) => Some(usb.clone()),
            Usb::Of(line) => lock(&line.now).usb.clone(),
        };
        let Some(usb) = usb else {
            return self.screens.open(port);
        };
        let all = self.all().map_err(NotOpen::Wrong)?;
        let own = all.iter().find(|one| one.port == port);
        if own.ok_or(NotOpen::Missing)?.usb != usb {
            let say = "Another touchscreen is plugged in there. Set up touch again.";
            return Err(NotOpen::Wrong(say.into()));
        }
        self.screens.open(port)
    }
}

pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a finger did, and when: of places that were put together the last and the first.
struct Did {
    finger: Finger,
    at: Duration,
    since: Duration,
}

/// What a page wasn't told yet.
#[derive(Default)]
struct Waits {
    /// It comes before the fingers: with it all that were there are gone.
    state: Option<Value>,
    fingers: Vec<Did>,
    /// Nothing else was until then.
    at: Option<Duration>,
}

#[derive(Default)]
struct Page {
    waits: Mutex<Waits>,
    news: Notify,
}

impl Page {
    fn state(&self, state: Option<Value>) {
        *lock(&self.waits) = Waits {
            state,
            ..Waits::default()
        };
        self.news.notify_one();
    }

    fn at(&self, at: Duration) {
        lock(&self.waits).at = Some(at);
        self.news.notify_one();
    }

    fn fingers(&self, fingers: &[Finger], at: Duration, now: Option<Value>) {
        let mut waits = lock(&self.waits);
        // The time alone can have been told already.
        waits.at = Some(at);
        for &finger in fingers {
            let mut all = waits.fingers.iter();
            let before = all.rposition(|did| did.finger.id == finger.id);
            let before = before.filter(|&i| {
                let last = &waits.fingers[i];
                let is_move = last.finger.is == Is::Move && finger.is == Is::Move;
                is_move && at.saturating_sub(last.since) < APART
            });
            // Only where it is now counts. It goes to the end, so that nothing is told before what was earlier.
            let since = before.map_or(at, |i| waits.fingers.remove(i).since);
            waits.fingers.push(Did { finger, at, since });
        }
        let is_late = waits.fingers.len() > MOST_WAITING;
        drop(waits);
        if is_late {
            self.state(now);
        } else {
            self.news.notify_one();
        }
    }

    fn take(&self) -> Vec<Value> {
        let Waits { state, fingers, at } = std::mem::take(&mut *lock(&self.waits));
        let ms = |at: Duration| at.as_millis() as u64;
        let word = |is| match is {
            Is::Down => "down",
            Is::Move => "move",
            Is::Up => "up",
        };
        let one = |Did { finger: f, at, .. }| value!({ "id": f.id, "is": word(f.is), "x": f.x, "y": f.y, "ms": ms(at) });
        let fingers: Vec<_> = fingers.into_iter().map(one).collect();
        let fingers = at.map(|at| value!({ "fingers": fingers, "ms": ms(at) }));
        state.into_iter().chain(fingers).collect()
    }
}

/// What one touchscreen says now, and who hears it: the page that was opened last. Two would press everything twice.
pub(super) struct Line {
    display: String,
    now: Mutex<Now>,
}

struct Now {
    /// Counts the readers: what one says that another took the place of is dropped.
    turn: u64,
    state: Option<Goes>,
    /// Another display has the touchscreen, as while its touch is set up with it. This one waits, and has it again after that.
    is_lent: bool,
    /// None is read now, as the settings say.
    is_off: bool,
    /// What the touchscreen there was last, and since when, in milliseconds since 1970. It stays when another reader looks at the same one.
    was: Option<(Goes, u64)>,
    /// When what it says next was, by its own clock.
    at: Duration,
    size: [Option<f64>; 2],
    /// As the panel has it: whoever opens the touchscreen again asks for it.
    usb: Option<String>,
    pages: Vec<Arc<Page>>,
}

impl Now {
    /// As `WirePanel`. None as long as nothing is known.
    fn told(&self) -> Option<Value> {
        if self.is_off {
            return Some(value!({ "state": "off" }));
        }
        if self.is_lent {
            return Some(value!({ "state": "elsewhere" }));
        }
        let mut told = self.how()?;
        for (key, size) in ["width", "height"].into_iter().zip(self.size) {
            if let Some(size) = size {
                told[key] = size.into();
            }
        }
        Some(told)
    }

    /// The state, and when that began of one that can't be read.
    fn how(&self) -> Option<Value> {
        let own = self.state.as_ref()?;
        let mut told = state(own);
        if let Some((was, since)) = &self.was
            && was == own
            && *own != Goes::Connected
        {
            told["since"] = (*since).into();
        }
        Some(told)
    }

    fn tell(&self) {
        if let Some(page) = self.pages.last() {
            page.state(self.told());
        }
    }
}

fn state(state: &Goes) -> Value {
    match state {
        Goes::Connected => value!({ "state": "connected" }),
        Goes::Missing => value!({ "state": "missing" }),
        Goes::Wrong(why) => value!({ "state": "wrong", "why": why }),
    }
}

impl Line {
    pub fn hear(&self, turn: u64, told: Told) {
        let mut now = lock(&self.now);
        if now.turn != turn {
            return;
        }
        match told {
            Told::State(state) => {
                if now.state.as_ref() != Some(&state) {
                    let display = &self.display;
                    log::say(&format!("the touchscreen of {display}: {state:?}"));
                }
                if now.was.as_ref().map(|(was, _)| was) != Some(&state) {
                    now.was = Some((state.clone(), clock::millis()));
                }
                now.state = Some(state);
                now.tell();
            }
            Told::At(at) => {
                now.at = at;
                if let Some(page) = now.pages.last() {
                    page.at(at);
                }
            }
            Told::Fingers(fingers) => {
                if let Some(page) = now.pages.last() {
                    page.fingers(&fingers, now.at, now.told());
                }
            }
        }
    }
}

struct Running {
    panel: Panel,
    /// None: another display has the touchscreen.
    reader: Option<Reader>,
    /// Instead of that: several are read, until one of them is touched.
    several: Option<Several>,
    /// Those of several that were told to end: whoever is read next waits for them.
    ending: Vec<Reader>,
    line: Arc<Line>,
}

/// The touchscreens that are read, by the display they are of.
pub struct Panels {
    screens: Arc<dyn Touchscreens>,
    running: Mutex<HashMap<String, Running>>,
    pub(super) setups: Setups,
}

impl Panels {
    pub fn new(screens: Arc<dyn Touchscreens>) -> Arc<Self> {
        Arc::new(Self {
            screens,
            running: Mutex::default(),
            setups: Setups::default(),
        })
    }

    /// `before` is the reader that this one takes the place of. `is_other`: the touchscreen is another one than before.
    fn read(
        &self,
        panel: &Panel,
        line: &Arc<Line>,
        before: &[Reader],
        is_other: bool,
    ) -> std::io::Result<Reader> {
        let turn = {
            let mut now = lock(&line.now);
            (now.turn, now.size) = (now.turn + 1, panel.size);
            (now.is_lent, now.is_off) = (false, false);
            now.usb.clone_from(&panel.usb);
            // One that is gone doesn't come back by another reader: it is so until this one says something else.
            if is_other {
                (now.state, now.was) = (None, None);
            }
            now.turn
        };
        let own = Arc::clone(line);
        let screens = Arc::new(Only {
            screens: Arc::clone(&self.screens),
            usb: Usb::Of(Arc::clone(line)),
        });
        let hear = move |told| own.hear(turn, told);
        let (port, mapping) = (panel.port.clone(), panel.mapping.clone());
        Reader::start(screens, port, mapping, before, hear)
    }

    /// Has this display's touchscreen read as its panel says now, for one more page. None when it has too many.
    fn enter(&self, display: &str, panel: Panel) -> Result<Arc<Page>, Wrong> {
        let takes = self.is_set_up(display);
        // Held until the page is in it: whoever tidies up in between would take it away.
        let mut running = lock(&self.running);
        running.entry(display.to_string()).or_insert_with(|| {
            let now = Now {
                turn: 0,
                state: None,
                is_lent: false,
                is_off: false,
                was: None,
                at: Duration::ZERO,
                size: panel.size,
                usb: panel.usb.clone(),
                pages: Vec::new(),
            };
            let line = Arc::new(Line {
                display: display.to_string(),
                now: Mutex::new(now),
            });
            Running {
                panel: panel.clone(),
                reader: None,
                several: None,
                ending: Vec::new(),
                line,
            }
        });
        if let Err(why) = self.put(&mut running, display, &panel, takes) {
            tidy(&mut running, display);
            return Err(why);
        }
        let own = running.get(display).ok_or_else(Wrong::failed)?;
        let mut now = lock(&own.line.now);
        if now.pages.len() >= MOST_PAGES {
            return Err(too_many(MOST_PAGES));
        }
        if let Some(before) = now.pages.last() {
            before.state(Some(value!({ "state": "elsewhere" })));
        }
        let page = Arc::new(Page::default());
        now.pages.push(Arc::clone(&page));
        now.tell();
        Ok(page)
    }

    /// Whether a touchscreen is read for it because its touch is set up now.
    fn is_set_up(&self, display: &str) -> bool {
        matches!(self.setups.panel(display), Some(Some(_)))
    }

    /// The panel of a display that is read is like this now.
    fn set(&self, display: &str, panel: &Panel) -> Result<(), Wrong> {
        let takes = self.is_set_up(display);
        self.put(&mut lock(&self.running), display, panel, takes)
    }

    /// A touchscreen has one reader: the display whose touch is set up with it gets it (`takes`), and any other waits until it is free. Of
    /// two that are set up with the same one, the first keeps it.
    fn put(
        &self,
        running: &mut HashMap<String, Running>,
        display: &str,
        panel: &Panel,
        takes: bool,
    ) -> Result<(), Wrong> {
        let has_it = |(id, one): &(&String, &mut Running)| *id != display && one.holds(panel);
        if panel.is_off {
            if let Some(one) = running.get_mut(display) {
                one.panel = panel.clone();
                // It ends by itself: nobody waits for the device now.
                one.off();
            }
            return Ok(());
        }
        if let Some(one) = running.get_mut(display) {
            one.settle(panel);
        }
        if running
            .get(display)
            .is_none_or(|one| one.is_done_with(panel))
        {
            return Ok(());
        }
        if !panel.among.is_empty() {
            return self.any(running, display, panel);
        }
        let mut before = Vec::new();
        if let Some((id, other)) = running.iter_mut().find(has_it) {
            let is_heard = !lock(&other.line.now).pages.is_empty();
            if !is_heard || (takes && !self.is_set_up(id)) {
                before = other.lend();
            } else if let Some(one) = running.get_mut(display) {
                one.panel = panel.clone();
                one.lend();
                return Ok(());
            }
        }
        let Some(one) = running.get_mut(display) else {
            return Ok(());
        };
        let is_same = one.panel.is_same(panel);
        // What was wrong with one says nothing of whichever is there.
        let is_other = !is_same || one.panel.usb != panel.usb;
        if let Some(reader) = one
            .reader
            .as_ref()
            .filter(|_| is_same && one.line_is_read())
        {
            reader.map(panel.mapping.clone());
            let mut now = lock(&one.line.now);
            now.size = panel.size;
            now.usb.clone_from(&panel.usb);
            now.tell();
        } else {
            before.extend(one.release());
            let reader = self.read(panel, &one.line, &before, is_other);
            one.reader = Some(reader.map_err(|_| Wrong::failed())?);
            lock(&one.line.now).tell();
        }
        one.panel = panel.clone();
        Ok(())
    }

    /// Reads all of these for a display, until one of them is touched.
    fn any(
        &self,
        running: &mut HashMap<String, Running>,
        display: &str,
        panel: &Panel,
    ) -> Result<(), Wrong> {
        // What another display has now, or finds out at this moment, is that one's.
        let is_free = |one: &&One| {
            !running
                .iter()
                .any(|(id, other)| id != display && other.holds(&Panel::of(one)))
        };
        let free: Vec<_> = panel.among.iter().filter(is_free).cloned().collect();
        let Some(one) = running.get_mut(display) else {
            return Ok(());
        };
        let before = one.release();
        let turn = {
            let mut now = lock(&one.line.now);
            (now.turn, now.size, now.usb) = (now.turn + 1, [None; 2], None);
            (now.is_lent, now.is_off) = (free.is_empty(), false);
            (now.state, now.was) = (None, None);
            now.tell();
            now.turn
        };
        one.panel = panel.clone();
        if !free.is_empty() {
            let several = Several::start(&self.screens, &one.line, turn, &free, &before);
            one.several = Some(several.map_err(|_| Wrong::failed())?);
        }
        Ok(())
    }

    /// Those of these that can be read for a display whose touch is set up: they are plugged in and have the driver, and no other display has
    /// one of them or is set up with it. None is opened for this.
    pub(super) fn free_ones(
        &self,
        display: &str,
        displays: &[Value],
        ports: &[String],
    ) -> Option<Panel> {
        let all = self.screens.all().unwrap_or_default();
        let is_had = |one: &Found| {
            let others = displays.iter().filter(|other| other["id"] != display);
            others.map(|other| &other["panel"]).any(|panel| {
                panel["port"] == one.port && (panel["usb"].is_null() || panel["usb"] == one.usb)
            })
        };
        let is_free = |one: &Found| {
            one.is_ready
                && ports.contains(&one.port)
                && !is_had(one)
                && !self.setups.has(display, &one.port)
        };
        let free = all.into_iter().filter(is_free);
        let one = |Found { port, usb, .. }| One { port, usb };
        Panel::of_several(free.map(one).collect())
    }

    /// Where the touchscreen is that a finger on this display is on. None: none is read.
    pub(super) fn touched(&self, display: &str) -> Option<String> {
        let running = lock(&self.running);
        let one = running.get(display)?;
        match &one.several {
            Some(several) => several.touched(),
            None => one.reader.as_ref().map(|_| one.panel.port.clone()),
        }
    }

    /// Lets every touchscreen go. They are free when this comes back.
    pub(super) fn off(&self) {
        let readers = lock(&self.running)
            .values_mut()
            .flat_map(Running::off)
            .collect();
        end_all(readers);
    }

    /// Lets the touchscreen of this display go. It is free when this comes back.
    pub(super) fn free(&self, display: &str) {
        let one = lock(&self.running).remove(display);
        end_all(one.map(|mut one| one.release()).unwrap_or_default());
    }

    /// Lets those go that were read to find out which one it is.
    pub(super) fn end_several(&self, display: &str) {
        if let Some(one) = lock(&self.running).get_mut(display) {
            one.end_several();
        }
    }

    fn has(&self, display: &str, page: &Arc<Page>) -> bool {
        let running = lock(&self.running);
        let is_its = |one: &Running| {
            lock(&one.line.now)
                .pages
                .iter()
                .any(|p| Arc::ptr_eq(p, page))
        };
        running.get(display).is_some_and(is_its)
    }

    /// Lets a touchscreen go that nobody hears.
    fn tidy(&self, display: &str) {
        tidy(&mut lock(&self.running), display);
    }

    fn leave(self: &Arc<Self>, display: &str, page: &Arc<Page>) {
        let mut running = lock(&self.running);
        let Some(one) = running.get(display) else {
            return;
        };
        let mut now = lock(&one.line.now);
        let had_it = now.pages.last().is_some_and(|last| Arc::ptr_eq(last, page));
        now.pages.retain(|one| !Arc::ptr_eq(one, page));
        if had_it {
            now.tell();
        }
        let is_last = now.pages.is_empty();
        drop(now);
        // None of several stays open for a page that isn't there.
        if is_last && let Some(one) = running.get_mut(display) {
            one.end_several();
        }
        drop(running);
        if !is_last {
            return;
        }
        let (own, display) = (Arc::clone(self), display.to_string());
        match tokio::runtime::Handle::try_current() {
            Ok(runtime) => {
                _ = runtime.spawn(async move {
                    sleep(STAYS).await;
                    own.tidy(&display);
                })
            }
            Err(_) => own.tidy(&display),
        }
    }

    /// How the touchscreen at this port is that is read for this display. None when that isn't known yet, or another one is read.
    pub(super) fn how(&self, display: &str, port: &str) -> Option<Value> {
        let running = lock(&self.running);
        let one = running.get(display).filter(|one| one.panel.port == port)?;
        lock(&one.line.now).state.as_ref().map(state)
    }

    fn states(&self) -> Vec<Value> {
        let running = lock(&self.running);
        let one = |(id, one): (&String, &Running)| {
            let now = lock(&one.line.now);
            let mut told = now.how().unwrap_or_else(|| value!({}));
            told["id"] = id.as_str().into();
            told
        };
        running.iter().map(one).collect()
    }
}

/// Ends all of them at once, and comes back when they have.
fn end_all(readers: Vec<Reader>) {
    readers.iter().for_each(Reader::stop);
    readers.into_iter().for_each(Reader::end);
}

fn tidy(running: &mut HashMap<String, Running>, display: &str) {
    let is_heard = |one: &Running| !lock(&one.line.now).pages.is_empty();
    if running.get(display).is_some_and(|one| !is_heard(one)) {
        running.remove(display);
    }
}

impl Running {
    /// Whether this touchscreen is read for it, or one of several that are.
    fn holds(&self, panel: &Panel) -> bool {
        let several = self.several.as_ref();
        (self.reader.is_some() && self.panel.is_same(panel))
            || several.is_some_and(|several| several.holds(&panel.port))
    }

    /// Nothing has to be done for this panel. One of several that is touched now stays, whatever is new among them.
    fn is_done_with(&self, panel: &Panel) -> bool {
        match &self.several {
            Some(several) if panel.among.is_empty() || several.is_over() => false,
            Some(several) => several.touched().is_some() || self.panel == *panel,
            None => self.reader.is_some() && self.panel == *panel,
        }
    }

    /// Goes on with the one of several that was touched, when there is a panel for one alone. Its finger can still be there.
    fn settle(&mut self, panel: &Panel) {
        if !panel.among.is_empty() {
            return;
        }
        if let Some((one, reader)) = self.several.as_ref().and_then(Several::winner) {
            self.panel = Panel::of(&one);
            self.reader = Some(reader);
        }
        self.end_several();
    }

    /// Lets those go that were read to find out which one it is.
    fn end_several(&mut self) {
        let readers = self.several.take().map(Several::readers);
        for reader in readers.into_iter().flatten() {
            reader.stop();
            self.ending.push(reader);
        }
    }

    /// The readers it had, which end when they are dropped.
    fn release(&mut self) -> Vec<Reader> {
        let several = self.several.take().map(Several::readers);
        let mut all = several.unwrap_or_default();
        all.extend(self.reader.take());
        all.append(&mut self.ending);
        all
    }

    /// Has it wait while another display has the touchscreen. Gives the reader that it had.
    fn lend(&mut self) -> Vec<Reader> {
        let mut now = lock(&self.line.now);
        if !now.is_lent {
            (now.turn, now.state, now.is_lent) = (now.turn + 1, None, true);
            now.is_off = false;
            now.tell();
        }
        drop(now);
        self.release()
    }

    /// Nothing is read for it until it is told otherwise. Gives the readers that it had. They end by themselves too.
    fn off(&mut self) -> Vec<Reader> {
        self.panel.is_off = true;
        let mut now = lock(&self.line.now);
        if !now.is_off {
            (now.turn, now.is_off, now.is_lent) = (now.turn + 1, true, false);
            (now.state, now.was) = (None, None);
            now.tell();
        }
        drop(now);
        self.release()
    }

    /// Whether the reader is one that can be told of another mapping: one that found the four points wrong waits for a while first.
    fn line_is_read(&self) -> bool {
        lock(&self.line.now).state == Some(Goes::Connected)
    }
}

/// One page that hears the fingers.
struct Hears {
    shared: Arc<Shared>,
    caller: Caller,
    display: String,
    page: Arc<Page>,
    writing: Arc<Writing>,
    looked: Instant,
    spoke: Instant,
}

impl Hears {
    /// The next thing to send. None when the display has no panel any more or was sent away, or the server is to stop.
    async fn next(&mut self) -> Option<Vec<u8>> {
        let stop = self.shared.stop.clone();
        loop {
            tokio::select! {
                biased;
                () = stop.wait() => return None,
                () = self.writing.done() => {}
            }
            // Before every word: whoever was sent away hears of no finger after that.
            if !self.shared.displays.still(&self.caller) {
                return None;
            }
            if self.looked.elapsed() >= LOOK {
                self.looked = Instant::now();
                let panel = panel_of(&self.shared, &self.display)?;
                self.shared.panels.set(&self.display, &panel).ok()?;
                // It was let go meanwhile, and is another one's now: the page asks again.
                if !self.shared.panels.has(&self.display, &self.page) {
                    return None;
                }
            }
            let mut said = String::new();
            for told in self.page.take() {
                said += &format!("data: {told}\n\n");
            }
            if said.is_empty() && self.spoke.elapsed() >= EVERY {
                said += ": still here\n\n";
            }
            if !said.is_empty() {
                self.spoke = Instant::now();
                return Some(said.into_bytes());
            }
            tokio::select! {
                biased;
                () = stop.wait() => return None,
                () = self.page.news.notified() => {}
                () = sleep_until(self.looked + LOOK) => {}
            }
        }
    }
}

impl Drop for Hears {
    fn drop(&mut self) {
        self.shared.panels.leave(&self.display, &self.page);
    }
}

/// Only for the page of the display itself, by its key, and only on this PC: also the app hears of no finger.
pub async fn fingers(
    State(shared): App,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    Extension(writing): Extension<Arc<Writing>>,
    Extension(caller): Extension<Caller>,
) -> Answer {
    let no = |status, code, say: &str| Err(Wrong::new(status, code, say));
    let Caller::Display { id, .. } = &caller else {
        let say = "This is only for the page of the display.";
        return no(StatusCode::FORBIDDEN, "not-yours", say);
    };
    if !table::is_this_pc(from.ip()) {
        let say = "Touchscreens work only on a display on the PC running Sidegrid.";
        return no(StatusCode::FORBIDDEN, "this-pc", say);
    }
    let Some(panel) = panel_of(&shared, id) else {
        let say = "This display has no touchscreen that Sidegrid reads.";
        return no(StatusCode::NOT_FOUND, "no-panel", say);
    };
    let page = shared.panels.enter(id, panel)?;
    let hears = Hears {
        display: id.clone(),
        caller,
        page,
        writing,
        looked: Instant::now(),
        spoke: Instant::now(),
        shared,
    };
    Ok(goes_on(stream::unfold(hears, |mut hears| async {
        let said = hears.next().await?;
        Some((Ok::<_, Infallible>(said), hears))
    })))
}

/// The touchscreens there are. None is opened for this.
pub async fn all(State(shared): App) -> Answer {
    let own = Arc::clone(&shared);
    let look = move || {
        let found = own.panels.screens.all()?;
        let displays = own.displays.all();
        let is_set_up = |one: &Found| {
            displays.iter().any(|display| {
                let (id, panel) = (display["id"].as_str(), &display["panel"]);
                // One that was set up before its numbers were kept has said itself what it is, once it is read.
                let is_read = || {
                    let how = id.and_then(|id| own.panels.how(id, &one.port));
                    how.is_some_and(|how| how["state"] == "connected")
                };
                panel["port"] == one.port
                    && (panel["usb"] == one.usb || (panel["usb"].is_null() && is_read()))
            })
        };
        let is_touch = |one: &&Found| (!one.is_ready && !one.is_part) || is_set_up(one);
        let now = found.iter().filter(is_touch).map(|one| one.usb.clone());
        let known = known::touchscreens(own.store.root(), now);
        let its = found.iter().filter(|one| known.contains(&one.usb));
        let has = its.map(|one| (one.usb.clone(), one.is_ready || one.is_part));
        known::drivers(own.store.root(), has);
        Ok((found, known))
    };
    let found = tokio::task::spawn_blocking(look).await;
    let (found, known) = found.map_err(|_| Wrong::failed())?.map_err(|why: String| {
        log::say(&format!("the touchscreens can't be listed: {why}"));
        let say = "Can't list touchscreens. Reconnect the device and retry.";
        Wrong::new(StatusCode::BAD_GATEWAY, "usb", say)
    })?;
    let one = |found: Found| {
        let mut one = value!({ "port": found.port, "usb": found.usb, "ready": found.is_ready });
        if known.contains(&found.usb) {
            one["known"] = true.into();
        }
        if found.is_part {
            one["part"] = true.into();
        }
        for (key, text) in [("title", found.title), ("driver", found.driver)] {
            if let Some(text) = text {
                one[key] = text.into();
            }
        }
        one
    };
    let screens: Vec<_> = found.into_iter().map(one).collect();
    let mut told = value!({ "touchscreens": screens, "displays": shared.panels.states() });
    if !reads(&shared) {
        told["off"] = true.into();
    }
    Ok(json(StatusCode::OK, &told))
}
