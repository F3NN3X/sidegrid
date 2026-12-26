//! The web engine below our windows. It can end under them, and Tauri doesn't say so on Windows. A window whose engine is gone comes back
//! where it was, but not for ever.
#![allow(unsafe_code)]
// The calls of WebView2 itself. All of them are made on the thread of the windows, where Tauri and the engine call us.
use crate::fault::{Fault, Kind};
use crate::{covered, displays, rescue, windows};
use sidegrid_server::log;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, Url, WebviewWindow};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED, ICoreWebView2,
};
use webview2_com::{ProcessFailedEventHandler, SourceChangedEventHandler, take_pwstr};
use windows_core::PWSTR;

/// So often within this time a window comes back. The next time it stays away.
const TIMES: usize = 2;
const WITHIN: Duration = Duration::from_secs(120);
/// How long a window has to go before another one takes its name.
const GOES: Duration = Duration::from_secs(5);
const LOOK: Duration = Duration::from_millis(20);
/// How often it is looked whether a window lies wholly under others: until one does, and then until it is seen again.
const SELDOM: Duration = Duration::from_secs(1);
const OFTEN: Duration = Duration::from_millis(50);
/// One that is only covered in passing goes on.
const SETTLES: Duration = Duration::from_millis(900);

#[derive(Default)]
struct Now {
    /// Where the user is in each window: what its address has after the `#`. It stays when the window is gone.
    at: HashMap<String, String>,
    ends: HashMap<String, Vec<Instant>>,
    /// The windows that are gone for a moment.
    coming: HashSet<String>,
    /// The windows that are minimised.
    down: HashSet<String>,
    /// Those that rest when nobody sees them, with their handles.
    rest: HashMap<String, isize>,
    /// Of those, the ones that lie wholly under other windows.
    covered: HashSet<String>,
}

impl Now {
    fn is_unseen(&self, label: &str) -> bool {
        self.down.contains(label) || self.covered.contains(label)
    }
}

#[derive(Default)]
pub struct Engine {
    now: Mutex<Now>,
    /// One comes back at a time: they share the engine that has to start for them.
    turn: Mutex<()>,
}

impl Engine {
    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Where the user was last in this window.
    pub fn at(&self, label: &str) -> Option<String> {
        self.now().at.get(label).cloned()
    }

    /// Before the window is there: it opens where it was.
    pub fn was_at(&self, label: &str, at: String) {
        self.now().at.insert(label.to_owned(), at);
    }

    /// A window is about to come back, so the last one didn't just close.
    pub fn is_coming(&self) -> bool {
        !self.now().coming.is_empty()
    }

    /// The window is gone.
    pub fn forget(&self, label: &str) {
        let mut now = self.now();
        now.rest.remove(label);
        now.covered.remove(label);
    }

    /// The user tries it once more.
    pub fn forgive(&self) {
        self.now().ends.clear();
    }
}

/// Whether a window comes back whose engine ended now. `ends` are the times it did before.
fn comes_back(ends: &mut Vec<Instant>, now: Instant) -> bool {
    ends.retain(|end| now.duration_since(*end) < WITHIN);
    ends.push(now);
    ends.len() <= TIMES
}

/// Hears when the engine of this window ends, and where the user goes in it.
pub fn watch(window: &WebviewWindow) {
    let own = window.clone();
    let asked = window.with_webview(move |webview| {
        // SAFETY: the engine is alive while Tauri shows it to us, and it holds the two handlers itself.
        let done = unsafe {
            let core = webview.controller().CoreWebView2();
            core.and_then(|core| hear(&core, &own))
        };
        if let Err(e) = done {
            // It ended before it could be watched, and nobody would hear of it.
            log::say(&format!("the web engine can't be watched: {e}"));
            replace(&own, counts(&own));
        }
    });
    if let Err(e) = asked {
        log::say(&format!("the web engine can't be watched: {e}"));
    }
}

/// A minimised window draws nothing: the engine goes on at full speed until it is told. To be called whenever its size changes.
pub fn rest(window: &WebviewWindow) {
    let is_down = window.is_minimized().unwrap_or(false);
    turn(window, is_down, |now| &mut now.down);
}

