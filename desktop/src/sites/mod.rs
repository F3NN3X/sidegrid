//! Web pages that keep the user signed in, in the window of a display. Such a site is no frame in our page: it runs in an engine of its own,
//! with a data folder of its own, and is drawn behind our page, which has a hole where the card is (web/screen/sites). So an alert, the island
//! and a dimmed display lie over it by themselves, and nothing of the site reaches our page or Tauri.
//! The page of a display says again and again which cards are where, with the key of that display, and hears how each is. It never says an
//! address: that and whether the site is allowed are asked of the server. A page that says nothing more shows none any more.
//! `guard` is what a site may not do, `view` the engine itself, on the thread of the windows.
mod client;
mod guard;
mod notes;
mod sign_in;
mod trip;
mod view;

use crate::displays::{self, Displays};
use crate::running::{self, May, Origins, Told};
use crate::server::Keeper;
use client::Client;
use guard::Rules;
use serde::Deserialize;
use sidegrid_server::{log, store};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, Url, WebviewWindow};
use view::{Mouse, Said, Want, Wanted};
pub use view::{end, touch};

/// So many are in one window, also those that nobody sees now. Each costs as much memory as a tab of a browser.
const MOST: usize = 8;
/// The page says every 2 s where they are (web/screen/sites/sites.ts). After so long without a word none is seen.
const SILENT: Duration = Duration::from_secs(8);
/// How often the server is asked whether they still may.
const LOOK: Duration = Duration::from_secs(2);
/// How long the thread of the windows has for an answer.
const ANSWERS: Duration = Duration::from_secs(2);
/// How long the engine has to start, or to let go of its files, and how often it is looked.
const STARTS: Duration = Duration::from_secs(15);
const PAUSE: Duration = Duration::from_millis(100);

/// One card of a display. Without a page it is pinned, and on each of them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
pub struct Spot {
    #[serde(default)]
    page: Option<String>,
    card: String,
}

/// What a card shows, as the server says it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Site {
    address: String,
    /// In percent.
    #[serde(default = "usual_zoom")]
    zoom: f64,
    /// It goes on while nobody sees it.
    #[serde(default)]
    runs: bool,
    #[serde(flatten)]
    client: Client,
}

fn usual_zoom() -> f64 {
    100.0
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
    /// The cards the server was asked about, and what those show that may, also on the other pages of the screen.
    asked: HashSet<Spot>,
    may: May,
    /// The name of that screen.
    screen: Option<String>,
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
    /// What the engine has kept is being deleted: nothing of it starts until that is done.
    is_shut: bool,
    /// How often that went wrong since it last went well, and when it is tried again by itself.
    failed: u32,
    again: Option<Instant>,
}

#[derive(Default)]
pub struct Sites(Mutex<Now>);

impl Now {
    /// The origins that the server said. None: it knows no screen for the display that asked, and that changes nothing for the others.
    fn hear(&mut self, origins: Option<Origins>, port: u16) {
        if let Some(Origins { pages, allowed }) = origins {
            let sites = Some(allowed);
            self.rules = Some(Rules { pages, port, sites });
        }
    }

    /// The deletion is over. Whether it is the first time that it went wrong, which is said once.
    fn went(&mut self, is_done: bool) -> bool {
        self.is_shut = false;
        self.failed = if is_done { 0 } else { self.failed + 1 };
        self.again = (!is_done).then(|| Instant::now() + pause(self.failed));
        self.failed == 1
    }

    /// There is nothing to delete, whoever did it. The next time begins anew.
    fn is_done(&mut self) {
        (self.failed, self.again) = (0, None);
    }

    /// Whether it may be tried by itself now.
    fn is_time(&self) -> bool {
        !self.is_shut && self.again.is_none_or(|again| Instant::now() >= again)
    }

    /// Whether this window may still have its sites shown, however long ago that was asked for.
    fn is_there(&self, label: &str, mark: &Arc<()>) -> bool {
        let own = self.windows.get(label).filter(|_| !self.is_shut);
        own.is_some_and(|own| Arc::ptr_eq(&own.mark, mark))
    }
}

