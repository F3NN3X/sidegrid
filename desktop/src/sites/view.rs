//! The engine of the sites, all of it on the thread of the windows: one for all windows, so they share the sign-ins, and a view for each
//! card. A view is drawn into the window below everything that the window has as a child, which is our own page.
//! What the engine does later it leaves in a place of its own (`Made`, `State`), and the next [`show`] goes on with that: nothing here is
//! called while it is being changed. A page asks often enough, and the watcher in `super` does too.
#![allow(unsafe_code)]
// The calls of WebView2 and of Windows' composition.
use super::client::Client;
use super::guard::{self, Refused, Rules, Turned};
use super::{MOST, Place, Site, Spot, sign_in};
use crate::running::May;
use crate::windows::own_web_folder;
use serde::{Deserialize, Serialize};
use serde_json::Value;
#[cfg(test)]
use serde_json::json;
use sidegrid_server::{log, store};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_COLOR, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, COREWEBVIEW2_MOUSE_EVENT_KIND,
    COREWEBVIEW2_MOUSE_EVENT_KIND_HORIZONTAL_WHEEL, COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE,
    COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOWN, COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_UP,
    COREWEBVIEW2_MOUSE_EVENT_KIND_MOVE, COREWEBVIEW2_MOUSE_EVENT_KIND_WHEEL,
    COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS, COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_LEFT_BUTTON,
    COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE, COREWEBVIEW2_PROCESS_FAILED_KIND,
    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED, COREWEBVIEW2_PROCESS_FAILED_REASON,
    COREWEBVIEW2_WEB_ERROR_STATUS, COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED,
    COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN, CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2,
    ICoreWebView2_2, ICoreWebView2_19, ICoreWebView2CallDevToolsProtocolMethodCompletedHandler,
    ICoreWebView2CompositionController, ICoreWebView2Controller, ICoreWebView2Controller2,
    ICoreWebView2Environment3, ICoreWebView2EnvironmentOptions,
    ICoreWebView2ProcessFailedEventArgs, ICoreWebView2ProcessFailedEventArgs2,
};
use webview2_com::{
    CreateCoreWebView2CompositionControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, DOMContentLoadedEventHandler,
    NavigationCompletedEventHandler, ProcessFailedEventHandler, take_pwstr,
};
use windows::Win32::Foundation::{E_FAIL, HWND, POINT, RECT};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
use windows_core::{HSTRING, Interface, PWSTR, Result, w};

/// Where the engine keeps the sign-ins, beside the one of our own windows.
const FOLDER: &str = "sites";
/// One that nobody has seen for so long is closed, and one of a screen that the display doesn't show, such as while an alert has another
/// one shown.
const UNSEEN: Duration = Duration::from_secs(5 * 60);
/// How long until a site that couldn't be reached is tried again, or an engine that didn't start.
const AGAIN: Duration = Duration::from_secs(15);
/// How long a page may take to come, until the button that loads it again goes to the address of its card.
const STUCK: Duration = Duration::from_secs(10);

/// A card that is to be seen now.
pub struct Want {
    pub spot: Spot,
    pub at: Place,
    /// None: it may not, or nobody could be asked yet.
    pub site: Option<Site>,
    pub is_asked: bool,
}

/// All that a window shows.
pub struct Wanted {
    pub cards: Vec<Want>,
    /// What of its screen may be there, seen or not.
    pub may: May,
    /// The name of that screen. None: it shows none.
    pub screen: Option<String>,
    /// None: nobody has said any yet, and those before hold.
    pub rules: Option<Rules>,
}

/// How a card is, for our page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Is {
    /// The user hasn't allowed that site, or it isn't one that may be kept.
    No,
    Waits,
    There,
    /// The site can't be reached. It is tried again.
    Silent,
    /// It began by going to another site, such as one to sign in once more, and that isn't opened here.
    Elsewhere,
    /// What drew it is gone.
    Ended,
    /// The engine can't be set up on this PC.
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Said {
    is: Is,
    /// What the site wanted and didn't get. Our page takes it, so it hears of each once.
    refused: Option<Refused>,
}

