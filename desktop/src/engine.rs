//! The web engine below our windows. It can end under them, and Tauri doesn't say so on Windows. A window whose engine is gone comes back
//! where it was, but not for ever.
#![allow(unsafe_code)]
// The calls of WebView2 itself. All of them are made on the thread of the windows, where Tauri and the engine call us.
use crate::fault::{Fault, Kind};
use crate::{covered, displays, rescue, sites, windows};
use sidegrid_server::log;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, Url, WebviewWindow};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED, ICoreWebView2, ICoreWebView2_6,
    ICoreWebView2_11, ICoreWebView2ContextMenuRequestedEventArgs,
};
use webview2_com::{
    ContextMenuRequestedEventHandler, ProcessFailedEventHandler, SourceChangedEventHandler,
    take_pwstr,
};
use windows_core::{BOOL, Interface, PWSTR};

/// So often within this time a window comes back. The next time it stays away.
const TIMES: usize = 2;
const WITHIN: Duration = Duration::from_secs(120);
/// How long a window has to go before another one takes its name.
const GOES: Duration = Duration::from_secs(5);
const LOOK: Duration = Duration::from_millis(20);
/// So long at most until it is looked again whether a window lies wholly under others, when Windows says nothing of a change.
const SELDOM: Duration = Duration::from_secs(1);
/// And so long at least between two looks: a change comes with many words.
const PAUSE: Duration = Duration::from_millis(100);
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
    /// The windows whose engine was told so.
    told_down: HashSet<String>,
    /// Those that rest when nobody sees them, with their handles.
    rest: HashMap<String, isize>,
    /// Of those, the ones that lie wholly under other windows.
    covered: HashSet<String>,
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
        now.told_down.remove(label);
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

/// The engine shows no menu of its own in this window, neither for the page nor for one in a frame: after a long press nobody could close it
/// with a finger that is read over USB. Not by a setting, which only counts for the next page.
pub fn shows_no_menu(window: &WebviewWindow) {
    // SAFETY: it is the engine's own, for the length of the call.
    on_menu(window, |args| unsafe { args.SetHandled(true) });
}

/// `does` is what happens each time the engine is about to show its menu.
fn on_menu(
    window: &WebviewWindow,
    does: fn(&ICoreWebView2ContextMenuRequestedEventArgs) -> windows_core::Result<()>,
) {
    let asked = window.with_webview(move |webview| {
        let shown = ContextMenuRequestedEventHandler::create(Box::new(move |_, args| {
            args.map_or(Ok(()), |args| does(&args))
        }));
        let mut token = 0;
        // SAFETY: the engine is alive while Tauri shows it to us, it holds the handler itself, and the number outlives the call.
        let done = unsafe {
            let core = webview.controller().CoreWebView2();
            core.and_then(|core| {
                core.cast::<ICoreWebView2_11>()?
                    .add_ContextMenuRequested(&shown, &mut token)
            })
        };
        if let Err(e) = done {
            log::say(&format!("the web engine's menu can't be changed: {e}"));
        }
    });
    if let Err(e) = asked {
        log::say(&format!("the web engine's menu can't be changed: {e}"));
    }
}

/// What stays of the engine's menu in a window of ours, by its own names: what is done with text. Back, Refresh, Save as and Print are a
/// browser's.
const FOR_TEXT: [&str; 7] = [
    "undo",
    "redo",
    "cut",
    "copy",
    "paste",
    "pasteAndMatchStyle",
    "selectAll",
];

/// In this window the engine's menu is only for text: in a field, or on what is selected. Anywhere else there is none.
pub fn shows_menu_for_text(window: &WebviewWindow) {
    // SAFETY: they are the engine's own, for the length of the call, and it is on its thread.
    on_menu(window, |args| unsafe { only_for_text(args) });
}

/// For the length of the engine's call, on its thread.
unsafe fn only_for_text(
    args: &ICoreWebView2ContextMenuRequestedEventArgs,
) -> windows_core::Result<()> {
    // SAFETY: as this function asks. Each number outlives its call, and a name is ours to give back, which `take_pwstr` does.
    unsafe {
        let target = args.ContextMenuTarget()?;
        let (mut is_field, mut is_selected) = (BOOL::default(), BOOL::default());
        target.IsEditable(&mut is_field)?;
        target.HasSelection(&mut is_selected)?;
        if !is_field.as_bool() && !is_selected.as_bool() {
            return args.SetHandled(true);
        }
        let items = args.MenuItems()?;
        let mut count = 0;
        items.Count(&mut count)?;
        // From the last one: each that goes moves those after it.
        for at in (0..count).rev() {
            let mut name = PWSTR::null();
            items.GetValueAtIndex(at)?.Name(&mut name)?;
            if !FOR_TEXT.contains(&take_pwstr(name).as_str()) {
                items.RemoveValueAtIndex(at)?;
            }
        }
        items.Count(&mut count)?;
        if count == 0 {
            args.SetHandled(true)?;
        }
        Ok(())
    }
}

