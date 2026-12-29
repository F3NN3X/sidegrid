//! Web pages that keep the user signed in, in the window of a display. Such a site is no frame in our page: it runs in an engine of its own,
//! with a data folder of its own, and is drawn behind our page, which has a hole where the card is (web/screen/sites). So an alert, the island
//! and a dimmed display lie over it by themselves, and nothing of the site reaches our page or Tauri.
//! The page of a display says again and again which cards are where, with the key of that display, and hears how each is. It never says an
//! address: that and whether the site is allowed are asked of the server. A page that says nothing more shows none any more.
//! `guard` is what a site may not do, `view` the engine itself, on the thread of the windows.
mod guard;
mod view;

use crate::displays::{self, Displays};
use crate::running;
use crate::server::Keeper;
use guard::Rules;
use serde::Deserialize;
use sidegrid_server::log;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, WebviewWindow};
use view::{Mouse, Said, Want};
pub use view::{end, touch};

/// So many are in one window, also those that nobody sees now. Each costs as much memory as a tab of a browser.
const MOST: usize = 8;
/// The page says every 2 s where they are (web/screen/sites/sites.ts). After so long without a word none is seen.
const SILENT: Duration = Duration::from_secs(8);
/// How often the server is asked whether they still may.
const LOOK: Duration = Duration::from_secs(2);
/// How long the thread of the windows has for an answer.
const ANSWERS: Duration = Duration::from_secs(2);

/// One card of a display. Without a page it is pinned, and on each of them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
pub struct Spot {
    #[serde(default)]
    page: Option<String>,
    card: String,
}

/// Left, top, right and bottom, in px of the page.
pub type Place = (f64, f64, f64, f64);

#[derive(Debug, Clone, Deserialize)]
pub struct Placed {
    #[serde(flatten)]
    spot: Spot,
    at: Place,
}

/// What one window shows, as far as is known outside the thread of the windows.
#[derive(Default)]
struct Own {
    /// Tells it from one of another window that had this name.
    mark: Arc<()>,
    placed: Vec<Placed>,
    heard: Option<Instant>,
    /// The cards the server was asked about, and the addresses of those that may.
    asked: HashSet<Spot>,
    may: HashMap<Spot, String>,
}

impl Own {
    fn is_heard(&self) -> bool {
        self.heard.is_some_and(|heard| heard.elapsed() < SILENT)
    }
}

#[derive(Default)]
struct Now {
    windows: HashMap<String, Own>,
    /// What the server said last. None: it hasn't answered yet.
    rules: Option<Rules>,
    /// Somebody looks whether they still may, and are still wanted.
    is_watched: bool,
}

#[derive(Default)]
pub struct Sites(Mutex<Now>);

impl Now {
    fn is_there(&self, label: &str, mark: &Arc<()>) -> bool {
        let own = self.windows.get(label);
        own.is_some_and(|own| Arc::ptr_eq(&own.mark, mark))
    }
}