impl Said {
    /// For the page, which says it to whoever is there.
    fn told(mut self, key: &(String, Spot), house: &House) -> Self {
        let view = house.views.get(key);
        // While it loads nobody has pressed anything, and how that ended says more.
        if self.is != Is::Waits {
            let refused = view.and_then(|view| view.state.turned.told.take());
            self.refused = refused.filter(|_| self.is != Is::Elsewhere);
        }
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Does {
    Move,
    Down,
    Up,
    Leave,
    Wheel,
    Across,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Mouse {
    is: Does,
    x: f64,
    y: f64,
    /// How far a wheel was turned, as Windows counts it: 120 is one notch, up or to the right.
    #[serde(default)]
    by: i16,
    /// The left button is down.
    #[serde(default)]
    held: bool,
}

/// What the engine gives when it is ready.
type Made<T> = Rc<RefCell<Option<Result<T>>>>;

/// The engine, which all sites share, and with that their sign-ins.
struct Engine {
    made: Made<ICoreWebView2Environment3>,
    since: Instant,
    /// Its process ended, and nothing of it works any more.
    is_over: Rc<Cell<bool>>,
}

/// What the engine says of one view.
#[derive(Clone)]
struct State {
    is: Rc<Cell<Is>>,
    since: Rc<Cell<Instant>>,
    /// All of the guard is there, so it may be loaded.
    is_guarded: Rc<Cell<bool>>,
    turned: Rc<Turned>,
}

impl State {
    fn new() -> Self {
        Self {
            is: Rc::new(Cell::new(Is::Waits)),
            since: Rc::new(Cell::new(Instant::now())),
            is_guarded: Rc::default(),
            turned: Rc::default(),
        }
    }

    /// While its sign-in is renewed the card waits, and nothing of the site is drawn. It may only be let go with the view.
    fn covers(
        &self,
        core: &ICoreWebView2,
        device: &IDCompositionDevice,
        visual: &IDCompositionVisual,
    ) {
        // Not all of the state: that holds this.
        let (is, since) = (Rc::clone(&self.is), Rc::clone(&self.since));
        let (core, device, visual) = (core.clone(), device.clone(), visual.clone());
        let before = Cell::new((Is::Waits, Instant::now()));
        self.turned.trip.covers(Box::new(move |is_covered| {
            // Both, whatever comes of one of them.
            let turn = |is| deaf(&core, is).and(cover(&device, &visual, is));
            let done = turn(is_covered);
            if is_covered && done.is_err() {
                let _ = turn(false);
            }
            if let Err(e) = &done {
                log::say(&format!("a site can't be covered: {e}"));
            }
            if !is_covered {
                let (was, then) = before.get();
                is.set(was);
                since.set(then);
            } else if done.is_ok() {
                before.set((is.get(), since.get()));
                is.set(Is::Waits);
                since.set(Instant::now());
            }
            done.is_ok()
        }));
    }

    fn set(&self, is: Is) {
        self.is.set(is);
        self.since.set(Instant::now());
    }
}

/// Has the engine drop every key, finger and mouse for this page and those that come after it, or take them again. The display's window has
/// no focus, so no key should come, but another program could send one.
fn deaf(core: &ICoreWebView2, is: bool) -> Result<()> {
    let with = HSTRING::from(format!(r#"{{"ignore":{is}}}"#));
    // SAFETY: the engine is alive, and copies the texts.
    unsafe { core.CallDevToolsProtocolMethod(w!("Input.setIgnoreInputEvents"), &with, None) }
}

/// Has nothing of it drawn, or all of it again.
fn cover(device: &IDCompositionDevice, visual: &IDCompositionVisual, is: bool) -> Result<()> {
    // SAFETY: all of it is ours and alive.
    unsafe {
        if is {
            let none = device.CreateRectangleClip()?;
            none.SetRight2(0.0)?;
            none.SetBottom2(0.0)?;
            visual.SetClip(&none)?;
        } else {
            visual.SetClip(None)?;
        }
        device.Commit()
    }
}

/// A view that the engine made. It is closed when it is let go, so none is left behind whoever forgets it.
struct Parts {
    input: ICoreWebView2CompositionController,
    controller: ICoreWebView2Controller,
    core: ICoreWebView2,
}

impl Drop for Parts {
    fn drop(&mut self) {
        // SAFETY: it is ours, and nobody has it after this. One whose engine is gone only gives an error.
        let _ = unsafe { self.controller.Close() };
    }
}

struct View {
    address: String,
    client: Client,
    /// In percent. None: as the engine begins.
    zoom: Option<f64>,
    life: Life,
    made: Made<Parts>,
    state: State,
    visual: IDCompositionVisual,
    /// Where it was put, in px of the monitor. None: it isn't there yet.
    rect: Option<RECT>,
    /// Where that is on our page.
    at: Place,
    is_seen: bool,
}

/// How long a site stays.
struct Life {
    /// It goes on while nobody sees it.
    runs: bool,
    /// Since when nobody sees it, or didn't at last.
    unseen: Instant,
    /// Somebody saw it before that.
    was_hidden: bool,
    /// The screen that its card is on.
    screen: Option<String>,
    /// Since when the display shows another one.
    away: Option<Instant>,
}

/// Why a site is closed, for the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Why {
    /// It isn't there any more, isn't to keep the user signed in, or the user doesn't allow the site any more.
    Card,
    Other,
    Unseen,
    Screen,
    Many,
    Window,
    Failed,
    Ended,
}

impl Why {
    fn text(self) -> &'static str {
        match self {
            Self::Card => "its card is gone, or may not show it any more",
            Self::Other => "its card shows another address or another device",
            Self::Unseen => "nobody saw it for 5 minutes",
            Self::Screen => "the display has shown another screen for 5 minutes",
            Self::Many => "there are too many",
            Self::Window => "the display's window is gone",
            Self::Failed => "it couldn't be made, and is tried again",
            Self::Ended => "what drew it ended",
        }
    }
}

/// What of a window the sites are drawn into. It ends with this.
struct Root {
    /// The window itself: another one can have its name later.
    parent: HWND,
    device: IDCompositionDevice,
    _target: IDCompositionTarget,
    all: IDCompositionVisual,
}

#[derive(Default)]
struct House {
    engine: Option<Engine>,
    /// By the names of the windows.
    roots: HashMap<String, Root>,
    views: HashMap<(String, Spot), View>,
    /// Those that ended, until their card has gone: they aren't started again and again.
    ended: HashSet<(String, Spot)>,
    /// The windows whose page can be seen through.
    clear: HashSet<String>,
    rules: Rc<RefCell<Option<Rules>>>,
    is_said: bool,
}

thread_local! {
    static HOUSE: RefCell<House> = RefCell::default();
    static LATER: RefCell<Vec<Box<dyn FnOnce()>>> = RefCell::default();
}

/// Does it in a moment, with nothing of the engine under way: a view that is closed while the engine is telling us something can hang the
/// thread of all windows.
pub fn later(does: impl FnOnce() + 'static) {
    LATER.with(|all| all.borrow_mut().push(Box::new(does)));
    // SAFETY: the function is there for as long as the program. Without a timer it is done with the next one.
    unsafe { SetTimer(None, 0, 0, Some(now)) };
}

unsafe extern "system" fn now(_: HWND, _: u32, timer: usize, _: u32) {
    // SAFETY: it is the one that just rang.
    let _ = unsafe { KillTimer(None, timer) };
    for does in LATER.with(RefCell::take) {
        does();
    }
}

/// Does it with what there is. Nothing while somebody else is at it: Windows can call us in the middle of a call.
fn with<T>(does: impl FnOnce(&mut House) -> T) -> Option<T> {
    HOUSE.with(|house| Some(does(&mut *house.try_borrow_mut().ok()?)))
}

/// Shows these in this window and no others. Gives how each is, and whether there is still one in it, seen or not. `is_page`: our page asks,
/// and hears what they didn't get. Without rules those before still hold, and until there are some a site goes nowhere. `root`: the folder
/// with all that the user has.
pub fn show(
    label: &str,
    (parent, scale): (isize, f64),
    root: &Path,
    wanted: Wanted,
    is_page: bool,
) -> (Vec<Said>, bool) {
    let Wanted {
        cards,
        may,
        screen,
        rules,
    } = wanted;
    let wants = cards.as_slice();
    let waits = Said {
        is: Is::Waits,
        refused: None,
    };
    let none = || (vec![waits; wants.len()], true);
    with(|house| {
        if rules.is_some() {
            *house.rules.borrow_mut() = rules;
        }
        let parent = HWND(parent as _);
        if house
            .roots
            .get(label)
            .is_some_and(|root| root.parent != parent)
        {
            // They were of a window that has gone.
            house.forget(label);
        }
        house.tidy(label, wants, (&may, screen.as_deref()));
        let one = |want: &Want| {
            let said = house.one(label, (parent, scale), root, want);
            let key = (label.to_owned(), want.spot.clone());
            if is_page {
                said.told(&key, house)
            } else {
                said
            }
        };
        let all = wants.iter().map(one).collect();
        (all, house.settle(label))
    })
    .unwrap_or_else(none)
}

impl House {
    /// Takes away what isn't wanted any more: at once when it may not, and what nobody sees after a while.
    fn tidy(&mut self, label: &str, wants: &[Want], (may, screen): (&May, Option<&str>)) {
        let is_over = |engine: &Engine| {
            let has_failed = matches!(*engine.made.borrow(), Some(Err(_)));
            engine.is_over.get() || has_failed && engine.since.elapsed() >= AGAIN
        };
        if self.engine.as_ref().is_some_and(is_over) {
            self.engine = None;
            let all = std::mem::take(&mut self.views);
            for (of, view) in all {
                self.leave(&of.0, view, Why::Ended);
                self.ended.insert(of);
            }
        }
        let is_wanted = |spot: &Spot| wants.iter().any(|want| want.spot == *spot);
        self.ended
            .retain(|(of, spot)| of != label || is_wanted(spot));
        let own = self.views.keys().filter(|(of, _)| of == label);
        for key in own.cloned().collect::<Vec<_>>() {
            let want = wants.iter().find(|want| want.spot == key.1);
            let Some(view) = self.views.get_mut(&key) else {
                continue;
            };
            view.come_back(&self.rules);
            view.give_up(&self.rules);
            let site = may.get(&key.1);
            view.life.runs = site.map_or(view.life.runs, |site| site.runs);
            let is_seen = want.is_some() && site.is_some();
            if !is_seen {
                view.hide();
            }
            let is_same = site.is_some_and(|site| view.is_of(site));
            let seen = (view.address.as_str(), is_seen);
            let rules = self.rules.borrow();
            let over = view.life.over(
                seen,
                (site, is_same),
                screen,
                rules.as_ref(),
                Instant::now(),
            );
            let has_ended = view.state.is.get() == Is::Ended;
            if view.state.is.get() == Is::Failed {
                *view.made.borrow_mut() = Some(Err(E_FAIL.into()));
            }
            // It is tried once more.
            let has_failed = matches!(*view.made.borrow(), Some(Err(_)));
            let failed = has_failed && view.life.unseen.elapsed() >= AGAIN;
            let over = over.or(failed.then_some(Why::Failed));
            if let Some(why) = over.or(has_ended.then_some(Why::Ended))
                && let Some(view) = self.views.remove(&key)
            {
                self.leave(label, view, why);
                if has_ended && want.is_some() && over.is_none() {
                    self.ended.insert(key);
                }
            }
        }
        self.make_room(label, wants);
    }

    /// Of those that nobody sees, first those that are to go on stay, and then the ones that were seen last, as many as there is room for
    /// beside those that are wanted now.
    fn make_room(&mut self, label: &str, wants: &[Want]) {
        let is_wanted = |spot: &Spot| wants.iter().any(|want| want.spot == *spot);
        let own = self.views.iter();
        let own = own.filter(|((of, spot), _)| of == label && !is_wanted(spot));
        let unseen = own
            .map(|(key, view)| ((view.life.runs, view.life.unseen), key.clone()))
            .collect();
        let shown = wants.iter().filter(|want| want.site.is_some()).count();
        for key in too_many(shown, unseen) {
            if let Some(view) = self.views.remove(&key) {
                self.leave(label, view, Why::Many);
            }
        }
    }

    /// The window has gone, with all that was in it.
    fn forget(&mut self, label: &str) {
        for _ in self.views.extract_if(|(of, _), _| of == label) {
            say_closed(Why::Window);
        }
        self.ended.retain(|(of, _)| of != label);
        self.clear.remove(label);
        self.settle(label);
    }

    fn one(&mut self, label: &str, on: (HWND, f64), root: &Path, want: &Want) -> Said {
        let said = |is| Said { is, refused: None };
        let key = (label.to_owned(), want.spot.clone());
        let Some(site) = &want.site else {
            // One that is there stays for now, while the display shows another screen: this card is on its way out.
            let is_no = want.is_asked && !self.views.contains_key(&key);
            return said(if is_no { Is::No } else { Is::Waits });
        };
        if self.ended.contains(&key) {
            return said(Is::Ended);
        }
        let done = self.make(&key, on, root, (site, want.at));
        let done = done.and_then(|is_made| match self.views.get_mut(&key) {
            Some(view) if is_made => view.put(site.zoom, want.at, on.1, self.roots.get(label)),
            _ => Ok(()),
        });
        if let Err(e) = done {
            if !std::mem::replace(&mut self.is_said, true) {
                log::say(&format!("a site can't be shown in a display's window: {e}"));
            }
            return said(Is::Failed);
        }
        let Some(view) = self.views.get(&key) else {
            return said(Is::Waits);
        };
        said(view.state.is.get())
    }

    /// Has it made when it isn't there. Whether it can be put somewhere now.
    fn make(
        &mut self,
        key: &(String, Spot),
        (parent, scale): (HWND, f64),
        folder: &Path,
        (site, at): (&Site, Place),
    ) -> Result<bool> {
        if self.engine.is_none() {
            self.engine = Some(start(folder));
        }
        let Some(engine) = &self.engine else {
            return Ok(false);
        };
        let environment = match &*engine.made.borrow() {
            None => return Ok(false),
            Some(Err(e)) => return Err(e.clone()),
            Some(Ok(environment)) => environment.clone(),
        };
        if let Some(view) = self.views.get(key) {
            return match &*view.made.borrow() {
                None => Ok(false),
                Some(Err(e)) => Err(e.clone()),
                Some(Ok(_)) => Ok(true),
            };
        }
        if !self.roots.contains_key(&key.0) {
            self.roots.insert(key.0.clone(), root(parent)?);
        }
        let Some(root) = self.roots.get(&key.0) else {
            return Ok(false);
        };
        // SAFETY: the device is ours and alive, and so is what it makes.
        let visual = unsafe {
            let visual = root.device.CreateVisual()?;
            root.all.AddVisual(&visual, true, None)?;
            visual
        };
        let view = View {
            address: site.address.clone(),
            client: site.client.clone(),
            zoom: None,
            life: Life::new(site.runs),
            made: Rc::default(),
            state: State::new(),
            visual,
            rect: None,
            at: Place::default(),
            is_seen: false,
        };
        let asked = view.ask(
            &environment,
            (parent, rect(at, scale)),
            Rc::clone(&self.rules),
            Rc::clone(&engine.is_over),
            &root.device,
        );
        // Also when it went wrong: it isn't asked for at each look.
        if let Err(e) = &asked {
            *view.made.borrow_mut() = Some(Err(e.clone()));
        }
        self.views.insert(key.clone(), view);
        asked.map(|()| false)
    }

    /// Takes it out of the window, and closes it.
    fn leave(&self, label: &str, view: View, why: Why) {
        // Why it failed was said when it did, and it is tried again and again.
        if why != Why::Failed {
            say_closed(why);
        }
        if let Some(root) = self.roots.get(label) {
            // SAFETY: all of it is ours and alive.
            let _ = unsafe {
                let gone = root.all.RemoveVisual(&view.visual);
                gone.and_then(|()| root.device.Commit())
            };
        }
    }

    /// Lets go of what nobody needs any more. Whether there is still a view in this window.
    fn settle(&mut self, label: &str) -> bool {
        let is_there = self.views.keys().any(|(of, _)| of == label);
        if !is_there {
            self.roots.remove(label);
        }
        // One that is only starting is still wanted, and one that failed stays for a while, so that it isn't tried at each look.
        let is_ready = |engine: &Engine| matches!(*engine.made.borrow(), Some(Ok(_)));
        if self.views.is_empty()
            && !sign_in::is_any_open()
            && self.engine.as_ref().is_some_and(is_ready)
        {
            self.engine = None;
            log::say("the engine of the sites is closed: there is no site left");
        }
        is_there
    }
}

/// Without the address: it is nobody else's business which sites the user has.
fn say_closed(why: Why) {
    log::say(&format!("a site is closed: {}", why.text()));
}

/// Which of these go, so that with those that are shown there are no more than a window may have: those that nobody has seen for longest, and
/// last of all those that are to go on.
fn too_many<T>(shown: usize, mut unseen: Vec<((bool, Instant), T)>) -> impl Iterator<Item = T> {
    unseen.sort_by_key(|(how, _)| std::cmp::Reverse(*how));
    let gone = unseen.into_iter().skip(MOST.saturating_sub(shown));
    gone.map(|(_, one)| one)
}

/// Starts the engine, with its own folder. One that can't be started is there too, as one that failed: so it is tried again after a while,
/// and not at each look.
fn start(root: &Path) -> Engine {
    let made: Made<ICoreWebView2Environment3> = Rc::default();
    if let Err(e) = begin(root, &made) {
        *made.borrow_mut() = Some(Err(e));
    }
    Engine {
        made,
        since: Instant::now(),
        is_over: Rc::default(),
    }
}

fn begin(root: &Path, made: &Made<ICoreWebView2Environment3>) -> Result<()> {
    // What was to be deleted isn't used once more.
    store::sites::finish(root)?;
    // Only there: whoever is signed in to something stays that nowhere else.
    let folder = own_web_folder(root, FOLDER)?;
    let own = Rc::clone(made);
    let done =
        CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |how, engine| {
            let engine = how.and_then(|()| engine.ok_or_else(|| E_FAIL.into()));
            // Not of one that can't start: that is tried again and again, and said elsewhere.
            if engine.is_ok() {
                log::say("the engine of the sites has started");
            }
            *own.borrow_mut() = Some(engine.and_then(|engine| engine.cast()));
            Ok(())
        }));
    let folder = HSTRING::from(folder.as_os_str());
    let options = None::<&ICoreWebView2EnvironmentOptions>;
    // SAFETY: the engine copies the path, and holds the handler itself.
    unsafe { CreateCoreWebView2EnvironmentWithOptions(None, &folder, options, &done) }
}

/// A place in this window for what lies below all that is a child of it, which is our own page.
fn root(parent: HWND) -> Result<Root> {
    // SAFETY: the window is there: it is asked for on its own thread. All that is made here is ours.
    unsafe {
        let device: IDCompositionDevice = DCompositionCreateDevice(None::<&IDXGIDevice>)?;
        let target = device.CreateTargetForHwnd(parent, false)?;
        let all = device.CreateVisual()?;
        target.SetRoot(&all)?;
        device.Commit()?;
        Ok(Root {
            parent,
            device,
            _target: target,
            all,
        })
    }
}

impl Life {
    fn new(runs: bool) -> Self {
        Self {
            runs,
            unseen: Instant::now(),
            was_hidden: false,
            screen: None,
            away: None,
        }
    }

