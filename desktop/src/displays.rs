//! Our own windows on monitors: a display that is a `window` has one, which fills its monitor with the display's page. Which there should be
//! follows from the displays and the monitors alone (`wanted`), and is looked at again and again, so one is back after a crash, a restart
//! or a cable that was out. The key of its page is another one each time, and is only in the page's address. In such a page a stranger's
//! can be, so no window here has anything in `capabilities/`.
use crate::engine;
use crate::running;
use crate::server::Keeper;
use crate::still::{self, Rect};
use crate::windows;
use serde_json::Value;
use sidegrid_server::displays::keys;
use sidegrid_server::displays::together::Together;
use sidegrid_server::log;
use sidegrid_server::pc::monitors::{self, Monitor};
use sidegrid_server::run_file::Run;
use sidegrid_server::store::disk;
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::http::Response;
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindow, WindowEvent};

/// What the names of these windows begin with. No name in `capabilities/` does.
const FRONT: &str = "display-";
/// The same for the numbers that are shown on the monitors.
const NUMBER: &str = "number-";
/// What a number's page has as its address: `http://number.localhost/2`.
pub const SCHEME: &str = "number";

/// How often it is looked, and how soon again when the monitors are others now: they are only believed once they stay for so long.
const LOOK: Duration = Duration::from_secs(2);
const SOON: Duration = Duration::from_millis(300);
const SETTLES: Duration = Duration::from_secs(1);
/// How long is waited after a window couldn't be opened. Twice as long each time, but never longer than the second.
const AGAIN: Duration = Duration::from_secs(5);
const LONGEST: Duration = Duration::from_secs(300);
/// How long one stays away whose engine ended again and again.
const AWAY: Duration = Duration::from_secs(120);
/// How long the numbers are there.
const NUMBERS: Duration = Duration::from_secs(4);

/// One window as it should be.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Wanted {
    title: String,
    at: Rect,
    /// What its key is recognised by, when it has one.
    key: Option<String>,
    choice: Choice,
}

/// A display and the monitor it was given, so one that was just chosen is told from one that is back.
type Choice = (String, String);

/// One as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Open {
    at: Rect,
    key: String,
    /// Where the server was.
    port: u16,
    is_hidden: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    /// Its monitor is gone or another one now, and nobody knows yet which there will be: Windows can have put it on another one.
    Hide(String),
    Close(String),
    Put(String, Where),
    Open(String, Where),
}

/// One that was just chosen comes over what is open there, so it is seen. One that is only back leaves that where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Where {
    Over,
    Below,
}

fn text<'a>(display: &'a Value, key: &str) -> &'a str {
    display[key].as_str().unwrap_or_default()
}

/// The windows among the displays.
fn own(displays: &[Value]) -> impl Iterator<Item = &Value> {
    displays.iter().filter(|d| d["kind"] == "window")
}

/// The monitor of this display. With a path it is that one and no other: another one of the same make isn't it. Without one it is the only
/// one with its name that no other display has by its path.
fn monitor_of<'a>(
    display: &Value,
    displays: &[Value],
    monitors: &'a [Monitor],
) -> Option<&'a Monitor> {
    let has_path = |d: &Value, m: &Monitor| {
        !m.path.is_empty() && text(d, "path").eq_ignore_ascii_case(&m.path)
    };
    if !text(display, "path").is_empty() {
        return monitors.iter().find(|m| has_path(display, m));
    }
    let name = text(display, "monitor");
    let is_free = |m: &&Monitor| {
        !name.is_empty()
            && m.title.eq_ignore_ascii_case(name)
            && !own(displays).any(|d| has_path(d, m))
    };
    let mut found = monitors.iter().filter(is_free);
    found.next().filter(|_| found.next().is_none())
}

/// Which windows there should be, by the ids of their displays. None is on a monitor that shows the same as another one: it would cover
/// that one too, and nobody chose it.
fn wanted(displays: &[Value], monitors: &[Monitor]) -> BTreeMap<String, Wanted> {
    let mut all = BTreeMap::new();
    let mut taken = HashSet::new();
    let is_alone = |m: &&Monitor| !m.is_shared(monitors);
    for display in own(displays) {
        let found = monitor_of(display, displays, monitors);
        let Some(m) = found.filter(is_alone) else {
            continue;
        };
        let at = (m.x, m.y, m.width, m.height);
        if text(display, "id").is_empty() || !taken.insert(at) {
            continue;
        }
        let one = Wanted {
            title: text(display, "title").to_string(),
            at,
            key: display["key"].as_str().map(str::to_string),
            choice: choice(display),
        };
        all.insert(text(display, "id").to_string(), one);
    }
    all
}