/// From now on this window also rests while other windows lie over all of it. Never one of a display: that is what somebody looks at.
pub fn rests(window: &WebviewWindow) {
    if let Ok(handle) = window.hwnd() {
        let engine = window.state::<Engine>();
        let handle = handle.0 as isize;
        engine.now().rest.insert(window.label().to_owned(), handle);
    }
}

/// Looks for as long as the app runs whether those windows are covered. One rests when it has been so for a while, and goes on at once.
pub fn keep(app: &AppHandle) {
    let mut since: HashMap<String, Instant> = HashMap::new();
    loop {
        let (all, covered) = {
            let engine = app.state::<Engine>();
            let now = engine.now();
            (now.rest.clone(), now.covered.clone())
        };
        let is_under =
            |label: &String| all.get(label).is_some_and(|w| covered::is_covered(*w as _));
        let under = all.keys().filter(|label| is_under(label));
        since = under
            .map(|label| {
                (
                    label.clone(),
                    since.get(label).copied().unwrap_or_else(Instant::now),
                )
            })
            .collect();
        let mut pause = SELDOM;
        for label in all.keys() {
            let is_covered = since.get(label).is_some_and(|at| at.elapsed() >= SETTLES);
            if is_covered {
                pause = OFTEN;
            }
            if is_covered != covered.contains(label)
                && let Some(window) = app.get_webview_window(label)
            {
                turn(&window, is_covered, |now| &mut now.covered);
            }
        }
        std::thread::sleep(pause);
    }
}

/// Notes this of the window, and tells its engine when that makes a difference.
fn turn(window: &WebviewWindow, is_so: bool, which: fn(&mut Now) -> &mut HashSet<String>) {
    let label = window.label();
    let has_changed = {
        let engine = window.state::<Engine>();
        let mut now = engine.now();
        let was = now.is_unseen(label);
        let of = which(&mut now);
        if is_so {
            of.insert(label.to_owned());
        } else {
            of.remove(label);
        }
        now.is_unseen(label) != was
    };
    if has_changed {
        let own = window.clone();
        let _ = window.with_webview(move |webview| {
            // As it is by now: another word can have come in between.
            let is_seen = !own.state::<Engine>().now().is_unseen(own.label());
            // SAFETY: the engine is alive while Tauri shows it to us.
            let done = unsafe { webview.controller().SetIsVisible(is_seen) };
            if let Err(e) = done {
                log::say(&format!("a window can't rest or go on: {e}"));
            }
        });
    }
}

/// For a live engine, on its own thread.
unsafe fn hear(core: &ICoreWebView2, window: &WebviewWindow) -> windows_core::Result<()> {
    let own = window.clone();
    let failed = ProcessFailedEventHandler::create(Box::new(move |core, args| {
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
        if let (Some(core), Some(args)) = (core, args) {
            // SAFETY: both are the engine's own, for the length of this call, and the number outlives it.
            unsafe { args.ProcessFailedKind(&mut kind)? };
            ended(&own, &core, kind);
        }
        Ok(())
    }));
    let own = window.clone();
    let moved = SourceChangedEventHandler::create(Box::new(move |core, _| {
        let mut address = PWSTR::null();
        // SAFETY: the text is the engine's, and is ours to give back, which `take_pwstr` does.
        if let Some(core) = core
            && unsafe { core.Source(&mut address) }.is_ok()
        {
            went(&own, &take_pwstr(address));
        }
        Ok(())
    }));
    let mut token = 0;
    // SAFETY: as this function asks, and the number outlives both calls.
    unsafe {
        core.add_ProcessFailed(&failed, &mut token)?;
        core.add_SourceChanged(&moved, &mut token)
    }
}

/// A page can also show nothing yet, or a fault of the engine: that is no place to come back to. What a display's page has after its `#` is
/// its key, and that is kept nowhere.
fn place(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    let is_studio = url.path().starts_with("/studio/");
    is_studio.then(|| url.fragment().map(str::to_owned))?
}