    /// Why the site has to go now, if it has to. While the display shows another screen, nobody has taken the card away: an alert can have
    /// that shown for a moment, and what plays goes on. `address`: what the site was opened with. `is_same`: that is what its card, `site`,
    /// still shows.
    fn over(
        &mut self,
        (address, is_seen): (&str, bool),
        (site, is_same): (Option<&Site>, bool),
        screen: Option<&str>,
        rules: Option<&Rules>,
        now: Instant,
    ) -> Option<Why> {
        let is_late = |since: Instant| now.saturating_duration_since(since) >= UNSEEN;
        if site.is_none() {
            let before = self.screen.as_deref();
            let is_elsewhere = before.is_some() && screen.is_some() && before != screen;
            if !is_elsewhere || !rules.is_some_and(|rules| rules.may_stay(address)) {
                return Some(Why::Card);
            }
            let away = *self.away.get_or_insert(now);
            // One that doesn't go on has no more time because of another screen.
            let is_unseen = !self.runs && is_late(self.unseen);
            return (is_late(away) || is_unseen).then_some(Why::Screen);
        }
        self.away = None;
        self.screen = screen.map(str::to_owned);
        if !is_same {
            return Some(Why::Other);
        }
        (!is_seen && !self.runs && is_late(self.unseen)).then_some(Why::Unseen)
    }
}

impl View {
    /// Back to its own address, from where it may not be any more since a site was taken off the list.
    fn come_back(&self, rules: &RefCell<Option<Rules>>) {
        let made = self.made.borrow();
        let Some(Ok(parts)) = made.as_ref() else {
            return;
        };
        if self.state.is.get() != Is::There {
            return;
        }
        let mut now = PWSTR::null();
        // SAFETY: the engine is alive, and the text is ours to give back.
        if unsafe { parts.core.Source(&mut now) }.is_err() {
            return;
        }
        let now = take_pwstr(now);
        let may = rules
            .borrow()
            .as_ref()
            .is_none_or(|rules| rules.may_go(&now));
        if !may && now != "about:blank" {
            log::say("a site goes back to the address of its card: it was where it may not be");
            self.state.set(Is::Waits);
            // SAFETY: as above, and it copies the text.
            let _ = unsafe { parts.core.Navigate(&HSTRING::from(&self.address)) };
        }
    }