fn choice(display: &Value) -> Choice {
    let monitor = format!("{}\n{}", text(display, "monitor"), text(display, "path"));
    (text(display, "id").to_string(), monitor)
}

/// Those that were chosen since the look before, which found `before` with whether each had a key: on another monitor, or on the same one
/// again. The studio takes the key away with that. A server that `has_moved` does so too, and nobody chose anything then.
fn chosen(
    before: &HashMap<Choice, bool>,
    now: &HashMap<Choice, bool>,
    has_moved: bool,
) -> HashSet<Choice> {
    let is_chosen = |(one, has_key): &(&Choice, &bool)| match before.get(*one) {
        Some(had_key) => *had_key && !**has_key && !has_moved,
        None => true,
    };
    let all = now.iter().filter(is_chosen);
    all.map(|(one, _)| one.clone()).collect()
}

/// Whether these monitors have been the same for long enough. `since` is what was there before, and from when on.
fn settled(
    since: &mut Option<(Vec<Monitor>, Instant)>,
    monitors: &[Monitor],
    now: Instant,
) -> bool {
    match since {
        Some((before, from)) if before == monitors => now.duration_since(*from) >= SETTLES,
        _ => {
            *since = Some((monitors.to_vec(), now));
            false
        }
    }
}

/// What has to be done. `known` are the choices whose window was on its monitor before. `settled`: the monitors stay as they are. `port`
/// is where the server is, when it is there: a window that is open goes on without one, and none opens.
fn steps(
    open: &BTreeMap<String, Open>,
    wanted: &BTreeMap<String, Wanted>,
    known: &HashSet<Choice>,
    settled: bool,
    port: Option<u16>,
) -> Vec<Step> {
    let mut steps = Vec::new();
    let place = |one: &Wanted| {
        if known.contains(&one.choice) {
            Where::Below
        } else {
            Where::Over
        }
    };
    for (id, is) in open {
        let id = id.clone();
        let step = match wanted.get(&id) {
            // Another key counts, or it is at a port that was left: it opens again with one that is good.
            Some(one) if one.key.as_ref() != Some(&is.key) => Step::Close(id),
            Some(_) if port.is_some_and(|port| port != is.port) => Step::Close(id),
            Some(one) if one.at == is.at && !is.is_hidden => continue,
            Some(one) if settled => Step::Put(id, place(one)),
            None if settled => Step::Close(id),
            _ if is.is_hidden => continue,
            _ => Step::Hide(id),
        };
        steps.push(step);
    }
    if settled && port.is_some() {
        let new = wanted.iter().filter(|(id, _)| !open.contains_key(*id));
        steps.extend(new.map(|(id, one)| Step::Open(id.clone(), place(one))));
    }
    steps
}

pub struct Displays {
    open: Mutex<BTreeMap<String, Open>>,
    /// Those that wait before they are tried again: how often it went wrong, and until when.
    away: Mutex<HashMap<String, (u32, Instant)>>,
    /// There is a display with a window, so the app is needed also when no window is open.
    is_needed: AtomicBool,
    is_over: AtomicBool,
    wake: Sender<()>,
    woken: Mutex<Receiver<()>>,
}