impl Sites {
    fn now(&self) -> MutexGuard<'_, Now> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// How long nobody tries again after so many failures: half a minute, and twice as long each time, up to an hour.
fn pause(failed: u32) -> Duration {
    let wait = Duration::from_secs(30 << failed.saturating_sub(1).min(7));
    wait.min(Duration::from_secs(3600))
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

/// Opens a window to sign in to the site of this address. Only the settings on the disk say whether it may, not the page that asks. An error
/// is a sentence for the user.
#[tauri::command(async)]
pub fn site_sign_in(
    window: WebviewWindow,
    address: String,
    client: Option<Client>,
) -> Result<(), String> {
    let client = client.unwrap_or_default();
    const NO: &str = "This site isn't allowed on this PC.";
    const FAILED: &str = "The sign-in window couldn't be opened. Restart Sidegrid and try again.";
    let app = window.app_handle();
    let keeper = app.state::<Keeper>();
    let port = keeper.run().map(|run| run.port).ok_or(FAILED)?;
    let (settings, _) = store::settings(keeper.root(), ANSWERS);
    let sites = settings.safety.map_or_else(Vec::new, |own| own.sites);
    let pages = settings.network.map_or_else(Vec::new, |own| own.pages);
    let rules = rules_for(&address, &texts(&sites), &texts(&pages), port).ok_or(NO)?;
    let root = keeper.root().to_owned();
    let parent = window.hwnd().map_err(|_| FAILED)?.0 as isize;
    let began = Instant::now();
    loop {
        let (says, said) = channel();
        let (root, address, rules) = (root.clone(), address.clone(), rules.clone());
        let client = client.clone();
        let own = app.clone();
        let asked = window.run_on_main_thread(move || {
            let opened = if own.state::<Sites>().now().is_shut {
                Ok(Opened::Shut)
            } else if sign_in::is_full() {
                Ok(Opened::Full)
            } else {
                view::engine(&root).and_then(|engine| match engine {
                    Some(engine) => sign_in::open(&engine, parent, (&address, client), rules)
                        .map(|()| Opened::There),
                    None => Ok(Opened::Later),
                })
            };
            let _ = says.send(opened);
        });
        asked.map_err(|_| FAILED)?;
        match said.recv_timeout(STARTS) {
            Ok(Ok(Opened::There)) => return Ok(()),
            Ok(Ok(Opened::Shut)) => {
                return Err("Sidegrid is still signing you out. Try again shortly.".into());
            }
            Ok(Ok(Opened::Full)) => return Err("Close a sign-in window first.".into()),
            Ok(Ok(Opened::Later)) if began.elapsed() < STARTS => std::thread::sleep(PAUSE),
            why => {
                log::say(&format!("the window to sign in can't be opened: {why:?}"));
                return Err(FAILED.into());
            }
        }
    }
}

/// What came of asking for a window to sign in.
#[derive(Debug)]
enum Opened {
    There,
    /// The engine isn't ready yet.
    Later,
    /// What the engine has kept is being deleted.
    Shut,
    /// There are as many as there may be.
    Full,
}

fn texts(all: &[impl ToString]) -> Vec<String> {
    all.iter().map(ToString::to_string).collect()
}

/// What holds for signing in to this address. None when the user hasn't allowed it.
fn rules_for(address: &str, sites: &[String], pages: &[String], port: u16) -> Option<Rules> {
    let origin = |address: &str| {
        let url = Url::parse(address).ok()?;
        let is_ours = url.port_or_known_default() == Some(port);
        (!is_ours).then(|| url.origin().ascii_serialization())
    };
    let pages = pages.iter().filter_map(|page| origin(page)).collect();
    // Somebody who signs in can be sent anywhere for that.
    let rules = Rules {
        pages,
        port,
        sites: None,
    };
    let own = origin(address)?;
    let is_allowed = sites.iter().any(|site| origin(site).as_ref() == Some(&own));
    (is_allowed && rules.may_go(address)).then_some(rules)
}

/// All that is allowed with this address: the part of its name that somebody owns, such as google.com. Empty: only the address itself.
#[tauri::command(async)]
pub fn site_whole(address: &str) -> String {
    Url::parse(address)
        .ok()
        .and_then(|url| guard::owned(&url))
        .unwrap_or_default()
}

/// Signs the user out of all sites: whatever the engine has kept is deleted.
#[tauri::command(async)]
pub fn sites_clear(app: AppHandle) -> Result<(), String> {
    clear_all(&app)
}

/// The same, for a new beginning.
pub fn clear_all(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<Sites>();
    if std::mem::replace(&mut state.now().is_shut, true) {
        return Err("Sidegrid is still signing you out.".into());
    }
    let done = forget(app);
    let is_first = state.now().went(done.is_ok());
    done.map_err(|e| {
        if is_first {
            log::say(&format!(
                "what the sites kept can't be deleted yet, and it is tried again: {e}"
            ));
        }
        "Not everything could be deleted. Restart Sidegrid and try again.".into()
    })
}

fn forget(app: &AppHandle) -> std::io::Result<()> {
    let keeper = app.state::<Keeper>();
    let root = keeper.root();
    // First: whatever goes wrong from here on, nothing uses it any more.
    store::sites::mark(root)?;
    let (says, said) = channel();
    let asked = app.run_on_main_thread(move || {
        view::end();
        let _ = says.send(());
    });
    // Without that the files are held, and the last of the tries below says so.
    if asked.is_ok() {
        let _ = said.recv_timeout(ANSWERS);
    }
    let began = Instant::now();
    loop {
        // The engine lets go of its files a moment after it was closed.
        match store::sites::finish(root) {
            Err(_) if began.elapsed() < STARTS => std::thread::sleep(PAUSE),
            done => return done,
        }
    }
}

/// Looks every few seconds, whether or not there is a site: everything can have been reset in a browser, or a site taken off the list, while
/// a window to sign in is open.
pub fn look(app: &AppHandle) {
    let keeper = app.state::<Keeper>();
    let root = keeper.root();
    let is_marked = store::sites::is_marked(root);
    if !is_marked {
        app.state::<Sites>().now().is_done();
    }
    if is_marked && app.state::<Sites>().now().is_time() {
        let app = app.clone();
        // It waits for the engine, and says so in the log when that keeps the files.
        std::thread::spawn(move || clear_all(&app));
        return;
    }
    if !sign_in::is_any_open() {
        return;
    }
    let (Some(run), (settings, _)) = (keeper.run(), store::settings(root, ANSWERS)) else {
        return;
    };
    let sites = texts(&settings.safety.map_or_else(Vec::new, |own| own.sites));
    let pages = texts(&settings.network.map_or_else(Vec::new, |own| own.pages));
    let may = move |address: &str| rules_for(address, &sites, &pages, run.port).is_some();
    let _ = app.run_on_main_thread(move || sign_in::keep_only(&may));
}

/// Loads the site of this card again, also after what drew it ended.
#[tauri::command(async)]
pub fn site_again(window: WebviewWindow, key: String, site: Spot) -> Result<(), &'static str> {
    if !is_own(&window, &key) {
        return Err("no");
    }
    let label = window.label().to_owned();
    let asked = window.run_on_main_thread(move || view::once_more(&label, site));
    asked.map_err(|_| "no")
}

/// What the mouse does on a site, at a place in px of the page. Gives the shape it has there, as CSS calls it.
#[tauri::command(async)]
pub fn site_mouse(
    window: WebviewWindow,
    key: String,
    site: Spot,
    mouse: Mouse,
) -> Result<&'static str, &'static str> {
    if !is_own(&window, &key) {
        return Err("no");
    }
    let label = window.label().to_owned();
    let (says, said) = channel();
    let asked = window.run_on_main_thread(move || {
        let _ = says.send(view::mouse(&label, &site, &mouse));
    });
    asked.map_err(|_| "no")?;
    said.recv_timeout(ANSWERS).map_err(|_| "no")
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
    let Some(told) = running::sites(&run, &id) else {
        return;
    };
    let Told {
        screen,
        may,
        origins,
    } = told;
    let state = app.state::<Sites>();
    let mut now = state.now();
    now.hear(origins, run.port);
    if let Some(own) = now.windows.get_mut(window.label()) {
        own.asked = own.placed.iter().map(|one| one.spot.clone()).collect();
        (own.may, own.screen) = (may, screen);
    }
}

/// Has the engine show what is wanted now. None when the window is gone.
fn show(window: &WebviewWindow, is_page: bool) -> Option<Vec<Said>> {
    let label = window.label().to_owned();
    let scale = window.scale_factor().ok()?;
    let parent = window.hwnd().ok()?.0 as isize;
    let root = window.state::<Keeper>().root().to_owned();
    let (wanted, mark) = {
        let state = window.state::<Sites>();
        let now = state.now();
        if now.is_shut {
            return None;
        }
        let own = now.windows.get(&label)?;
        let is_heard = own.is_heard();
        let one = |one: &Placed| Want {
            site: own.may.get(&one.spot).cloned(),
            is_asked: own.asked.contains(&one.spot),
            spot: one.spot.clone(),
            at: one.at,
        };
        let placed = own.placed.iter().filter(|_| is_heard);
        let wanted = Wanted {
            cards: placed.map(one).collect(),
            may: own.may.clone(),
            screen: own.screen.clone(),
            rules: now.rules.clone(),
        };
        (wanted, Arc::clone(&own.mark))
    };
    let (says, said) = channel();
    let own = window.clone();
    let asked = window.run_on_main_thread(move || {
        // The window can have gone since, and its sites with it.
        if !own.state::<Sites>().now().is_there(&label, &mark) {
            return;
        }
        let (all, is_there) = view::show(&label, (parent, scale), &root, wanted, is_page);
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
        now.is_shut = true;
        assert!(
            !now.is_there("a", &next),
            "nothing starts while it is deleted"
        );
    }

    #[test]
    fn somebody_signs_in_only_where_the_settings_allow_it() {
        let sites = [
            "https://Chat.example.com",
            "http://nas.lan:8080",
            "http://open.lan",
        ]
        .map(String::from);
        let sites = [&sites[..], &["http://localhost:3922".into()]].concat();
        let pages = ["http://nas.lan:8080/", "http://localhost:3922"].map(String::from);
        let may = |address: &str| rules_for(address, &sites, &pages, 3922);
        assert!(may("https://chat.example.com/login?a=1").is_some());
        let near = may("http://nas.lan:8080/x").expect("it is listed");
        assert_eq!(near.pages, ["http://nas.lan:8080"], "never our own");
        for address in [
            "https://example.com/",
            "https://chat.example.com.evil.example/",
            "http://chat.example.com/",
            "http://open.lan/",
            "http://localhost:3922/",
            "https://me@chat.example.com/",
            "",
        ] {
            assert!(may(address).is_none(), "{address}");
        }
    }

    #[test]
    fn a_display_without_a_screen_changes_no_rules_for_the_others() {
        let mut now = Now::default();
        let pages = |now: &Now| now.rules.as_ref().map(|rules| rules.pages.clone());
        now.hear(None, 3922);
        assert_eq!(pages(&now), None);
        let own = vec!["http://nas.lan:8080".to_string()];
        let origins = Origins {
            pages: own.clone(),
            allowed: Vec::new(),
        };
        now.hear(Some(origins), 3922);
        now.hear(None, 3922);
        assert_eq!(pages(&now), Some(own));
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

#[test]
fn a_deletion_that_fails_waits_longer_each_time_and_is_said_once() {
    let mut now = Now::default();
    assert!(now.is_time());
    now.is_shut = true;
    assert!(!now.is_time(), "one is going on");
    assert!(now.went(false), "the first is said");
    assert!(!now.is_time() && !now.went(false));
    assert!(!now.went(true) && now.is_time());
    assert!(now.went(false), "and after a good one again");
    now.is_done();
    assert!(now.is_time() && now.went(false), "somebody else did it");
    let waits = [1, 2, 3, 20].map(|failed| pause(failed).as_secs());
    assert_eq!(waits, [30, 60, 120, 3600]);
}