    /// Back to its page from where its sign-in was to be renewed: somebody has to sign in.
    fn give_up(&self, rules: &RefCell<Option<Rules>>) {
        let made = self.made.borrow();
        let (Some(Ok(parts)), Is::Waits) = (made.as_ref(), self.state.is.get()) else {
            return;
        };
        let Some(back) = self.state.turned.trip.stays() else {
            return;
        };
        log::say("a site's sign-in isn't renewed by itself: the user has to sign in again");
        self.state.turned.told.set(Some(Refused::SignIn));
        let back = if back.is_empty() {
            &self.address
        } else {
            &back
        };
        // SAFETY: the engine is alive, and copies the text.
        let went = unsafe {
            // When the service never answered, the page is still open as it was.
            match home(Some(parts.core.clone()), rules) {
                Some(_) => parts.core.Stop(),
                None => parts.core.Navigate(&HSTRING::from(back)),
            }
        };
        if let Err(e) = went {
            log::say(&format!("a site doesn't go back to its page: {e}"));
            self.state.set(Is::Silent);
        }
    }

    /// How long its page is open, and when it was last hidden, for the log.
    fn was(&self) -> String {
        let open = match self.state.is.get() {
            Is::There => format!("open for {} s", self.state.since.get().elapsed().as_secs()),
            _ => "not there".into(),
        };
        let hidden = match self.life.was_hidden {
            true => format!("last hidden {} s ago", self.life.unseen.elapsed().as_secs()),
            false => "never hidden".into(),
        };
        format!("{open}, {hidden}")
    }