impl Sites {
    fn now(&self) -> MutexGuard<'_, Now> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Whether these can be places in a page of this size.
fn are_right(all: &[Placed], (width, height): (f64, f64)) -> bool {
    let spots: HashSet<_> = all.iter().map(|one| &one.spot).collect();
    // A card can stand out a little, by the way sizes are rounded and the page is shifted.
    let on = |(left, top, right, bottom): Place| {
        left >= -8.0 && top >= -8.0 && right <= width + 8.0 && bottom <= height + 8.0
    };
    let has_room = |(left, top, right, bottom): Place| right - left >= 1.0 && bottom - top >= 1.0;
    all.len() <= MOST
        && spots.len() == all.len()
        && all.iter().all(|one| on(one.at) && has_room(one.at))
}

fn is_own(window: &WebviewWindow, key: &str) -> bool {
    window.state::<Displays>().is_shown(window.label(), key)
}

/// Says which sites are seen in this window, and where: all of them each time. Gives how each is, in that order. An error is `no` for what a
/// page may not ask.
#[tauri::command(async)]
pub fn site_place(
    window: WebviewWindow,
    key: String,
    sites: Vec<Placed>,
) -> Result<Vec<Said>, &'static str> {
    let size = displays::size(&window);
    if !(is_own(&window, &key) && size.is_some_and(|size| are_right(&sites, size))) {
        return Err("no");
    }
    let label = window.label().to_owned();
    let state = window.state::<Sites>();
    let is_new = {
        let mut now = state.now();
        if sites.is_empty() && !now.windows.contains_key(&label) {
            return Ok(Vec::new());
        }
        let own = now.windows.entry(label).or_default();
        own.heard = Some(Instant::now());
        let is_new = sites.iter().any(|one| !own.asked.contains(&one.spot));
        own.placed = sites;
        is_new
    };
    if is_new {
        ask(&window);
    }
    let is_first = !std::mem::replace(&mut state.now().is_watched, true);
    if is_first {
        let app = window.app_handle().clone();
        std::thread::spawn(move || watch(&app));
    }
    show(&window, true).ok_or("no")
}

/// What the mouse does on a site, at a place in px of the page.
#[tauri::command(async)]
pub fn site_mouse(
    window: WebviewWindow,
    key: String,
    site: Spot,
    mouse: Mouse,
) -> Result<(), &'static str> {
    if !is_own(&window, &key) {
        return Err("no");
    }
    let label = window.label().to_owned();
    let asked = window.run_on_main_thread(move || view::mouse(&label, &site, &mouse));
    asked.map_err(|_| "no")
}

/// Asks the server which cards of this window may, and what they show. Nothing changes when it doesn't answer.
fn ask(window: &WebviewWindow) {
    let app = window.app_handle();
    let (Some(run), Some(id)) = (
        app.state::<Keeper>().run(),
        displays::id_of(window.label()).map(str::to_owned),
    ) else {
        return;
    };
    let Some((may, pages)) = running::sites(&run, &id) else {
        return;
    };
    let state = app.state::<Sites>();
    let mut now = state.now();
    now.rules = Some(Rules {
        pages,
        port: run.port,
    });
    if let Some(own) = now.windows.get_mut(window.label()) {
        own.asked = own.placed.iter().map(|one| one.spot.clone()).collect();
        own.may = may;
    }
}

/// Has the engine show what is wanted now. None when the window is gone.
fn show(window: &WebviewWindow, is_page: bool) -> Option<Vec<Said>> {
    let label = window.label().to_owned();
    let scale = window.scale_factor().ok()?;
    let parent = window.hwnd().ok()?.0 as isize;
    let root = window.state::<Keeper>().root().to_owned();
    let (wants, rules, mark) = {
        let state = window.state::<Sites>();
        let now = state.now();
        let own = now.windows.get(&label)?;
        let is_heard = own.is_heard();
        let one = |one: &Placed| Want {
            address: own.may.get(&one.spot).cloned(),
            is_asked: own.asked.contains(&one.spot),
            spot: one.spot.clone(),
            at: one.at,
        };
        let placed = own.placed.iter().filter(|_| is_heard);
        let wants: Vec<_> = placed.map(one).collect();
        (wants, now.rules.clone(), Arc::clone(&own.mark))
    };
    let (says, said) = channel();
    let own = window.clone();
    let asked = window.run_on_main_thread(move || {
        // The window can have gone since, and its sites with it.
        if !own.state::<Sites>().now().is_there(&label, &mark) {
            return;
        }
        let (all, is_there) = view::show(&label, (parent, scale), &root, &wants, rules, is_page);
        clear(&own, is_there);
        let _ = says.send((all, is_there));
    });
    asked.ok()?;
    let (all, is_there) = said.recv_timeout(ANSWERS).ok()?;
    if !is_there {
        let state = window.state::<Sites>();
        let mut now = state.now();
        // Another place can have been said meanwhile.
        let is_over = |own: &Own| own.placed.is_empty() || !own.is_heard();
        if now.windows.get(window.label()).is_some_and(is_over) {
            now.windows.remove(window.label());
        }
    }
    Some(all)
}

