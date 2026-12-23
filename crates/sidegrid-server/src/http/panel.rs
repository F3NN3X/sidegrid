//! `/api/panel`: the fingers on a display's own touchscreen, read over USB, for the page of that display. A touchscreen is open only as long
//! as its display has a panel and a page of it is there. `/api/touchscreens` says which there are.
use super::answer::{Answer, Wrong, json};
use super::live::{goes_on, too_many};
use super::patient::Writing;
use super::setup::Setups;
use super::{Shared, table};
use crate::displays::Caller;
use crate::log;
use axum::extract::{ConnectInfo, Extension, State};
use axum::http::StatusCode;
use futures_util::stream;
use serde_json::{Value, json as value};
use sidegrid_formats::types::TouchPanel;
use sidegrid_touch::{Finger, Is, Mapping, Point, Reader, State as Goes, Told, Touchscreens};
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
    mapping: Mapping,
    size: [Option<f64>; 2],
}

/// None when there is none, or none that can be read: then nothing is opened. While its touch is set up that says which.
fn panel_of(shared: &Shared, display: &str) -> Option<Panel> {
    if let Some(panel) = shared.panels.setups.panel(display) {
        return panel;
    }
    let all = shared.displays.all();
    panel_from(&all.iter().find(|one| one["id"] == display)?["panel"])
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
        mapping: Mapping {
            turn: panel["turn"].as_u64().unwrap_or_default() as u16,
            flip_x: panel["flipX"] == true,
            flip_y: panel["flipY"] == true,
            points: panel["points"].is_array().then(|| [0, 1, 2, 3].map(point)),
        },
        size: ["width", "height"].map(|key| panel[key].as_f64()),
    })
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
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
            let mut all = waits.fingers.iter_mut().rev();
            let last = all.find(|did| did.finger.id == finger.id);
            match last {
                // Only where it is now counts.
                Some(last)
                    if last.finger.is == Is::Move
                        && finger.is == Is::Move
                        && at.saturating_sub(last.since) < APART =>
                {
                    (last.finger, last.at) = (finger, at);
                }
                _ => waits.fingers.push(Did {
                    finger,
                    at,
                    since: at,
                }),
            }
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
struct Line {
    display: String,
    now: Mutex<Now>,
}

struct Now {
    /// Counts the readers: what one says that another took the place of is dropped.
    turn: u64,
    state: Option<Goes>,
    /// When what it says next was, by its own clock.
    at: Duration,
    size: [Option<f64>; 2],
    pages: Vec<Arc<Page>>,
}

impl Now {
    /// As `WirePanel`. None as long as nothing is known.
    fn told(&self) -> Option<Value> {
        let mut told = state(self.state.as_ref()?);
        for (key, size) in ["width", "height"].into_iter().zip(self.size) {
            if let Some(size) = size {
                told[key] = size.into();
            }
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
    fn hear(&self, turn: u64, told: Told) {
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
    reader: Reader,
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

    /// `before` is the reader that this one takes the place of.
    fn read(
        &self,
        panel: &Panel,
        line: &Arc<Line>,
        before: Option<&Reader>,
    ) -> std::io::Result<Reader> {
        let turn = {
            let mut now = lock(&line.now);
            (now.turn, now.state, now.size) = (now.turn + 1, None, panel.size);
            now.turn
        };
        let (screens, own) = (Arc::clone(&self.screens), Arc::clone(line));
        let hear = move |told| own.hear(turn, told);
        let (port, mapping) = (panel.port.clone(), panel.mapping.clone());
        Reader::start(screens, port, mapping, before, hear)
    }

    /// Has this display's touchscreen read as its panel says now, for one more page. None when it has too many.
    fn enter(&self, display: &str, panel: Panel) -> Result<Arc<Page>, Wrong> {
        self.set(display, &panel)?;
        let mut running = lock(&self.running);
        if !running.contains_key(display) {
            let line = Arc::new(Line {
                display: display.to_string(),
                now: Mutex::new(Now {
                    turn: 0,
                    state: None,
                    at: Duration::ZERO,
                    size: panel.size,
                    pages: Vec::new(),
                }),
            });
            let reader = self
                .read(&panel, &line, None)
                .map_err(|_| Wrong::failed())?;
            let one = Running {
                panel,
                reader,
                line,
            };
            running.insert(display.to_string(), one);
        }
        let mut now = lock(&running[display].line.now);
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

    /// The panel of a display that is read is like this now.
    fn set(&self, display: &str, panel: &Panel) -> Result<(), Wrong> {
        let mut running = lock(&self.running);
        let Some(one) = running.get_mut(display).filter(|one| one.panel != *panel) else {
            return Ok(());
        };
        if one.panel.port == panel.port && one.line_is_read() {
            one.reader.map(panel.mapping.clone());
            let mut now = lock(&one.line.now);
            now.size = panel.size;
            now.tell();
        } else {
            let reader = self.read(panel, &one.line, Some(&one.reader));
            one.reader = reader.map_err(|_| Wrong::failed())?;
            lock(&one.line.now).tell();
        }
        one.panel = panel.clone();
        Ok(())
    }

    /// Lets the touchscreen of this display go. It is free when this comes back.
    pub(super) fn free(&self, display: &str) {
        let one = lock(&self.running).remove(display);
        if let Some(one) = one {
            one.reader.end();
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
        let mut running = lock(&self.running);
        let is_heard = |one: &Running| !lock(&one.line.now).pages.is_empty();
        if running.get(display).is_some_and(|one| !is_heard(one)) {
            running.remove(display);
        }
    }

    fn leave(self: &Arc<Self>, display: &str, page: &Arc<Page>) {
        let running = lock(&self.running);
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
            let mut told = now.state.as_ref().map_or_else(|| value!({}), state);
            told["id"] = id.as_str().into();
            told
        };
        running.iter().map(one).collect()
    }
}

impl Running {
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
        let say = "The touchscreen is at the PC that runs Sidegrid, and this display isn't.";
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
    let panels = Arc::clone(&shared.panels);
    let found = tokio::task::spawn_blocking(move || panels.screens.all()).await;
    let found = found.map_err(|_| Wrong::failed())?.map_err(|why| {
        log::say(&format!("the touchscreens can't be listed: {why}"));
        let say = "Windows doesn't say which touchscreens there are.";
        Wrong::new(StatusCode::BAD_GATEWAY, "usb", say)
    })?;
    let one = |found: sidegrid_touch::Found| {
        let mut one = value!({ "port": found.port, "usb": found.usb, "ready": found.is_ready });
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
    let told = value!({ "touchscreens": screens, "displays": shared.panels.states() });
    Ok(json(StatusCode::OK, &told))
}