    /// Whether it is what this card shows.
    fn is_of(&self, site: &Site) -> bool {
        site.address == self.address && site.client == self.client
    }

    fn ask(
        &self,
        engine: &ICoreWebView2Environment3,
        (parent, rect): (HWND, RECT),
        rules: Rc<RefCell<Option<Rules>>>,
        is_over: Rc<Cell<bool>>,
        device: &IDCompositionDevice,
    ) -> Result<()> {
        // Whoever wants it can be gone by then.
        let (made, state) = (Rc::downgrade(&self.made), self.state.clone());
        let (visual, address) = (self.visual.clone(), self.address.clone());
        let own = Rc::clone(&rules);
        let device = device.clone();
        let client = self.client.clone();
        let done = CreateCoreWebView2CompositionControllerCompletedHandler::create(Box::new(
            move |how, input| {
                let input = how.and_then(|()| input.ok_or_else(|| E_FAIL.into()));
                let parts = match input.and_then(Parts::new) {
                    Ok(parts) => parts,
                    Err(e) => {
                        if let Some(made) = made.upgrade() {
                            *made.borrow_mut() = Some(Err(e));
                        }
                        return Ok(());
                    }
                };
                let begin = || {
                    parts.draw(&visual)?;
                    state.covers(&parts.core, &device, &visual);
                    parts.hear(&state, &is_over, &own)?;
                    // It has its size first: some sites only look at that once.
                    // SAFETY: the engine is alive.
                    unsafe { parts.controller.SetBounds(rect)? };
                    let (core, own) = (parts.core.clone(), state.clone());
                    let goes = move |how: Result<()>| {
                        own.is_guarded.set(how.is_ok());
                        // SAFETY: as above, and it copies the text.
                        let went =
                            how.and_then(|()| unsafe { core.Navigate(&HSTRING::from(&address)) });
                        // Without all of the guard it goes nowhere. It is closed at the next look: the engine hangs when that is done here.
                        if let Err(e) = went {
                            log::say(&format!("a site isn't loaded: {e}"));
                            own.set(Is::Failed);
                        }
                    };
                    guard::set(&parts.core, &rules, &state.turned, &client, None, goes)
                };
                let begun = begin();
                match (begun, made.upgrade()) {
                    (Ok(()), Some(made)) => *made.borrow_mut() = Some(Ok(parts)),
                    (begun, made) => {
                        if let (Err(e), Some(made)) = (begun, made) {
                            *made.borrow_mut() = Some(Err(e));
                        }
                        later(move || drop(parts));
                    }
                }
                Ok(())
            },
        ));
        // SAFETY: the engine and the window are alive, and it holds the handler itself.
        unsafe { engine.CreateCoreWebView2CompositionController(parent, &done) }
    }

    /// Puts it there and has it seen. A site that couldn't be reached is tried again now and then.
    fn put(&mut self, zoom: f64, at: Place, scale: f64, root: Option<&Root>) -> Result<()> {
        let made = self.made.borrow();
        let (Some(Ok(parts)), Some(root)) = (&*made, root) else {
            return Ok(());
        };
        self.at = at;
        let rect = rect(at, scale);
        // SAFETY: all of it is ours, alive, and on this thread. No text of ours outlives its call.
        unsafe {
            if self.rect != Some(rect) {
                self.visual.SetOffsetX2(rect.left as f32)?;
                self.visual.SetOffsetY2(rect.top as f32)?;
                parts.controller.SetBounds(rect)?;
                root.device.Commit()?;
                self.rect = Some(rect);
            }
            if self.zoom != Some(zoom) {
                parts.controller.SetZoomFactor(zoom / 100.0)?;
                self.zoom = Some(zoom);
            }
            if !self.is_seen {
                parts.rest(false);
                parts.controller.SetIsVisible(true)?;
                self.is_seen = true;
            }
            if self.state.is.get() == Is::Silent && self.state.since.get().elapsed() >= AGAIN {
                self.state.set(Is::Waits);
                parts.core.Navigate(&HSTRING::from(&self.address))?;
            }
        }
        Ok(())
    }

    fn hide(&mut self) {
        if !std::mem::replace(&mut self.is_seen, false) {
            return;
        }
        (self.life.unseen, self.life.was_hidden) = (Instant::now(), true);
        if let Some(Ok(parts)) = &*self.made.borrow() {
            // SAFETY: it is ours and alive. One whose engine is gone only gives an error.
            let _ = unsafe { parts.controller.SetIsVisible(false) };
            parts.rest(!self.life.runs);
        }
    }
}

impl Parts {
    /// What the engine made.
    fn new(input: ICoreWebView2CompositionController) -> Result<Self> {
        let controller: ICoreWebView2Controller = input.cast()?;
        // SAFETY: the engine is alive.
        let core = unsafe { controller.CoreWebView2()? };
        Ok(Self {
            input,
            controller,
            core,
        })
    }

    /// Has it drawn into this visual. It isn't seen before it is known where.
    fn draw(&self, visual: &IDCompositionVisual) -> Result<()> {
        // SAFETY: the engine is alive, and so is the visual.
        unsafe {
            self.controller.SetIsVisible(false)?;
            self.input.SetRootVisualTarget(visual)
        }
    }

    /// While nobody sees it, it gives back the memory it can do without. It goes on, only a little slower at first.
    fn rest(&self, is: bool) {
        let level = if is {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        };
        // SAFETY: the engine is alive. An older one has no such thing.
        let _ = self
            .core
            .cast::<ICoreWebView2_19>()
            .and_then(|core| unsafe { core.SetMemoryUsageTargetLevel(level) });
    }

