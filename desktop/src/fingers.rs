//! Fingers that Sidegrid reads over USB, on a web page in a display's own window. Our page can't touch what is in a frame of another site, and
//! the engine can: with one method of its debugging protocol. This is the only way to that, and it is narrow: only the page of a display
//! asks, with its key, only for its own window, and only in the place of the frame. A page in a frame can find Tauri's bridge, as the engine
//! puts it into every frame, but not that key.
//! The engine keeps a finger that nobody takes up again, also when our page is gone. So whoever says nothing more loses all of them.
#![allow(unsafe_code)]
// The calls of WebView2 itself, on the thread of the windows.
use crate::displays::{Displays, size};
use crate::sites::{self, Spot};
use serde::Deserialize;
use serde_json::{Value, json};
use sidegrid_server::log;
use std::collections::{BTreeSet, HashMap};
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::{Manager, WebviewWindow};
use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
use windows_core::{HSTRING, w};

/// As many as a hand has twice, and the number of each is one of them.
const MOST: usize = 10;
/// How long the engine has for an answer. It waits for the page in the frame, which can be busy for ever.
const ANSWERS: Duration = Duration::from_millis(500);
/// Our page says every 300 ms that they are still there (web/screen/frames/frames.ts). After so long without a word they are gone.
const SILENT: Duration = Duration::from_secs(1);
const LOOK: Duration = Duration::from_millis(250);
/// A frame can lie half a px outside, by the way sizes are rounded.
const ROUND: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Is {
    Down,
    Move,
    /// They lie still.
    Here,
    Up,
    Cancel,
}

/// In px of the page, as the engine counts too.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Finger {
    id: u8,
    x: f64,
    y: f64,
}

/// The place of the frame: left, top, right and bottom.
type Place = (f64, f64, f64, f64);

/// What a page says. With `down` the last finger is the new one, with `up` there is only the one that goes, and else there are all.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Touch {
    is: Is,
    #[serde(default)]
    frame: Place,
    #[serde(default)]
    fingers: Vec<Finger>,
    /// A site that keeps the user signed in, which is no frame: see `sites`.
    #[serde(default)]
    site: Option<Spot>,
}

impl Touch {
    /// Whether it is all in the frame, and the frame in a page of this size.
    fn is_inside(&self, (width, height): (f64, f64)) -> bool {
        let (left, top, right, bottom) = self.frame;
        let on = |long: f64| -> RangeInclusive<f64> { -ROUND..=long + ROUND };
        let is_in = |f: &Finger| (left..=right).contains(&f.x) && (top..=bottom).contains(&f.y);
        let ids: BTreeSet<_> = self.fingers.iter().map(|f| f.id).collect();
        self.is == Is::Cancel
            || [left, right].iter().all(|x| on(width).contains(x))
                && [top, bottom].iter().all(|y| on(height).contains(y))
                && (1..=MOST).contains(&self.fingers.len())
                && ids.len() == self.fingers.len()
                && ids.iter().all(|id| usize::from(*id) < MOST)
                && self.fingers.iter().all(is_in)
    }
}

/// The fingers that the engine has in one window.
#[derive(Default)]
struct Held {
    ids: BTreeSet<u8>,
    /// The site they are on. None: a frame of our page.
    on: Option<Spot>,
    heard: Option<Instant>,
    /// Somebody looks whether the page still says something.
    is_watched: bool,
}

fn cancel() -> Value {
    json!({ "type": "touchCancel", "touchPoints": [] })
}

impl Held {
    /// What the engine is told, and whether the page is right about the fingers that are there. If it isn't, all are gone.
    fn take(&mut self, Touch { is, fingers, .. }: &Touch) -> (Vec<Value>, bool) {
        let given: BTreeSet<u8> = fingers.iter().map(|f| f.id).collect();
        let points = |all: &[Finger]| -> Vec<Value> {
            let one = |f: &Finger| json!({ "id": f.id, "x": f.x, "y": f.y });
            all.iter().map(one).collect()
        };
        let touch = |name: &str, points: Vec<Value>| json!({ "type": name, "touchPoints": points });
        let mut calls = Vec::new();
        let is_right = match (is, fingers.last()) {
            (Is::Down, Some(new)) => {
                let mut before = given.clone();
                before.remove(&new.id);
                // The first one, and others are still there: they are left from before, as when the page was loaded again.
                if before.is_empty() && !self.ids.is_empty() {
                    self.ids.clear();
                    calls.push(cancel());
                }
                before == self.ids
            }
            (Is::Move | Is::Here, _) => given == self.ids,
            (Is::Up, _) => given.is_subset(&self.ids),
            _ => false,
        };
        if !is_right {
            if !self.ids.is_empty() {
                self.ids.clear();
                calls.push(cancel());
            }
            return (calls, *is == Is::Cancel);
        }
        match is {
            Is::Down => {
                self.ids = given;
                calls.push(touch("touchStart", points(&fingers[fingers.len() - 1..])));
            }
            Is::Move => calls.push(touch("touchMove", points(fingers))),
            Is::Up => {
                self.ids.retain(|id| !given.contains(id));
                // With nobody left it is without any, as the protocol has it. That one of several can go is the engine's own.
                let gone = if self.ids.is_empty() {
                    &[]
                } else {
                    &fingers[..]
                };
                calls.push(touch("touchEnd", points(gone)));
            }
            Is::Here | Is::Cancel => {}
        }
        (calls, true)
    }

