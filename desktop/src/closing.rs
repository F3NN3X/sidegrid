//! A window closes when its page has saved what waits. The page says how far it is, and the clock is here: one that says nothing never
//! keeps its window open.
use crate::came::ask;
use crate::displays::{self, Displays};
use crate::server::Keeper;
use crate::{rescue, running, windows};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, CloseRequestApi, Manager, WebviewWindow};

/// How long a page has to say anything. One that hangs, still loads or isn't ours doesn't.
const SIGN: Duration = Duration::from_secs(2);
const SAVE: Duration = Duration::from_secs(3);
const LOOK: Duration = Duration::from_millis(50);

struct Clock {
    /// Another one for each clock, so one that was stopped or replaced closes nothing.
    number: u64,
    saves: bool,
    /// It was pressed again before the page said anything: then nobody waits for the saving.
    again: bool,
}

#[derive(Default)]
struct Now {
    last: u64,
    clocks: HashMap<String, Clock>,
    /// The windows that said whether something in them isn't saved.
    unsaved: HashMap<String, bool>,
}

/// The windows that are about to close, by name. One that asks the user isn't: it stays until the answer.
#[derive(Default)]
pub struct Closing(Mutex<Now>);

impl Closing {
    fn now(&self) -> MutexGuard<'_, Now> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_on(&self, window: &WebviewWindow) -> bool {
        self.now().clocks.contains_key(window.label())
    }

    /// It stays, or it is gone.
    pub fn forget(&self, window: &WebviewWindow) {
        self.now().clocks.remove(window.label());
    }
}

/// The X, Alt+F4 or the taskbar. A second time it doesn't wait for what is being saved, but the user is still asked.
pub fn pressed(window: &WebviewWindow, api: &CloseRequestApi) {
    let closing = window.state::<Closing>();
    let is_on = match closing.now().clocks.get_mut(window.label()) {
        Some(clock) if clock.saves => return,
        Some(clock) => {
            clock.again = true;
            true
        }
        None => false,
    };
    api.prevent_close();
    if !is_on {
        tell(window, true);
    }
}

/// Tells the page (web/studio/frame/closing.ts). `asks`: the user can still say no.
fn tell(window: &WebviewWindow, asks: bool) {
    close_after(window, SIGN, false);
    let _ = window.eval(format!(
        "dispatchEvent(new CustomEvent('sidegrid-closing', {{ detail: {{ asks: {asks} }} }}));"
    ));
}

/// What a page answers, about its own window only.
#[tauri::command]
pub fn closing(window: WebviewWindow, how: &str) {
    match how {
        "asks" => {
            window.state::<Closing>().forget(&window);
            // Closed from the taskbar it can be minimised, and nobody would see the question.
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
        "saves" => {
            let closing = window.state::<Closing>();
            let again = closing.now().clocks.get(window.label()).map(|c| c.again) == Some(true);
            close_after(&window, if again { Duration::ZERO } else { SAVE }, true);
        }
        // Without a clock it was opened again meanwhile, and stays.
        "done" if window.state::<Closing>().is_on(&window) => {
            close_after(&window, Duration::ZERO, true);
        }
        "unsaved" | "saved" => {
            let closing = window.state::<Closing>();
            let mut now = closing.now();
            now.unsaved
                .insert(window.label().to_owned(), how == "unsaved");
        }
        _ => {}
    }
}

/// Asks every window whether what was typed in it would be lost. When there is one, it comes to the front, and the error says so. `by` is
/// the window where the user is.
pub fn all_saved(app: &AppHandle, by: &str) -> Result<(), String> {
    let closing = app.state::<Closing>();
    closing.now().unsaved.clear();
    let mut asked: Vec<WebviewWindow> = windows::ours(app);
    // One that shows a page of the engine's own, because nobody answered, has nothing in it.
    asked.retain(|window| {
        let is_ours = |url: tauri::Url| url.path().starts_with("/studio/");
        window.label() != rescue::LABEL && window.url().is_ok_and(is_ours)
    });
    for window in &asked {
        let _ = window.eval("dispatchEvent(new CustomEvent('sidegrid-unsaved'));");
    }
    let until = Instant::now() + SIGN;
    let of = |window: &WebviewWindow| closing.now().unsaved.get(window.label()).copied();
    while asked.iter().any(|window| of(window).is_none()) && Instant::now() < until {
        std::thread::sleep(LOOK);
    }
    // One that was closed meanwhile says nothing more.
    asked.retain(|window| app.get_webview_window(window.label()).is_some());
    let unsaved = asked.iter().find(|window| of(window) == Some(true));
    let silent = asked.iter().find(|window| of(window).is_none());
    let Some(window) = unsaved.or(silent) else {
        return Ok(());
    };
    let is_here = window.label() == by;
    if !is_here {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
    let name = match window.label() {
        _ if is_here => "this window",
        "studio" => "Studio",
        "settings" => "Settings",
        _ => "Help",
    };
    if unsaved.is_none() {
        return Err(format!(
            "{name} isn't responding. Check for unsaved changes before closing it and retrying."
        ));
    }
    if is_here {
        return Err(
            "Choose Later. Save or discard changes in this window, then install the update."
                .to_string(),
        );
    }
    let _ = window
        .eval("dispatchEvent(new CustomEvent('sidegrid-unsaved', { detail: { leads: true } }));");
    Err(format!(
        "Save or discard changes in {name}, then try again."
    ))
}

/// Always from a thread of its own: a window can't go while its page's call is being handled.
fn close_after(window: &WebviewWindow, limit: Duration, saves: bool) {
    let number = {
        let closing = window.state::<Closing>();
        let mut now = closing.now();
        now.last += 1;
        let number = now.last;
        let clock = Clock {
            number,
            saves,
            again: false,
        };
        now.clocks.insert(window.label().to_owned(), clock);
        number
    };
    let window = window.clone();
    std::thread::spawn(move || {
        std::thread::sleep(limit);
        let closing = window.state::<Closing>();
        let is_on = closing.now().clocks.get(window.label()).map(|c| c.number) == Some(number);
        if is_on {
            let _ = window.destroy();
        }
    });
}

/// The user wants the app to close. When something outside it changes with that, they are asked first: the installer and the end of Windows'
/// session never come here.
pub fn quit_asked(app: &AppHandle) {
    static ASKS: AtomicBool = AtomicBool::new(false);
    if ASKS.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let run = app.state::<Keeper>().run();
        let say = run.and_then(|run| running::before_quit(&run));
        let quits = say.is_none_or(|say| ask::quits(&say));
        ASKS.store(false, Ordering::SeqCst);
        if quits {
            quit(&app);
        }
    });
}

/// Every window saves, without a question, and then the app ends.
pub fn quit(app: &AppHandle) {
    let app = app.clone();
    app.state::<Displays>().end();
    std::thread::spawn(move || {
        for window in app.webview_windows().values() {
            // Those pages have nothing to save.
            if window.label() == rescue::LABEL || displays::is_one(window.label()) {
                let _ = window.destroy();
            } else {
                tell(window, false);
            }
        }
        let until = Instant::now() + SIGN + SAVE;
        while !app.webview_windows().is_empty() && Instant::now() < until {
            std::thread::sleep(LOOK);
        }
        app.exit(0);
    });
}