    /// Hears how it goes on.
    fn hear(
        &self,
        state: &State,
        is_over: &Rc<Cell<bool>>,
        rules: &Rc<RefCell<Option<Rules>>>,
    ) -> Result<()> {
        let mut token = 0;
        let (own, held) = (state.clone(), Rc::clone(rules));
        let came = DOMContentLoadedEventHandler::create(Box::new(move |core, args| {
            let mut id = 0;
            if let Some(args) = args {
                // SAFETY: the arguments are the engine's own, for the length of this call, and the number outlives it.
                unsafe { args.NavigationId(&mut id)? };
            }
            if own.turned.trip.ends(id, home(core, &held).is_some()) {
                own.set(Is::There);
            }
            // The page that renews its sign-in, which nobody sees.
            if own.turned.trip.is_on() {
                return Ok(());
            }
            // Also with the engine's own page that says there is nothing. That it is one is told right after this.
            if own.is.get() == Is::Waits {
                own.set(Is::There);
            }
            Ok(())
        }));
        let (own, held) = (state.clone(), Rc::clone(rules));
        let went = NavigationCompletedEventHandler::create(Box::new(move |core, args| {
            let mut why = COREWEBVIEW2_WEB_ERROR_STATUS::default();
            let mut id = 0;
            if let Some(args) = args {
                // SAFETY: the arguments are the engine's own, for the length of this call, and the number outlives it.
                unsafe {
                    args.WebErrorStatus(&mut why)?;
                    args.NavigationId(&mut id)?;
                }
            }
            // Unknown is also what it says of a page that came with an error of the site's own.
            let is_fault = why != COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN
                && why != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED;
            let is_away = own.turned.away.take();
            let trip = &own.turned.trip;
            let home = home(core, &held);
            if trip.ends(id, home.is_some()) && home.is_some_and(|now| trip.is_back(&now)) {
                // The service gave no page, so the one from before is still there. When none was, it goes on as with any other.
                if own.is.get() == Is::There {
                    return Ok(());
                }
            }
            if trip.is_on() {
                // It is still away. It has a moment, also when nothing can be reached, and then goes back. When that brings no page of its
                // own either, it is tried again as any other.
                if trip.has_stayed() && trip.is_on_way(id) {
                    own.set(if is_away { Is::Elsewhere } else { Is::Silent });
                }
            } else if is_fault {
                own.set(Is::Silent);
            } else if is_away && own.is.get() == Is::Waits {
                own.set(Is::Elsewhere);
            } else if own.is.get() == Is::Waits {
                own.set(Is::There);
            }
            Ok(())
        }));
        let (own, is_over) = (state.clone(), Rc::clone(is_over));
        let last = Cell::new(None);
        let failed = ProcessFailedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            // SAFETY: as above.
            unsafe { args.ProcessFailedKind(&mut kind)? };
            // One that doesn't answer is told again every few seconds.
            if last.replace(Some(kind)) != Some(kind) {
                log::say(&format!("a site's engine: {}", fault(kind, &args)));
                // Not of a helper, which the page goes on without.
                if (0..=3).contains(&kind.0) {
                    own.turned
                        .notes
                        .take()
                        .iter()
                        .for_each(|line| log::say(line));
                }
            }
            let is_whole = kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED;
            is_over.set(is_over.get() || is_whole);
            if is_whole || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                own.set(Is::Ended);
            }
            Ok(())
        }));
        // SAFETY: the engine is alive and holds the handlers itself, and the number outlives the calls.
        unsafe {
            self.core
                .cast::<ICoreWebView2_2>()?
                .add_DOMContentLoaded(&came, &mut token)?;
            self.core.add_NavigationCompleted(&went, &mut token)?;
            self.core.add_ProcessFailed(&failed, &mut token)
        }
    }
}

/// The page that is open, when it is one that the card may have.
fn home(core: Option<ICoreWebView2>, rules: &RefCell<Option<Rules>>) -> Option<String> {
    let mut now = PWSTR::null();
    // SAFETY: the engine is alive, and the text is ours to give back.
    unsafe { core?.Source(&mut now) }.ok()?;
    let now = take_pwstr(now);
    let rules = rules.borrow();
    rules
        .as_ref()
        .is_some_and(|rules| rules.may_go(&now))
        .then_some(now)
}

/// What of the engine failed, and how, for the log. Never what was open: the arguments know that too.
fn fault(
    kind: COREWEBVIEW2_PROCESS_FAILED_KIND,
    args: &ICoreWebView2ProcessFailedEventArgs,
) -> String {
    let mut why = COREWEBVIEW2_PROCESS_FAILED_REASON::default();
    let (mut code, mut name) = (0, PWSTR::null());
    // An older engine doesn't say more.
    let more = args.cast::<ICoreWebView2ProcessFailedEventArgs2>();
    // SAFETY: the arguments are the engine's own while it calls us, what it writes outlives the calls, and the text is ours to give back.
    let more = more.and_then(|more| unsafe {
        more.Reason(&mut why)?;
        more.ExitCode(&mut code)?;
        more.ProcessDescription(&mut name)
    });
    let part = part_of(kind.0);
    if more.is_err() {
        return part.into();
    }
    let name = take_pwstr(name);
    let name = Some(name).filter(|name| !name.is_empty());
    let name = name.map_or_else(String::new, |name| format!(" ({name})"));
    format!("{part}{name}, {}, code {code:#x}", reason_of(why.0))
}

/// By the numbers of COREWEBVIEW2_PROCESS_FAILED_KIND.
fn part_of(kind: i32) -> &'static str {
    match kind {
        0 => "all of it ended",
        1 => "what draws the page ended",
        2 => "the page doesn't answer",
        3 => "what draws a frame in the page ended",
        4 => "a helper ended",
        5 => "the sandbox's helper ended",
        6 => "the graphics process ended",
        _ => "another part ended",
    }
}

/// By the numbers of COREWEBVIEW2_PROCESS_FAILED_REASON.
fn reason_of(why: i32) -> &'static str {
    match why {
        1 => "it didn't answer",
        2 => "somebody ended it",
        3 => "it crashed",
        4 => "it couldn't start",
        5 => "out of memory",
        6 => "its folder was deleted",
        _ => "unexpected",
    }
}

/// In px of the monitor, and never smaller than the hole in our page.
fn rect((left, top, right, bottom): Place, scale: f64) -> RECT {
    RECT {
        left: (left * scale).floor() as i32,
        top: (top * scale).floor() as i32,
        right: (right * scale).ceil() as i32,
        bottom: (bottom * scale).ceil() as i32,
    }
}

/// What a finger does on a site: `call` has it in px of our page. `done` hears of it, unless this is an error.
pub fn touch(
    label: &str,
    spot: &Spot,
    mut call: Value,
    done: &ICoreWebView2CallDevToolsProtocolMethodCompletedHandler,
) -> Result<()> {
    let found = with(|house| {
        let view = house.views.get(&(label.to_owned(), spot.clone()))?;
        let made = view.made.borrow();
        let parts = made.as_ref()?.as_ref().ok()?;
        // One that has just been hidden still hears that the fingers are gone.
        let is_open = view.is_seen || call["type"] == "touchCancel";
        let zoom = view.zoom.unwrap_or(100.0) / 100.0;
        let is_open = is_open && (!view.state.turned.trip.is_on() || call["type"] == "touchCancel");
        is_open.then(|| (parts.core.clone(), view.at, zoom))
    });
    let (core, (left, top, right, bottom), zoom) =
        found.flatten().ok_or_else(windows_core::Error::empty)?;
    for point in call["touchPoints"].as_array_mut().into_iter().flatten() {
        let on = |key: &str, from: f64, to: f64| {
            let at = point[key].as_f64()?;
            // The engine counts these in px of the site, and a mouse in those of the window.
            (from - 1.0..=to + 1.0)
                .contains(&at)
                .then_some((at - from) / zoom)
        };
        let (Some(x), Some(y)) = (on("x", left, right), on("y", top, bottom)) else {
            return Err(E_FAIL.into());
        };
        (point["x"], point["y"]) = (x.into(), y.into());
    }
    let call = HSTRING::from(call.to_string());
    // SAFETY: the engine is alive. It copies the text, and holds the handler itself.
    unsafe { core.CallDevToolsProtocolMethod(w!("Input.dispatchTouchEvent"), &call, done) }
}

