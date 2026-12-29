//! The page for when the studio can't be shown: what is wrong, and what helps. It is in the app itself, so it needs no server and nothing
//! from the network. Its window comes when somebody wants one of the others, and goes when those can be shown.
use crate::engine::{self, Engine};
use crate::fault::{Fault, Kind};
use crate::places::{self, Places};
use crate::server::{Keeper, Wanted};
use crate::sites;
use crate::windows;
use serde::Serialize;
use sidegrid_server::displays::forget_editors;
use sidegrid_server::http::{usable_port, words};
use sidegrid_server::pc::port;
use sidegrid_server::store::{self, Refused};
use sidegrid_server::{listen, log};
use std::borrow::Cow;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tauri::http::{Response, header};
use tauri::utils::config::WebviewUrl;
use tauri::{AppHandle, LogicalSize, Manager, Url, WindowEvent};

pub const LABEL: &str = "rescue";
/// Windows gives the page the address `http://rescue.localhost/`, and Tauri answers it before anything goes out.
pub const SCHEME: &str = "rescue";
const ORIGIN: &str = "http://rescue.localhost";
const SIZE: LogicalSize<f64> = LogicalSize::new(760.0, 520.0);
/// The page has only its own files, and the way to the app.
const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self'; img-src 'self' data:; connect-src ipc: http://ipc.localhost; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
/// How many ports are looked at for one that is free.
const LOOKED: i64 = 50;

#[derive(Default)]
struct Now {
    fault: Option<Fault>,
    /// So the page can say that it was tried again, and is as it was.
    tries: u32,
    /// The user closed the window: it only comes back when they want one.
    closed: bool,
}

impl Now {
    fn is_about_windows(&self) -> bool {
        self.fault.as_ref().is_some_and(|f| f.kind == Kind::Window)
    }
}

#[derive(Default)]
pub struct Rescue {
    now: Mutex<Now>,
    /// Held while the page's window is made, so there is one. Whoever holds it waits for the thread of the windows and for nothing else.
    opening: Mutex<()>,
}

impl Rescue {
    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn opening(&self) -> MutexGuard<'_, ()> {
        self.opening.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What was wrong is tried again, or over.
    pub fn forget(&self) {
        let mut now = self.now();
        now.fault = None;
        now.closed = false;
    }

    /// Whether it is the windows that can't be, and not the server.
    pub fn is_about_windows(&self) -> bool {
        let now = self.now();
        now.is_about_windows()
    }

    /// The user goes without, and nothing opens by itself then. What was wrong with a window is over with that: the server is still there.
    fn close(&self) {
        let mut now = self.now();
        now.closed = !now.is_about_windows();
        if !now.closed {
            now.fault = None;
        }
    }
}

#[cfg(not(debug_assertions))]
fn built(name: &str) -> Option<Cow<'static, [u8]>> {
    const PAGE: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/rescue.rs"));
    let found = PAGE.iter().find(|(n, _)| *n == name);
    found.map(|(_, bytes)| Cow::Borrowed(*bytes))
}

#[cfg(debug_assertions)]
fn built(name: &str) -> Option<Cow<'static, [u8]>> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/gen/rescue");
    let is_plain = !name.contains("..") && !name.contains(['\\', ':']);
    let file = std::path::Path::new(folder).join(name);
    let bytes = is_plain.then(|| std::fs::read(file).ok())?;
    bytes.map(Cow::Owned)
}

/// What the page asks for, by its path.
pub fn file(path: &str) -> Response<Cow<'static, [u8]>> {
    let name = path.trim_start_matches('/');
    let name = if name.is_empty() { "index.html" } else { name };
    let kind = match name.rsplit('.').next().unwrap_or_default() {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    };
    let (status, body) = match built(name) {
        Some(body) => (200, body),
        None => (404, Cow::Borrowed(&b"There is nothing here."[..])),
    };
    let answer = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, kind)
        .header(header::CONTENT_SECURITY_POLICY, POLICY)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .body(body);
    answer.expect("the headers are plain text")
}

/// The server can't be there. Whoever waits for a window sees why, and so does who has one open.
pub fn report(app: &AppHandle, fault: Fault) {
    let is_closed = put(app, fault);
    let waits = app.state::<Keeper>().is_wanted() || !windows::ours(app).is_empty();
    if app.get_webview_window(LABEL).is_some() {
        tell(app);
    } else if !is_closed && waits {
        open(app);
    }
}

/// A window of ours stays away, as its engine ended too often or didn't start.
pub fn engine_ended(app: &AppHandle, label: &str, fault: Fault) {
    let Some(wanted) = Wanted::of(label) else {
        return;
    };
    app.state::<Keeper>().want(wanted);
    put(app, fault);
    open(app);
    tell(app);
}