    fn is_silent(&self, now: Instant) -> bool {
        let since = |heard| now.saturating_duration_since(heard);
        self.heard.is_none_or(|heard| since(heard) >= SILENT)
    }
}

#[derive(Default)]
pub struct Fingers {
    /// By the names of the windows.
    held: Mutex<HashMap<String, Held>>,
    /// That the engine doesn't take it is said once.
    is_said: AtomicBool,
}

impl Fingers {
    fn held(&self) -> MutexGuard<'_, HashMap<String, Held>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Hands on what fingers do on a frame. False: those fingers aren't there any more. An error is `no` for what a page may not ask, `late`
/// when the page in the frame gives no answer, and `refused` when the engine doesn't do it.
#[tauri::command(async)]
pub fn touch_frame(window: WebviewWindow, key: String, touch: Touch) -> Result<bool, &'static str> {
    let label = window.label();
    let is_own = window.state::<Displays>().is_shown(label, &key);
    if !(is_own && size(&window).is_some_and(|size| touch.is_inside(size))) {
        return Err("no");
    }
    let state = window.state::<Fingers>();
    let (answers, is_right, is_first) = {
        let mut all = state.held();
        let held = all.entry(label.to_owned()).or_default();
        let was_on = held.on.clone();
        let (calls, is_right) = held.take(&touch);
        if touch.is == Is::Down && is_right {
            held.on = touch.site.clone();
        }
        held.heard = Some(Instant::now());
        let is_first = !held.ids.is_empty() && !held.is_watched;
        held.is_watched |= is_first;
        // Under the lock, so the engine hears of them in the order in which they are counted here.
        let of = |call: &Value| {
            let is_new = call["type"] != "touchCancel";
            if is_new { &held.on } else { &was_on }
        };
        let tell = |call| tell(&window, of(call).as_ref(), call);
        let answers: Vec<_> = calls.iter().map(tell).collect();
        (answers, is_right, is_first)
    };
    if is_first {
        let own = window.clone();
        std::thread::spawn(move || watch(&own));
    }
    for answer in answers {
        let why = match answer.recv_timeout(ANSWERS) {
            Ok(Ok(())) => continue,
            Ok(Err(why)) => why,
            Err(RecvTimeoutError::Timeout) => {
                forget(&window);
                return Err("late");
            }
            Err(RecvTimeoutError::Disconnected) => "the window is gone".into(),
        };
        forget(&window);
        if !state.is_said.swap(true, Ordering::Relaxed) {
            log::say(&format!(
                "the web engine takes no touch for a web page: {why}"
            ));
        }
        return Err("refused");
    }
    Ok(is_right)
}

/// Every finger in this window is gone, and none of them has pressed anything by that. From a thread of its own: on the one of the windows
/// the engine would hear of it at once, and before a finger that another thread told just now.
pub fn let_go(window: &WebviewWindow) {
    let own = window.clone();
    std::thread::spawn(move || let_all_go(&own));
}

fn let_all_go(window: &WebviewWindow) {
    let state = window.state::<Fingers>();
    let mut all = state.held();
    let Some(held) = all.get_mut(window.label()) else {
        return;
    };
    let (calls, _) = held.take(&Touch {
        is: Is::Cancel,
        frame: Place::default(),
        fingers: vec![],
        site: None,
    });
    for call in calls {
        drop(tell(window, held.on.as_ref(), &call));
    }
}

/// The same when it isn't sure what the engine heard of: it can also have one that is gone here.
fn forget(window: &WebviewWindow) {
    let state = window.state::<Fingers>();
    let mut all = state.held();
    let held = all.entry(window.label().to_owned()).or_default();
    held.ids.clear();
    drop(tell(window, held.on.as_ref(), &cancel()));
}

/// Looks as long as fingers are there whether our page still says so.
fn watch(window: &WebviewWindow) {
    loop {
        std::thread::sleep(LOOK);
        let is_silent = {
            let state = window.state::<Fingers>();
            let mut all = state.held();
            let held = all.entry(window.label().to_owned()).or_default();
            if held.ids.is_empty() {
                held.is_watched = false;
                return;
            }
            held.is_silent(Instant::now())
        };
        if is_silent {
            let_all_go(window);
        }
    }
}

type Told = Result<(), String>;