fn went(window: &WebviewWindow, address: &str) {
    if let Some(at) = place(address) {
        let engine = window.state::<Engine>();
        engine.now().at.insert(window.label().to_owned(), at);
    }
}

/// One of the engine's processes ended. The others than these two it starts again by itself, and a page that only doesn't answer can do so
/// again.
fn ended(window: &WebviewWindow, core: &ICoreWebView2, kind: COREWEBVIEW2_PROCESS_FAILED_KIND) {
    let label = window.label();
    let is_whole = kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED;
    if !is_whole && kind != COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
        log::say(&format!(
            "the web engine had a fault ({}) in {label}",
            kind.0
        ));
        return;
    }
    log::say(&format!("the web engine ended under {label} ({})", kind.0));
    let comes = counts(window);
    // What is left of a page that crashed can hold its address, and a display's has its key in it: that one opens anew, with another key.
    if comes && !is_whole && !displays::is_one(label) {
        // SAFETY: the engine is alive: only what drew this page is gone, and this starts another one.
        if let Err(e) = unsafe { core.Reload() } {
            log::say(&format!("{label} can't be loaded again: {e}"));
        }
        return;
    }
    replace(window, comes);
}

/// The engine of this window ended once more. Whether the window comes back.
fn counts(window: &WebviewWindow) -> bool {
    let engine = window.state::<Engine>();
    let mut now = engine.now();
    let ends = now.ends.entry(window.label().to_owned()).or_default();
    comes_back(ends, Instant::now())
}

/// Another window comes for this one, or none.
fn replace(window: &WebviewWindow, comes: bool) {
    let app = window.app_handle().clone();
    let label = window.label().to_owned();
    // A window can't go while its own engine is telling this.
    std::thread::spawn(move || {
        if displays::is_one(&label) {
            displays::engine_ended(&app, &label, comes);
        } else if comes {
            come_back(&app, &label);
        } else {
            stay_away(&app, &label);
        }
    });
}

/// Another window in the place of this one. It is as it was: minimised too.
fn come_back(app: &AppHandle, label: &str) {
    let engine = app.state::<Engine>();
    let _turn = engine.turn.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    let was_down = window.is_minimized().unwrap_or(false);
    {
        let mut now = engine.now();
        now.coming.insert(label.to_owned());
        now.down.remove(label);
        now.covered.remove(label);
        now.rest.remove(label);
    }
    go(app, &window);
    windows::come_back(app, label, was_down);
    engine.now().coming.remove(label);
}

/// Has it go, and waits until it has.
pub fn go(app: &AppHandle, window: &WebviewWindow) {
    let _ = window.destroy();
    let began = Instant::now();
    while app.get_webview_window(window.label()).is_some() && began.elapsed() < GOES {
        std::thread::sleep(LOOK);
    }
}

fn stay_away(app: &AppHandle, label: &str) {
    let engine = app.state::<Engine>();
    let _turn = engine.turn.lock().unwrap_or_else(PoisonError::into_inner);
    let say = "the web engine that shows Sidegrid's windows stopped again and again.";
    log::say(say);
    engine.now().coming.insert(label.to_owned());
    rescue::engine_ended(app, label, Fault::new(Kind::Window, say));
    if let Some(window) = app.get_webview_window(label) {
        go(app, &window);
    }
    engine.now().coming.remove(label);
}

#[test]
fn the_key_of_a_display_is_no_place() {
    let at = |address| place(address);
    let studio = at("http://studio.localhost:3922/studio/?window=help#displays");
    assert_eq!(studio.as_deref(), Some("displays"));
    assert_eq!(at("http://localhost:3922/#0123abcd"), None);
}

#[test]
fn a_window_that_ends_again_and_again_stays_away() {
    let began = Instant::now();
    let at = |seconds| began + Duration::from_secs(seconds);
    let mut ends = Vec::new();
    let came: Vec<bool> = [0, 5, 10, 15].map(|s| comes_back(&mut ends, at(s))).into();
    assert_eq!(came, [true, true, false, false]);
    // One now and then is no round, however often.
    let mut ends = Vec::new();
    assert!((0..50).all(|n| comes_back(&mut ends, at(n * 61))));
}