fn put(app: &AppHandle, fault: Fault) -> bool {
    let rescue = app.state::<Rescue>();
    let mut now = rescue.now();
    now.fault = Some(fault);
    now.tries += 1;
    now.closed
}

/// The user wants a window that can't be there. While it isn't known yet why, nothing is shown.
pub fn show(app: &AppHandle) {
    let is_known = {
        let rescue = app.state::<Rescue>();
        let mut now = rescue.now();
        now.closed = false;
        now.fault.is_some()
    };
    if is_known {
        open(app);
    }
}

/// The others can be shown, so this one goes. Not when something is wrong again.
pub fn over(app: &AppHandle) {
    let is_right = || app.state::<Rescue>().now().fault.is_none();
    let window = {
        // One that is just being made has to go too.
        let rescue = app.state::<Rescue>();
        let _one = rescue.opening();
        app.get_webview_window(LABEL)
    };
    if let Some(window) = window.filter(|_| is_right()) {
        // The user has waited for something.
        if windows::ours(app).len() == 1 {
            windows::open_studio(app, None);
        }
        // Also not when that came just now.
        if is_right() {
            let _ = window.destroy();
        }
    }
}

fn tell(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.eval("dispatchEvent(new Event('sidegrid-rescue'))");
    }
}

/// Never on the thread of the windows.
pub fn open(app: &AppHandle) {
    let rescue = app.state::<Rescue>();
    let _one = rescue.opening();
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    } else if let Err(e) = create(app) {
        log::say(&format!("the page that helps can't be opened: {e}"));
    }
}

fn create(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let url: Url = format!("{SCHEME}://localhost/").parse()?;
    // An engine of its own: that of the others can be what is broken.
    let window = windows::builder(app, LABEL, WebviewUrl::CustomProtocol(url), "rescue")
        .title(format!("Troubleshooting - {}", app.package_info().name))
        .min_inner_size(SIZE.width, SIZE.height)
        .on_navigation(|to| to.origin().ascii_serialization() == ORIGIN)
        .build()?;
    engine::watch(&window);
    engine::shows_menu_for_text(&window);
    window.set_zoom(windows::scale(app))?;
    places::put(&window, SIZE, SIZE)?;
    window.show()?;
    window.set_focus()?;
    let of = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => of.state::<Places>().remember(&of),
        WindowEvent::CloseRequested { .. } => {
            of.state::<Rescue>().close();
            of.state::<Keeper>().want_nothing();
        }
        _ => {}
    });
    Ok(())
}

/// The settings that can't be read, for the page.
#[derive(Serialize)]
struct Lost {
    why: String,
    now: String,
    good: Option<Good>,
}

#[derive(Serialize)]
struct Good {
    file: &'static str,
    when: String,
}

/// What the page shows. Never the token, and nothing that isn't needed for this.
#[derive(Serialize)]
pub struct Told {
    kind: Kind,
    say: String,
    tries: u32,
    port: u16,
    /// The program that has the port, when Windows says.
    program: Option<String>,
    /// A port that is free.
    free: Option<u16>,
    address: Option<String>,
    mode: Option<String>,
    lost: Option<Lost>,
    folder: String,
}

/// Why something wasn't done, and what the user has to know before it is.
#[derive(Serialize)]
pub struct No {
    pub say: String,
    left: Vec<String>,
    /// It has begun, and goes on or back later: nobody can say that nothing was changed.
    halfway: bool,
}

impl From<String> for No {
    fn from(say: String) -> Self {
        Self {
            say,
            left: Vec::new(),
            halfway: false,
        }
    }
}

impl From<Refused> for No {
    fn from(refused: Refused) -> Self {
        let left = match &refused {
            Refused::LeavesOut(left) => left.clone(),
            _ => Vec::new(),
        };
        let halfway = matches!(refused, Refused::Halfway);
        let say = words(refused);
        Self { say, left, halfway }
    }
}

/// Files and other programs are waited for, so not on a thread that others need.
async fn apart<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, No> + Send + 'static,
) -> Result<T, No> {
    let done = tauri::async_runtime::spawn_blocking(work).await;
    done.unwrap_or_else(|_| {
        // It stopped somewhere in the middle.
        Err(No {
            halfway: true,
            ..No::from("Something failed. Check the log for details.".to_string())
        })
    })
}

fn attempt(port: u16) -> Result<(), String> {
    tauri::async_runtime::block_on(listen::attempt(port))
}

fn free_after(port: u16) -> Option<u16> {
    let all = (1..=LOOKED).filter_map(|n| usable_port(i64::from(port) + n).ok());
    all.into_iter().find(|port| attempt(*port).is_ok())
}

/// What is wrong now. None when nothing is any more, and the window is about to go.
#[tauri::command]
pub async fn rescue_state(app: AppHandle) -> Result<Option<Told>, No> {
    apart(move || Ok(told(&app))).await
}