/// Shows the engine's own list of what it runs: each window and page with its memory and processor. It is a window of the engine.
#[tauri::command]
pub fn open_tasks(window: WebviewWindow) {
    let asked = window.with_webview(|webview| {
        // SAFETY: the engine is alive while Tauri shows it to us.
        let done = unsafe {
            let core = webview.controller().CoreWebView2();
            core.and_then(|core| core.cast::<ICoreWebView2_6>()?.OpenTaskManagerWindow())
        };
        if let Err(e) = done {
            log::say(&format!(
                "the web engine's task manager can't be opened: {e}"
            ));
        }
    });
    if let Err(e) = asked {
        log::say(&format!(
            "the web engine's task manager can't be opened: {e}"
        ));
    }
}

/// A minimised window draws nothing: the engine goes on at full speed until it is told. To be called whenever its size changes.
pub fn rest(window: &WebviewWindow) {
    let is_down = window.is_minimized().unwrap_or(false);
    let label = window.label();
    let is_told = {
        let engine = window.state::<Engine>();
        let mut now = engine.now();
        if is_down {
            now.down.insert(label.to_owned());
        } else {
            now.down.remove(label);
        }
        now.told_down.contains(label) == is_down
    };
    if !is_told {
        tell(window);
    }
}

/// Tells the engine of a window whether that is minimised. What it didn't take is told again by `keep`.
fn tell(window: &WebviewWindow) {
    let own = window.clone();
    let _ = window.with_webview(move |webview| {
        let engine = own.state::<Engine>();
        let is_down = engine.now().down.contains(own.label());
        // SAFETY: the engine is alive while Tauri shows it to us. No lock is held: it can call us meanwhile.
        match unsafe { webview.controller().SetIsVisible(!is_down) } {
            Ok(()) if is_down => _ = engine.now().told_down.insert(own.label().to_owned()),
            Ok(()) => _ = engine.now().told_down.remove(own.label()),
            Err(e) => log::say(&format!("a window can't rest or go on: {e}")),
        }
    });
}

/// From now on this window also rests while other windows lie over all of it. Never one of a display: that is what somebody looks at.
pub fn rests(window: &WebviewWindow) {
    if let Ok(handle) = window.hwnd() {
        let engine = window.state::<Engine>();
        let handle = handle.0 as isize;
        engine.now().rest.insert(window.label().to_owned(), handle);
    }
}

/// Tells the page whether its window is covered (web/studio/rest.ts). It stops by itself then, and its last picture stays: the engine must
/// not be told that nobody sees the window, or Windows' small pictures of it and whoever shares it have nothing. Also for a page that has
/// just come.
pub fn say_covered(window: &WebviewWindow) {
    let is = window
        .state::<Engine>()
        .now()
        .covered
        .contains(window.label());
    let _ = window.eval(format!(
        "dispatchEvent(new CustomEvent('sidegrid-rest', {{ detail: {is} }}));"
    ));
}

/// Looks for as long as the app runs whether those windows are covered. One rests when it has been so for a while.
pub fn keep(app: &AppHandle) {
    let notices = covered::Notices::begin();
    let mut since: HashMap<String, Instant> = HashMap::new();
    loop {
        let all: Vec<(String, isize, bool)> = {
            let engine = app.state::<Engine>();
            let now = engine.now();
            let is_told = |label| now.down.contains(label) == now.told_down.contains(label);
            let all = now.rest.iter();
            all.map(|(label, handle)| (label.clone(), *handle, is_told(label)))
                .collect()
        };
        since.retain(|label, _| all.iter().any(|(own, ..)| own == label));
        for (label, handle, is_told) in all {
            let is_covered = if covered::is_covered(handle as _) {
                let since = since.entry(label.clone()).or_insert_with(Instant::now);
                since.elapsed() >= SETTLES
            } else {
                since.remove(&label);
                false
            };
            let Some(window) = app.get_webview_window(&label) else {
                continue;
            };
            if !is_told {
                tell(&window);
            }
            let has_changed = {
                let engine = window.state::<Engine>();
                let covered = &mut engine.now().covered;
                if is_covered {
                    covered.insert(label)
                } else {
                    covered.remove(&label)
                }
            };
            if has_changed {
                say_covered(&window);
            }
        }
        std::thread::sleep(PAUSE);
        notices.wait(SELDOM);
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
        now.told_down.remove(label);
        now.covered.remove(label);
        now.rest.remove(label);
    }
    go(app, &window);
    windows::come_back(app, label, was_down);
    engine.now().coming.remove(label);
}

/// Has it go, and waits until it has.
pub fn go(app: &AppHandle, window: &WebviewWindow) {
    sites::leave(app, window.label());
    let _ = window.destroy();
    let began = Instant::now();
    while app.get_webview_window(window.label()).is_some() && began.elapsed() < GOES {
        std::thread::sleep(LOOK);
    }
}

fn stay_away(app: &AppHandle, label: &str) {
    let engine = app.state::<Engine>();
    let _turn = engine.turn.lock().unwrap_or_else(PoisonError::into_inner);
    let say = "WebView2 stopped repeatedly.";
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