/// Tells the engine of this window, or of a site in it, which answers once the page in the frame has heard of it.
fn tell(window: &WebviewWindow, on: Option<&Spot>, call: &Value) -> Receiver<Told> {
    let (says, answer) = channel::<Told>();
    let failed = says.clone();
    let hears = |says: &Sender<Told>| {
        let heard = says.clone();
        CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |how, _| {
            let _ = heard.send(how.map_err(|e| e.to_string()));
            Ok(())
        }))
    };
    if let Some(spot) = on.cloned() {
        let (label, call) = (window.label().to_owned(), call.clone());
        let asked = window.run_on_main_thread(move || {
            if let Err(e) = sites::touch(&label, &spot, call, &hears(&says)) {
                let _ = says.send(Err(e.to_string()));
            }
        });
        if let Err(e) = asked {
            let _ = failed.send(Err(e.to_string()));
        }
        return answer;
    }
    let given = HSTRING::from(call.to_string());
    let asked = window.with_webview(move |webview| {
        let done = hears(&says);
        // SAFETY: the engine is alive while Tauri shows it to us. It copies the text, and holds the handler itself.
        let asked = unsafe {
            let core = webview.controller().CoreWebView2();
            let method = w!("Input.dispatchTouchEvent");
            core.and_then(|core| core.CallDevToolsProtocolMethod(method, &given, &done))
        };
        if let Err(e) = asked {
            let _ = says.send(Err(e.to_string()));
        }
    });
    if let Err(e) = asked {
        let _ = failed.send(Err(e.to_string()));
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(is: &str, fingers: &[(u8, f64, f64)]) -> Touch {
        let fingers = fingers.iter();
        let fingers: Vec<_> = fingers
            .map(|(id, x, y)| json!({ "id": id, "x": x, "y": y }))
            .collect();
        let given = json!({ "is": is, "frame": [100, 50, 300, 250], "fingers": fingers });
        serde_json::from_value(given).expect("a touch")
    }

    #[test]
    fn a_finger_is_in_the_frame_and_the_frame_in_the_window() {
        let is_inside = |fingers: &[_], size| touch("down", fingers).is_inside(size);
        let own = (800.0, 400.0);
        assert!(is_inside(&[(0, 100.0, 50.0), (9, 300.0, 250.0)], own));
        assert!(!is_inside(&[(0, 99.0, 60.0)], own));
        assert!(!is_inside(&[(0, 150.0, 60.0), (1, 150.0, 251.0)], own));
        assert!(!is_inside(&[(0, 150.0, 60.0)], (290.0, 400.0)));
        assert!(!is_inside(&[(10, 150.0, 60.0)], own));
        assert!(!is_inside(&[(1, 150.0, 60.0), (1, 150.0, 61.0)], own));
        assert!(!is_inside(&[], own));
        let mut nowhere = touch("down", &[(0, 150.0, 60.0)]);
        nowhere.fingers[0].x = f64::NAN;
        assert!(!nowhere.is_inside(own));
        let mut wide = touch("down", &[(0, 150.0, 60.0)]);
        wide.frame.0 = f64::NEG_INFINITY;
        assert!(!wide.is_inside(own));
    }

    #[test]
    fn the_engine_never_keeps_a_finger_that_the_page_doesnt_know() {
        let (a, b) = ((0, 110.0, 60.0), (1, 120.0, 60.0));
        let mut held = Held::default();
        let mut says = |is: &str, fingers: &[_]| {
            let (calls, is_right) = held.take(&touch(is, fingers));
            let names = calls.iter().map(|call| {
                let count = call["touchPoints"].as_array().map_or(0, Vec::len);
                format!("{} {count}", call["type"].as_str().unwrap_or_default())
            });
            (names.collect::<Vec<_>>().join(", "), is_right)
        };
        let said = |calls: &str, is_right| (calls.to_string(), is_right);
        // Two, and one after the other goes.
        assert_eq!(says("down", &[a]), said("touchStart 1", true));
        assert_eq!(says("down", &[a, b]), said("touchStart 1", true));
        assert_eq!(says("move", &[a, b]), said("touchMove 2", true));
        assert_eq!(says("here", &[a, b]), said("", true));
        assert_eq!(says("up", &[a]), said("touchEnd 1", true));
        assert_eq!(says("up", &[b]), said("touchEnd 0", true));
        assert_eq!(says("move", &[b]), said("", false));
        // Left from a page that was loaded again.
        assert_eq!(says("down", &[a]), said("touchStart 1", true));
        assert_eq!(
            says("down", &[b]),
            said("touchCancel 0, touchStart 1", true)
        );
        // The page counts others than the engine has.
        assert_eq!(says("move", &[a]), said("touchCancel 0", false));
        assert_eq!(says("down", &[a, b]), said("", false));
        assert_eq!(says("down", &[a]), said("touchStart 1", true));
        assert_eq!(says("cancel", &[]), said("touchCancel 0", true));
        assert_eq!(says("cancel", &[]), said("", true));
    }

    #[test]
    fn whoever_says_nothing_for_a_second_loses_them() {
        let now = Instant::now();
        let heard = |ago| Held {
            heard: now.checked_sub(Duration::from_millis(ago)),
            ..Held::default()
        };
        assert!(!heard(900).is_silent(now) && heard(1000).is_silent(now));
    }
}