fn told(app: &AppHandle) -> Option<Told> {
    let (fault, tries) = {
        let rescue = app.state::<Rescue>();
        let now = rescue.now();
        (now.fault.clone()?, now.tries)
    };
    let keeper = app.state::<Keeper>();
    let root = keeper.root();
    let (settings, _) = store::settings(root, Duration::ZERO);
    let network = settings.network.as_ref();
    let given = listen::given_port().and_then(|port| port.parse().ok());
    let port = given.unwrap_or(listen::Spot::of(network, listen::PORT).port);
    let is_port = fault.kind == Kind::Port;
    let address = network.and_then(|n| Some(&n.data.as_ref()?.address));
    let mode = settings.look.as_ref().and_then(|look| look.mode.as_ref());
    let lost = store::lost_settings(root).map(|lost| Lost {
        why: lost.why,
        now: lost.now,
        good: lost.good.map(|(file, when)| Good { file, when }),
    });
    Some(Told {
        kind: fault.kind,
        say: fault.say,
        tries,
        port,
        program: is_port.then(|| port::program_on(port)).flatten(),
        free: is_port.then(|| free_after(port)).flatten(),
        address: address.map(ToString::to_string),
        mode: mode.map(ToString::to_string),
        lost,
        folder: root.display().to_string(),
    })
}

#[tauri::command]
pub async fn rescue_again(app: AppHandle) -> Result<(), No> {
    apart(move || {
        go_on(&app);
        Ok(())
    })
    .await
}

/// The server is tried at once, and then the windows.
fn go_on(app: &AppHandle) {
    let keeper = app.state::<Keeper>();
    app.state::<Engine>().forgive();
    if keeper.run().is_some() {
        keeper.arrive(app);
    } else {
        // Also when it was about a window: that one is tried once the server is there.
        app.state::<Rescue>().forget();
        keeper.hurry();
    }
}

/// Another port, for good. One that somebody has is refused, and changes nothing.
#[tauri::command]
pub async fn rescue_port(app: AppHandle, port: i64) -> Result<(), No> {
    apart(move || {
        if listen::given_port().is_some() {
            let say =
                "SIDEGRID_PORT overrides Settings. Change the startup port and restart Sidegrid.";
            return Err(No::from(say.to_string()));
        }
        let port = usable_port(port)?;
        attempt(port).map_err(|why| format!("Nothing was changed: {why}."))?;
        change(&app, &|settings| settings["network"]["port"] = port.into())
    })
    .await
}

/// Where the sensor program is. Without one Sidegrid looks for it by itself. The checker says what an address can be.
#[tauri::command]
pub async fn rescue_address(app: AppHandle, address: Option<String>) -> Result<(), No> {
    apart(move || {
        change(&app, &|settings| match &address {
            Some(address) => settings["network"]["data"]["address"] = address.as_str().into(),
            None => {
                let network = settings.get_mut("network").and_then(|n| n.as_object_mut());
                if let Some(network) = network {
                    network.remove("data");
                }
            }
        })
    })
    .await
}

/// The last settings that could be used, in the place of those that can't be read.
#[tauri::command]
pub async fn rescue_settings(app: AppHandle) -> Result<(), No> {
    apart(move || change(&app, &|_| {})).await
}

fn change(app: &AppHandle, change: &dyn Fn(&mut serde_json::Value)) -> Result<(), No> {
    let keeper = app.state::<Keeper>();
    keeper.alone(|store| store.change_settings(change))?;
    go_on(app);
    Ok(())
}

/// Everything begins anew, after a backup.
#[tauri::command]
pub async fn rescue_reset(app: AppHandle, accept: bool) -> Result<(), No> {
    apart(move || {
        let keeper = app.state::<Keeper>();
        let done = keeper.alone(|store| {
            let done = store.begin_anew(accept)?;
            if let Err(why) = forget_editors(store) {
                log::say(&format!("the PCs that may edit are still let in: {why:?}"));
            }
            Ok(done)
        })?;
        log::say(&format!(
            "everything begins anew. What was there is in the backup {} and in {}",
            done.backup, done.before
        ));
        // It says so in the log when it can't.
        let _ = sites::clear_all(&app);
        go_on(&app);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn rescue_log(app: AppHandle, which: String) -> Result<Vec<String>, No> {
    apart(move || {
        let program = ["server", "app"].into_iter().find(|one| *one == which);
        let program = program.ok_or_else(|| "There is no such log.".to_string())?;
        let root = app.state::<Keeper>().root().to_path_buf();
        let lines = log::last(&root, program).map_err(|e| e.to_string())?;
        Ok(lines.unwrap_or_default())
    })
    .await
}