/// What a press of the button loads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Loads {
    /// The page that is open there.
    Page,
    /// The address of the card.
    Address,
}

/// None: it is on its way, and whoever presses once more only has no patience. What is open would be lost.
fn loads(is: Is, since: Duration) -> Option<Loads> {
    match is {
        Is::There => Some(Loads::Page),
        Is::Waits if since < STUCK => None,
        _ => Some(Loads::Address),
    }
}

/// The user wants the site of this card loaded again, which is seen. One that ended may be made again.
pub fn once_more(label: &str, spot: Spot) {
    let found = with(|house| {
        let key = (label.to_owned(), spot);
        if house.ended.remove(&key) {
            log::say("a site is loaded again by its button, after it ended");
            return None;
        }
        let view = house.views.get(&key)?;
        // Another screen can have a card of the same name, and its site goes on hidden.
        if !(view.is_seen && view.state.is_guarded.get()) {
            return None;
        }
        let made = view.made.borrow();
        let parts = made.as_ref()?.as_ref().ok()?;
        let what = loads(view.state.is.get(), view.state.since.get().elapsed())?;
        log::say(&format!(
            "a site is loaded again by its button: {}",
            view.was()
        ));
        let notes = view.state.turned.notes.take();
        notes.iter().for_each(|line| log::say(line));
        let before = (view.state.is.get(), view.state.since.get());
        view.state.set(Is::Waits);
        view.state.turned.trip.anew();
        let state = view.state.clone();
        Some((
            parts.core.clone(),
            view.address.clone(),
            what,
            state,
            before,
        ))
    });
    let Some((core, address, what, state, (is, since))) = found.flatten() else {
        return;
    };
    // SAFETY: the engine is alive, and copies the text.
    let went = unsafe {
        match what {
            Loads::Page => core.Reload(),
            Loads::Address => core.Navigate(&HSTRING::from(address)),
        }
    };
    if let Err(e) = went {
        log::say(&format!("a site isn't loaded again: {e}"));
        // What was there still is.
        state.is.set(is);
        state.since.set(since);
    }
}

/// What the mouse does on a site, and the shape it has there. Nothing when it isn't seen, or that isn't on it.
pub fn mouse(label: &str, spot: &Spot, mouse: &Mouse) -> &'static str {
    let found = with(|house| {
        let view = house.views.get(&(label.to_owned(), spot.clone()))?;
        let made = view.made.borrow();
        let parts = made.as_ref()?.as_ref().ok()?;
        let rect = view
            .rect
            .filter(|_| view.is_seen && !view.state.turned.trip.is_on())?;
        Some((parts.input.clone(), view.at, rect))
    });
    let Some((input, (left, top, right, bottom), rect)) = found.flatten() else {
        return USUAL;
    };
    let is_on = (left..=right).contains(&mouse.x) && (top..=bottom).contains(&mouse.y);
    // What was pressed on it can be let go beside it.
    if !is_on && !matches!(mouse.is, Does::Up | Does::Leave) {
        return USUAL;
    }
    let scale = f64::from(rect.right - rect.left) / (right - left);
    let point = POINT {
        x: ((mouse.x - left) * scale) as i32,
        y: ((mouse.y - top) * scale) as i32,
    };
    let none = COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE;
    let (kind, keys, by, point): (COREWEBVIEW2_MOUSE_EVENT_KIND, _, i16, _) = match mouse.is {
        Does::Move => (
            COREWEBVIEW2_MOUSE_EVENT_KIND_MOVE,
            held(mouse.held),
            0,
            point,
        ),
        Does::Down => (
            COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOWN,
            held(true),
            0,
            point,
        ),
        Does::Up => (COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_UP, none, 0, point),
        Does::Leave => (
            COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE,
            none,
            0,
            POINT::default(),
        ),
        Does::Wheel => (COREWEBVIEW2_MOUSE_EVENT_KIND_WHEEL, none, mouse.by, point),
        Does::Across => (
            COREWEBVIEW2_MOUSE_EVENT_KIND_HORIZONTAL_WHEEL,
            none,
            mouse.by,
            point,
        ),
    };
    // SAFETY: the engine is alive, and everything is handed over by value.
    let _ = unsafe { input.SendMouseInput(kind, keys, i32::from(by) as u32, point) };
    let mut shape = 0;
    // The engine tells its page of the mouse first, so this can still be the one of a moment ago: ours asks once more.
    // SAFETY: as above, and the number outlives the call. One that the site has drawn itself has none.
    let _ = unsafe { input.SystemCursorId(&mut shape) };
    shape_of(shape)
}

const USUAL: &str = "default";

/// What CSS calls the mouse with this number of Windows'.
fn shape_of(number: u32) -> &'static str {
    match number {
        32513 => "text",
        32514 => "wait",
        32515 => "crosshair",
        32516 => "n-resize",
        32642 => "nwse-resize",
        32643 => "nesw-resize",
        32644 => "ew-resize",
        32645 => "ns-resize",
        32646 => "move",
        32648 => "not-allowed",
        32649 => "pointer",
        32650 => "progress",
        32651 => "help",
        _ => USUAL,
    }
}

fn held(is: bool) -> COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS {
    if is {
        COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_LEFT_BUTTON
    } else {
        COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE
    }
}

/// Whether our page in this window has to be made clear now, or solid again.
pub fn turns(label: &str, is_clear: bool) -> bool {
    let turned = with(|house| {
        if is_clear {
            house.clear.insert(label.to_owned())
        } else {
            house.clear.remove(label)
        }
    });
    turned == Some(true)
}

/// What shows where our page draws nothing: what lies behind it, or black.
pub fn see_through(page: &ICoreWebView2Controller, is_clear: bool) -> Result<()> {
    let color = COREWEBVIEW2_COLOR {
        A: if is_clear { 0 } else { 255 },
        ..Default::default()
    };
    // SAFETY: the engine is alive while Tauri shows it to us, and the colour is handed over by value.
    unsafe {
        page.cast::<ICoreWebView2Controller2>()?
            .SetDefaultBackgroundColor(color)
    }
}