/// Our page can only be seen through while a site is behind it. On the thread of the windows.
fn clear(window: &WebviewWindow, is_clear: bool) {
    if !view::turns(window.label(), is_clear) {
        return;
    }
    let asked = window.with_webview(move |webview| {
        if let Err(e) = view::see_through(&webview.controller(), is_clear) {
            log::say(&format!("a display's page can't be seen through: {e}"));
        }
    });
    if let Err(e) = asked {
        log::say(&format!("a display's page can't be seen through: {e}"));
    }
}

/// Looks as long as there is a site whether each still may be there, and is still wanted.
fn watch(app: &AppHandle) {
    loop {
        std::thread::sleep(LOOK);
        let labels: Vec<String> = {
            let state = app.state::<Sites>();
            let mut now = state.now();
            if now.windows.is_empty() {
                now.is_watched = false;
                return;
            }
            now.windows.keys().cloned().collect()
        };
        for label in labels {
            let Some(window) = app.get_webview_window(&label) else {
                leave(app, &label);
                continue;
            };
            ask(&window);
            let _ = show(&window, false);
        }
    }
}

/// The window isn't on its monitor any more, so nobody sees them.
pub fn hide(window: &WebviewWindow) {
    let label = window.label().to_owned();
    if let Some(own) = window.state::<Sites>().now().windows.get_mut(&label) {
        own.placed.clear();
        let _ = window.run_on_main_thread(move || view::hide(&label));
    }
}

/// The window goes, or has gone, and its sites with it.
pub fn leave(app: &AppHandle, label: &str) {
    let had = app.state::<Sites>().now().windows.remove(label);
    if had.is_some() {
        let label = label.to_owned();
        let _ = app.run_on_main_thread(move || view::leave(&label));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_window_that_has_gone_is_not_taken_for_the_next_one_of_its_name() {
        let mut now = Now::default();
        let mark = |now: &mut Now| Arc::clone(&now.windows.entry("a".into()).or_default().mark);
        let first = mark(&mut now);
        assert!(now.is_there("a", &first));
        now.windows.remove("a");
        assert!(!now.is_there("a", &first));
        let next = mark(&mut now);
        assert!(!now.is_there("a", &first) && now.is_there("a", &next));
    }

    #[test]
    fn a_page_says_only_places_that_are_on_it() {
        let are = |all: serde_json::Value| {
            serde_json::from_value::<Vec<Placed>>(all)
                .is_ok_and(|all| are_right(&all, (800.0, 400.0)))
        };
        let one = |card: &str, at: [f64; 4]| json!({ "page": "a", "card": card, "at": at });
        let good = [0.0, 0.0, 800.0, 400.0];
        assert!(are(json!([])));
        assert!(are(json!([one("a", good), { "card": "a", "at": good }])));
        assert!(!are(json!([one("a", good), one("a", good)])), "twice");
        assert!(!are(json!([one("a", [0.0, 0.0, 900.0, 400.0])])));
        assert!(!are(json!([one("a", [-100.0, 0.0, 200.0, 400.0])])));
        assert!(!are(json!([one("a", [200.0, 0.0, 100.0, 400.0])])));
        assert!(!are(json!([{ "page": "a", "at": good }])));
        let many: Vec<_> = (0..=MOST).map(|i| one(&i.to_string(), good)).collect();
        assert!(!are(json!(many)));
        let wild = Placed {
            spot: Spot {
                page: None,
                card: "a".into(),
            },
            at: (f64::NAN, 0.0, f64::INFINITY, 1.0),
        };
        assert!(!are_right(&[wild], (800.0, 400.0)));
    }
}