impl Default for Displays {
    fn default() -> Self {
        let (wake, woken) = channel();
        Self {
            open: Mutex::default(),
            away: Mutex::default(),
            is_needed: AtomicBool::new(false),
            is_over: AtomicBool::new(false),
            wake,
            woken: Mutex::new(woken),
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Displays {
    pub fn is_needed(&self) -> bool {
        self.is_needed.load(Ordering::Relaxed)
    }

    /// The app ends, and no window comes any more.
    pub fn end(&self) {
        self.is_over.store(true, Ordering::Relaxed);
        self.look();
    }

    /// Something is another way now, so it doesn't wait for the next look.
    fn look(&self) {
        let _ = self.wake.send(());
    }

    fn keep_away(&self, id: &str, least: Duration) {
        let mut away = lock(&self.away);
        let (times, until) = away
            .entry(id.to_string())
            .or_insert_with(|| (0, Instant::now()));
        let wait = AGAIN.saturating_mul(1 << (*times).min(8)).min(LONGEST);
        *times += 1;
        *until = Instant::now() + wait.max(least);
    }

    /// Whether it is on its monitor now. One that isn't waits before it is tried again.
    fn came(&self, id: &str, is_there: bool) {
        if is_there {
            lock(&self.away).remove(id);
        } else {
            self.keep_away(id, Duration::ZERO);
        }
    }

    fn is_away(&self, id: &str) -> bool {
        let away = lock(&self.away);
        away.get(id)
            .is_some_and(|(_, until)| *until > Instant::now())
    }
}

/// Whether a window is one of these. They aren't the user's to work with: nothing that is for the others is for them.
pub fn is_one(label: &str) -> bool {
    label.starts_with(FRONT) || label.starts_with(NUMBER)
}

/// The displays as they are kept. None while the file can't be read: then all stays as it is.
fn read(root: &Path) -> Option<Vec<Value>> {
    let file = root.join("state").join("displays.json");
    let Some(json) = disk::read(root, &file).ok()? else {
        return Some(Vec::new());
    };
    let doc: Value = serde_json::from_slice(&json).ok()?;
    Some(doc["displays"].as_array().cloned().unwrap_or_default())
}

/// Keeps the windows as they should be until the app ends.
pub fn keep(app: &AppHandle) {
    let displays = app.state::<Displays>();
    let mut since = None;
    // The choices whose window was there. None at the start: what is chosen then was there before, and is only back.
    let mut known: HashSet<Choice> = HashSet::new();
    let mut before: Option<(HashMap<Choice, bool>, Option<u16>)> = None;
    let mut wait = Duration::ZERO;
    let mut together: Option<Together> = None;
    let mut is_quiet = false;
    loop {
        {
            let woken = lock(&displays.woken);
            let _ = woken.recv_timeout(wait);
            while woken.try_recv().is_ok() {}
        }
        if displays.is_over.load(Ordering::Relaxed) {
            return;
        }
        wait = LOOK;
        let Some(all) = read(app.state::<Keeper>().root()) else {
            continue;
        };
        let is_needed = own(&all).next().is_some();
        displays.is_needed.store(is_needed, Ordering::Relaxed);
        lock(&displays.open)
            .retain(|id, _| app.get_webview_window(&format!("{FRONT}{id}")).is_some());
        let run = app.state::<Keeper>().run();
        let port = run.as_ref().map(|run| run.port);
        let has_key = |d: &Value| (choice(d), d["key"].is_string());
        let mut seen: HashMap<_, _> = own(&all).map(has_key).collect();
        if let Some((before, was_at)) = &before {
            let chosen = chosen(before, &seen, *was_at != port);
            known.retain(|one| seen.contains_key(one) && !chosen.contains(one));
            // Whatever went wrong before, it is tried at once.
            let mut away = lock(&displays.away);
            away.retain(|id, _| chosen.iter().all(|(one, _)| one != id));
        } else {
            known.extend(seen.keys().cloned());
        }
        // Said before anything opens, so whoever waits for a window to be gone hears of each one there is.
        let there = there(app, &displays);
        let has_none = !is_needed && there.is_empty();
        let asked = run.as_ref().filter(|_| !(has_none && is_quiet));
        let said = asked.and_then(|run| running::windows(run, &there));
        // That there is none is said once more, until the server has heard it.
        is_quiet = has_none && (is_quiet || said.is_some());
        let away = said.unwrap_or_default();
        for id in &away {
            wait = SOON;
            lock(&displays.open).remove(id);
            if let Some(window) = app.get_webview_window(&format!("{FRONT}{id}")) {
                engine::go(app, &window);
            }
        }
        if !is_needed && lock(&displays.open).is_empty() {
            since = None;
            before = Some((seen, port));
            continue;
        }
        let monitors = monitors::all();
        let settled = settled(&mut since, &monitors, Instant::now());
        if !settled {
            wait = SOON;
        } else if !monitors::are_remote() {
            let keeper = app.state::<Keeper>();
            let root = keeper.root();
            let known = together.get_or_insert_with(|| Together::read(root));
            known.saw(root, &monitors);
        }
        let mut wanted = wanted(&all, &monitors);
        wanted.retain(|id, _| !away.contains(id));
        let steps = {
            let open = lock(&displays.open);
            steps(&open, &wanted, &known, settled, port)
        };
        for step in steps {
            if matches!(step, Step::Close(_)) {
                // It can be that it opens again.
                wait = SOON;
            }
            known.extend(take(app, &displays, step, &wanted, run.as_ref()));
        }
        // One that opened just now has a key by that, and it can be chosen again before the next look.
        let open = lock(&displays.open);
        for ((id, _), has_key) in &mut seen {
            *has_key |= open.contains_key(id);
        }
        before = Some((seen, port));
    }
}

/// Every window that there is for a display, also one that should be gone, and whether it is on its monitor.
fn there(app: &AppHandle, displays: &Displays) -> Vec<(String, bool)> {
    let windows = app.webview_windows();
    let ids = windows.keys().filter_map(|label| label.strip_prefix(FRONT));
    let open = lock(&displays.open);
    let is_seen = |id: &str| open.get(id).is_some_and(|is| !is.is_hidden);
    ids.map(|id| (id.to_string(), is_seen(id))).collect()
}

/// Does it. The choice whose window is on its monitor with that.
fn take(
    app: &AppHandle,
    displays: &Displays,
    step: Step,
    wanted: &BTreeMap<String, Wanted>,
    run: Option<&Run>,
) -> Option<Choice> {
    let window = |id: &str| app.get_webview_window(&format!("{FRONT}{id}"));
    let (id, is_there) = match step {
        Step::Hide(id) => {
            if let Some(window) = window(&id) {
                hide(displays, &id, &window);
            }
            return None;
        }
        Step::Close(id) => {
            lock(&displays.open).remove(&id);
            if let Some(window) = window(&id) {
                engine::go(app, &window);
            }
            return None;
        }
        Step::Put(id, _) | Step::Open(id, _) if displays.is_away(&id) => return None,
        Step::Put(id, at) => {
            let is_there = place(displays, &id, &window(&id)?, wanted.get(&id)?.at, at);
            (id, is_there)
        }
        Step::Open(id, at) => {
            let made = create(app, displays, &id, wanted.get(&id)?, run?, at);
            let is_there = made.unwrap_or_else(|why| {
                log::say(&format!("a display's window can't be opened: {why}"));
                false
            });
            (id, is_there)
        }
    };
    displays.came(&id, is_there);
    wanted
        .get(&id)
        .filter(|_| is_there)
        .map(|one| one.choice.clone())
}

fn hide(displays: &Displays, id: &str, window: &WebviewWindow) {
    if let Some(is) = lock(&displays.open).get_mut(id) {
        is.is_hidden = true;
    }
    still::hide(window);
}

/// Whether it is there now.
fn place(displays: &Displays, id: &str, window: &WebviewWindow, at: Rect, how: Where) -> bool {
    // Hidden as far as `stray` knows: on its way it is anywhere.
    if let Some(is) = lock(&displays.open).get_mut(id) {
        (is.at, is.is_hidden) = (at, true);
    }
    let is_there = still::put(window, at, how == Where::Below);
    if is_there {
        if let Some(is) = lock(&displays.open).get_mut(id) {
            is.is_hidden = false;
        }
        still::fills(window);
        // It was chosen in the studio. With one monitor that would be gone from sight, in the middle of the first start.
        let studio = windows::studio(window.app_handle()).filter(|_| how == Where::Over);
        if let Some(studio) = studio {
            still::stays_over(&studio, at);
        }
    } else {
        still::hide(window);
    }
    is_there
}

/// Windows moved it, as it does when a monitor goes. It is nowhere until it is known where it belongs.
fn stray(displays: &Displays, id: &str, window: &WebviewWindow) {
    let at = {
        let open = lock(&displays.open);
        open.get(id).filter(|is| !is.is_hidden).map(|is| is.at)
    };
    if at.is_some_and(|at| !still::is_at(window, at)) {
        hide(displays, id, window);
        displays.look();
    }
}

fn origin(port: u16) -> String {
    format!("http://localhost:{port}")
}

/// Opens it. Whether it is on its monitor with that.
fn create(
    app: &AppHandle,
    displays: &Displays,
    id: &str,
    one: &Wanted,
    run: &Run,
    how: Where,
) -> Result<bool, String> {
    let key = running::window_key(run, id)?;
    // Whatever goes wrong with the address, the key in it is in no log.
    let safe = |e: &dyn std::fmt::Display| e.to_string().replace(&key, "…");
    let origin = origin(run.port);
    let url: Url = format!("{origin}/#{key}").parse().map_err(|e| safe(&e))?;
    let label = format!("{FRONT}{id}");
    let window = windows::builder(app, &label, WebviewUrl::External(url), "webview")
        .title(&one.title)
        .shadow(false)
        .resizable(false)
        .focused(false)
        .focusable(false)
        .skip_taskbar(true)
        // The engine writes every address it was at in a file, and here the key is in it. Like this it keeps nothing.
        .incognito(true)
        // The server's own page and nothing else, wherever something in it wants to go.
        .on_navigation(move |to| is_page(to, &origin))
        // Nobody sits before it to look at a browser.
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_download(|_, _| false)
        .build()
        .map_err(|e| safe(&e))?;
    let is = Open {
        at: one.at,
        key: keys::hash(&key),
        port: run.port,
        is_hidden: true,
    };
    lock(&displays.open).insert(id.to_string(), is);
    still::make(&window);
    engine::watch(&window);
    let (of, name) = (window.clone(), id.to_string());
    window.on_window_event(move |event| {
        if let WindowEvent::Moved(_)
        | WindowEvent::Resized(_)
        | WindowEvent::ScaleFactorChanged { .. } = event
        {
            stray(&of.state::<Displays>(), &name, &of);
        }
    });
    Ok(place(displays, id, &window, one.at, how))
}

fn is_page(to: &Url, origin: &str) -> bool {
    to.origin().ascii_serialization() == origin && to.path() == "/"
}

/// The engine of this window ended, and it goes. It opens again at the next look, unless that happened too often.
pub fn engine_ended(app: &AppHandle, label: &str, comes: bool) {
    let displays = app.state::<Displays>();
    let id = label.strip_prefix(FRONT).unwrap_or_default();
    if !comes {
        displays.keep_away(id, AWAY);
    }
    if let Some(window) = app.get_webview_window(label) {
        engine::go(app, &window);
    }
    displays.look();
}

/// The page of a number: what its address says, when that is a number.
pub fn number(path: &str) -> Response<Cow<'static, [u8]>> {
    let number: u8 = path.trim_start_matches('/').parse().unwrap_or_default();
    let page = format!(
        "<!doctype html><meta charset=\"utf-8\"><title>{number}</title><style>html{{height:100%;display:grid;place-items:center;background:#09090b;color:#fafafa;font:600 70vmin system-ui;line-height:1}}body{{margin:0}}</style>{number}"
    );
    let answer = Response::builder()
        .header("content-type", "text/html; charset=utf-8")
        .header(
            "content-security-policy",
            "default-src 'none'; style-src 'unsafe-inline'",
        )
        .body(Cow::Owned(page.into_bytes()));
    answer.expect("the headers are plain text")
}

/// Shows on each monitor which one it is, in the order in which the studio lists them.
#[tauri::command(async)]
pub fn number_monitors(app: AppHandle) {
    let is_on = |label: &String| label.starts_with(NUMBER);
    if app.webview_windows().keys().any(is_on) {
        return;
    }
    let mut shown = Vec::new();
    for (i, monitor) in monitors::all().iter().enumerate() {
        match create_number(&app, i + 1, monitor) {
            Ok(window) => shown.push(window),
            Err(e) => log::say(&format!("a monitor's number can't be shown: {e}")),
        }
    }
    std::thread::sleep(NUMBERS);
    for window in shown {
        let _ = window.destroy();
    }
}

fn create_number(
    app: &AppHandle,
    number: usize,
    monitor: &Monitor,
) -> Result<WebviewWindow, Box<dyn std::error::Error>> {
    let url: Url = format!("{SCHEME}://localhost/{number}").parse()?;
    let label = format!("{NUMBER}{number}");
    let window = windows::builder(app, &label, WebviewUrl::CustomProtocol(url), "webview")
        .title(number.to_string())
        .shadow(false)
        .resizable(false)
        .focused(false)
        .focusable(false)
        .skip_taskbar(true)
        .build()?;
    still::make(&window);
    still::put(&window, middle(monitor), false);
    Ok(window)
}

/// A square in the middle, a third as large as the monitor.
fn middle(m: &Monitor) -> Rect {
    let side = m.width.min(m.height) / 3;
    let at = |from: i32, long: u32| from + ((long - side) / 2).cast_signed();
    (at(m.x, m.width), at(m.y, m.height), side, side)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn monitor(title: &str, path: &str, x: i32) -> Monitor {
        Monitor {
            title: title.into(),
            path: path.into(),
            x,
            y: 0,
            width: 1920,
            height: 1080,
        }
    }

    fn display(id: &str, monitor: &str, path: &str) -> Value {
        let mut one =
            json!({ "id": id, "title": id, "kind": "window", "monitor": monitor, "key": id });
        if !path.is_empty() {
            one["path"] = path.into();
        }
        one
    }

    fn places(displays: &[Value], monitors: &[Monitor]) -> Vec<(String, i32)> {
        let all = wanted(displays, monitors).into_iter();
        all.map(|(id, one)| (id, one.at.0)).collect()
    }

    #[test]
    fn each_window_is_on_its_own_monitor_or_nowhere() {
        let main = monitor("Main", "m", 0);
        let (a, b) = (monitor("Twin", "a", 1920), monitor("Twin", "b", 3840));
        let all = [main.clone(), a.clone(), b.clone()];
        let one = |id: &str, x| (id.to_string(), x);
        let twins = [display("one", "Twin", "a"), display("two", "Twin", "B")];
        assert_eq!(places(&twins, &all), [one("one", 1920), one("two", 3840)]);
        // One of two that are the same goes: its window isn't put on the other one, also not when only that display is there.
        let left = [main.clone(), b.clone()];
        assert_eq!(places(&twins, &left), [one("two", 3840)]);
        assert_eq!(places(&twins[..1], &left), []);
        // Back at another place on the desk.
        let back = [main.clone(), b.clone(), monitor("Twin", "a", -1920)];
        assert_eq!(places(&twins, &back)[0], one("one", -1920));

        // Only a name: the one that has it, unless two do or it is another display's by its path.
        let named = [display("named", "twin", "")];
        assert_eq!(places(&named, &left), [one("named", 3840)]);
        assert_eq!(places(&named, &all), []);
        let both = [display("named", "Twin", ""), display("two", "Twin", "b")];
        assert_eq!(places(&both, &all), [one("named", 1920), one("two", 3840)]);
        assert_eq!(places(&both, &left), [one("two", 3840)]);
        // One without a name or a path is nobody's.
        let blank = [monitor("", "", 0)];
        assert_eq!(places(&[display("x", "", "")], &blank), []);

        // Two that show the same picture: a window on one would cover the other. The third has its own, and a page has none.
        let same = [monitor("A", "a", 0), monitor("B", "c", 0), b.clone()];
        let two = [display("one", "A", "a"), display("two", "Twin", "b")];
        assert_eq!(places(&two, &same), [one("two", 3840)]);
        let page = json!({ "id": "page", "kind": "page", "monitor": "A", "path": "a" });
        assert_eq!(places(&[page], &same), []);
        assert_eq!(places(&two, &[]), []);
    }

    /// What `keep` does with the steps, without a window. The choices whose window is there with that.
    fn do_them(
        open: &mut BTreeMap<String, Open>,
        steps: &[Step],
        all: &BTreeMap<String, Wanted>,
    ) -> Vec<Choice> {
        let mut there = Vec::new();
        for step in steps {
            match step {
                Step::Hide(id) => open.get_mut(id).expect("open").is_hidden = true,
                Step::Close(id) => _ = open.remove(id),
                Step::Put(id, _) | Step::Open(id, _) => {
                    there.push(all[id].choice.clone());
                    let one = Open {
                        at: all[id].at,
                        key: id.clone(),
                        port: 1,
                        is_hidden: false,
                    };
                    open.insert(id.clone(), one);
                }
            }
        }
        there
    }

    #[test]
    fn monitors_are_believed_after_a_second_in_which_they_stay() {
        let (one, two) = ([monitor("A", "a", 0)], [monitor("A", "a", 1920)]);
        let began = Instant::now();
        let mut since = None;
        let mut look =
            |ms, all: &[Monitor]| settled(&mut since, all, began + Duration::from_millis(ms));
        // Looks right after each other, as when a window was moved, say nothing.
        assert!(!look(0, &one) && !look(1, &one) && !look(2, &one));
        assert!(!look(900, &one) && look(1000, &one) && look(3000, &one));
        assert!(!look(3100, &two) && !look(3900, &one) && !look(4800, &one));
        assert!(look(4900, &one));
    }

    #[test]
    fn a_monitor_goes_and_comes_back() {
        let displays = [display("one", "A", "a"), display("two", "B", "b")];
        let both = [monitor("A", "a", 0), monitor("B", "b", 1920)];
        let mut open = BTreeMap::new();
        let mut known = HashSet::new();
        let mut look = |monitors: &[Monitor], settled, port| {
            let all = wanted(&displays, monitors);
            let steps = steps(&open, &all, &known, settled, port);
            known.extend(do_them(&mut open, &steps, &all));
            steps
        };
        use Where::{Below, Over};
        let (one, two) = (|| "one".to_string(), || "two".to_string());
        // Nothing before it is sure which monitors there are, and nothing without a server.
        assert_eq!(look(&both, false, Some(1)), []);
        assert_eq!(look(&both, true, None), []);
        assert_eq!(
            look(&both, true, Some(1)),
            [Step::Open(one(), Over), Step::Open(two(), Over)],
            "just chosen, however long ago it was"
        );
        assert_eq!(look(&both, true, Some(1)), []);
        // The second goes: at once it can't be seen anywhere, and then it is closed. The other one stays, also without a server.
        assert_eq!(look(&both[..1], false, Some(1)), [Step::Hide(two())]);
        assert_eq!(look(&both[..1], true, None), [Step::Close(two())]);
        assert_eq!(look(&both[..1], true, Some(1)), []);
        assert_eq!(look(&both, false, Some(1)), []);
        assert_eq!(look(&both, true, Some(1)), [Step::Open(two(), Below)]);
        // Gone for less than a look: hidden, and shown again.
        assert_eq!(look(&both[..1], false, Some(1)), [Step::Hide(two())]);
        assert_eq!(look(&both, false, Some(1)), []);
        assert_eq!(look(&both, true, Some(1)), [Step::Put(two(), Below)]);
        // It stands somewhere else now.
        let moved = [monitor("A", "a", 0), monitor("B", "b", -1920)];
        assert_eq!(look(&moved, false, Some(1)), [Step::Hide(two())]);
        assert_eq!(look(&moved, true, Some(1)), [Step::Put(two(), Below)]);
        // The server is at another port: both open again with another key.
        assert_eq!(
            look(&moved, true, Some(2)),
            [Step::Close(one()), Step::Close(two())]
        );
    }

    #[test]
    fn a_window_whose_key_is_gone_opens_again() {
        let monitors = [monitor("A", "a", 0)];
        let mut displays = [display("one", "A", "a")];
        let mut open = BTreeMap::new();
        let all = wanted(&displays, &monitors);
        do_them(&mut open, &[Step::Open("one".into(), Where::Over)], &all);
        for key in [Value::Null, "another".into()] {
            displays[0]["key"] = key;
            let all = wanted(&displays, &monitors);
            assert_eq!(
                steps(&open, &all, &HashSet::new(), true, Some(1)),
                [Step::Close("one".into())]
            );
        }
    }

    #[test]
    fn one_that_is_chosen_again_is_told_from_one_that_only_goes_on() {
        let one = |monitor: &str, has_key| (("one".to_string(), monitor.to_string()), has_key);
        let is_chosen = |before, now, has_moved| {
            !chosen(&HashMap::from([before]), &HashMap::from([now]), has_moved).is_empty()
        };
        assert!(is_chosen(one("a", true), one("b", false), false));
        assert!(is_chosen(one("a", true), one("a", false), false));
        assert!(!is_chosen(one("a", true), one("a", true), false));
        assert!(!is_chosen(one("a", false), one("a", false), false));
        assert!(!is_chosen(one("a", false), one("a", true), false));
        assert!(!is_chosen(one("a", true), one("a", false), true));
    }

    #[test]
    fn it_shows_only_the_servers_page() {
        let is_ours = |to: &str| is_page(&to.parse().expect("an address"), &origin(3922));
        assert!(is_ours("http://localhost:3922/") && is_ours("http://localhost:3922/#key"));
        for other in [
            "http://localhost:3923/",
            "http://studio.localhost:3922/studio/",
            "http://localhost:3922/studio/",
            "http://127.0.0.1:3922/",
            "http://number.localhost/1",
            "http://rescue.localhost/",
            "https://example.com/",
            "file:///C:/x.html",
            "about:blank",
        ] {
            assert!(!is_ours(other), "{other}");
        }
    }
}