/// Nobody sees any of this window now.
pub fn hide(label: &str) {
    with(|house| {
        let own = house.views.iter_mut().filter(|((of, _), _)| of == label);
        own.for_each(|(_, view)| view.hide());
    });
}

/// The window goes, with all that is in it.
pub fn leave(label: &str) {
    with(|house| house.forget(label));
}

/// The engine, for a window to sign in. None while it starts.
pub fn engine(root: &Path) -> Result<Option<ICoreWebView2Environment3>> {
    let found = with(|house| {
        let is_over =
            |engine: &Engine| engine.is_over.get() || matches!(*engine.made.borrow(), Some(Err(_)));
        // Whoever asks for this waits for it: one that failed is tried again at once.
        if house.engine.as_ref().is_none_or(is_over) {
            house.engine = Some(start(root));
        }
        house.engine.as_ref().map(|engine| Rc::clone(&engine.made))
    });
    let Some(made) = found.flatten() else {
        return Ok(None);
    };
    match &*made.borrow() {
        None => Ok(None),
        Some(Err(e)) => Err(e.clone()),
        Some(Ok(engine)) => Ok(Some(engine.clone())),
    }
}

/// The last window to sign in is closed: each site is loaded anew. Without any the engine isn't needed any more.
pub fn again() {
    let all = with(|house| {
        house.settle("");
        let views = house.views.values();
        let views = views.filter(|view| view.state.is_guarded.get());
        let one = |view: &View| {
            let made = view.made.borrow();
            let parts = made.as_ref()?.as_ref().ok()?;
            Some((parts.core.clone(), view.address.clone(), view.state.clone()))
        };
        views.filter_map(one).collect::<Vec<_>>()
    });
    let all = all.unwrap_or_default();
    if !all.is_empty() {
        log::say("each site is loaded again: the last window to sign in was closed");
    }
    for (core, address, state) in all {
        state.set(Is::Waits);
        state.turned.trip.anew();
        // SAFETY: the engine is alive, and copies the text.
        let _ = unsafe { core.Navigate(&HSTRING::from(address)) };
    }
}

/// The app ends, or all that the engine has kept goes.
pub fn end() {
    sign_in::end();
    with(|house| {
        if house.engine.is_some() {
            log::say("the engine of the sites is closed: Sidegrid ends, or the user is signed out");
        }
        *house = House::default();
    });
}

#[test]
fn a_window_keeps_what_was_seen_last_and_no_more_than_it_may_have() {
    let now = Instant::now();
    let all = |many: u64| {
        let one = |i| ((false, now + Duration::from_secs(i)), i);
        // The one that was seen last isn't the last in the list.
        (0..many).rev().map(one).collect::<Vec<_>>()
    };
    let gone = |shown, many| too_many(shown, all(many)).collect::<Vec<_>>();
    assert!(gone(0, 8).is_empty() && gone(3, 5).is_empty());
    assert_eq!(gone(1, 8), [0]);
    assert_eq!(gone(3, 7), [1, 0]);
    assert_eq!(gone(8, 2), [1, 0]);
    let mut music = all(3);
    music.push(((true, now), 9));
    assert_eq!(
        too_many(6, music).collect::<Vec<_>>(),
        [1, 0],
        "that goes on"
    );
}

#[test]
fn a_window_that_hears_nothing_of_the_server_takes_no_rules_from_the_others() {
    let shows = |label: &str, rules| {
        let wanted = Wanted {
            cards: Vec::new(),
            may: May::new(),
            screen: None,
            rules,
        };
        show(label, (0, 1.0), Path::new(""), wanted, true)
    };
    let port = || with(|house| house.rules.borrow().as_ref().map(|rules| rules.port)).flatten();
    shows("a", None);
    assert_eq!(port(), None);
    let pages = Vec::new();
    shows(
        "a",
        Some(Rules {
            pages,
            port: 3922,
            sites: None,
        }),
    );
    shows("b", None);
    assert_eq!(port(), Some(3922));
}

#[test]
fn a_site_goes_on_while_the_display_shows_another_screen_for_a_moment() {
    let address = "https://www.example.com/";
    let site = json!({ "address": address, "runs": true });
    let site: Site = serde_json::from_value(site).expect("a site");
    let rules = |site: &str| Rules {
        pages: Vec::new(),
        port: 3922,
        sites: Some(vec![site.into()]),
    };
    let (allowed, whole) = (
        rules("https://www.Example.com"),
        rules("https://example.com"),
    );
    let mut life = Life::new(true);
    // It played on another page for long before that.
    let now = std::cell::Cell::new(life.unseen + UNSEEN * 3);
    let on = |life: &mut Life, screen| {
        life.over(
            (address, false),
            (Some(&site), true),
            Some(screen),
            Some(&allowed),
            now.get(),
        )
    };
    let off = |life: &mut Life, screen, rules| {
        life.over((address, false), (None, false), screen, rules, now.get())
    };
    assert_eq!(on(&mut life, "mine/a"), None);
    let b = Some("mine/b");
    assert_eq!(off(&mut life, b, Some(&allowed)), None);
    let gone = Some(Why::Card);
    assert_eq!(off(&mut life, b, Some(&whole)), gone, "taken off the list");
    now.set(now.get() + UNSEEN);
    assert_eq!(off(&mut life, b, Some(&allowed)), Some(Why::Screen));
    assert_eq!(on(&mut life, "mine/a"), None, "it is back");
    assert_eq!(
        off(&mut life, b, Some(&allowed)),
        None,
        "and that counts anew"
    );
    let a = Some("mine/a");
    assert_eq!(
        off(&mut life, a, Some(&allowed)),
        gone,
        "taken off its screen"
    );
    assert_eq!(
        off(&mut life, None, Some(&allowed)),
        gone,
        "no screen at all"
    );
    // Without that setting it has five minutes in all.
    life = Life::new(false);
    life.unseen = now.get();
    assert_eq!(on(&mut life, "mine/a"), None);
    now.set(now.get() + UNSEEN / 2);
    assert_eq!(off(&mut life, b, Some(&allowed)), None);
    now.set(now.get() + UNSEEN / 2);
    assert_eq!(off(&mut life, b, Some(&allowed)), Some(Why::Screen));
}

#[test]
fn a_second_press_keeps_the_page_that_is_open_and_one_that_never_comes_is_given_up() {
    let soon = Duration::from_secs(2);
    assert_eq!(loads(Is::There, soon), Some(Loads::Page));
    assert_eq!(loads(Is::Waits, soon), None);
    assert_eq!(loads(Is::Waits, STUCK), Some(Loads::Address));
    assert_eq!(loads(Is::Silent, soon), Some(Loads::Address));
    assert_eq!(loads(Is::Elsewhere, soon), Some(Loads::Address));
}
