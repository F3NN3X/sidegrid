//! The app's windows: the studio, and Settings and Help beside it. Their pages come from the server, and are given the token here each
//! time they are loaded: no route gives it out, and a page keeps it nowhere. What a page may ask of the app is in `capabilities/`.
use crate::browser;
use crate::closing::{self, Closing};
use crate::displays;
use crate::engine::{self, Engine};
use crate::fault::{self, Fault};
use crate::login;
use crate::places::{self, Places};
use crate::rescue::{self, Rescue};
use crate::server::{Keeper, Wanted};
use crate::updater;
use sidegrid_server::log;
use sidegrid_server::run_file::Run;
use sidegrid_server::store::{self, disk};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{
    AppHandle, LogicalSize, Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent, Wry,
};

/// How often a window is tried, and how long is waited in between.
const TRIES: u32 = 3;
const AGAIN: Duration = Duration::from_millis(500);
const BACKGROUND: tauri::window::Color = tauri::window::Color(9, 9, 11, 255);

/// Held while a window is made: one at a time, and nobody makes the same one twice. Never waited for on the thread of the windows.
#[derive(Default)]
pub struct Making(Mutex<()>);

struct Kind {
    /// Its name in `capabilities/`.
    label: &'static str,
    /// Before the program's name in the taskbar.
    title: &'static str,
    /// What its address has after the studio's (web/studio/main.tsx).
    page: &'static str,
    usual: LogicalSize<f64>,
    least: LogicalSize<f64>,
}

const STUDIO: Kind = Kind {
    label: "studio",
    title: "",
    page: "",
    usual: LogicalSize::new(1440.0, 900.0),
    least: LogicalSize::new(960.0, 600.0),
};
const SETTINGS: Kind = Kind {
    label: "settings",
    title: "Settings - ",
    page: "?window=settings",
    usual: LogicalSize::new(1000.0, 720.0),
    least: LogicalSize::new(760.0, 520.0),
};
const HELP: Kind = Kind {
    label: "help",
    title: "Help - ",
    page: "?window=help",
    ..SETTINGS
};

/// Where the studio is: a name of its own on the server, so a display's page has another origin, or vite's while they are being worked on.
fn origin(app: &AppHandle, run: &Run) -> String {
    let dev = app.config().build.dev_url.as_ref();
    match dev.filter(|_| app.state::<Keeper>().dev) {
        Some(url) => url.origin().ascii_serialization(),
        None => format!("http://studio.localhost:{}", run.port),
    }
}

fn address(origin: &str, kind: &Kind) -> String {
    format!("{origin}/studio/{}", kind.page)
}

/// Text in a script, whatever is in it.
fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

/// What gives a page the token. Only the studio takes it: anything else has another origin, or is another page of ours.
fn hand_over(origin: &str, run: &Run) -> String {
    format!(
        "if (location.origin === {} && location.pathname.startsWith('/studio/')) dispatchEvent(new CustomEvent('sidegrid-token', {{ detail: {} }}));",
        quoted(origin),
        quoted(&run.token),
    )
}

/// The studio's window, when it has one.
pub fn studio(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(STUDIO.label)
}

/// Shows the studio, or remembers to when the server isn't there yet. With a section it goes there, else it stays where it is.
pub fn open_studio(app: &AppHandle, section: Option<&'static str>) {
    match app.state::<Keeper>().run_or_want(Wanted::Studio(section)) {
        Some(run) => _ = show(app, &STUDIO, section, Some(&run)),
        None => rescue::show(app),
    }
}

/// Settings, at one of its groups or where it is. Not on the thread of the windows, as the others: one can't be made while it waits.
#[tauri::command(async)]
pub fn open_settings(app: AppHandle, group: Option<String>) {
    match app.state::<Keeper>().run_or_want(Wanted::Settings) {
        Some(run) => _ = show(&app, &SETTINGS, group.as_deref(), Some(&run)),
        None => rescue::show(&app),
    }
}

/// Help, at an article. Whether it is there now: without the server only a window that is open already can show it.
#[tauri::command(async)]
pub fn open_help(app: AppHandle, article: String) -> bool {
    let run = app.state::<Keeper>().run();
    show(&app, &HELP, Some(&article), run.as_ref())
}

/// The studio, at one of its places or as it is, for the windows of Help and Settings. Whether it is there now: if not it comes as soon as it can, and until
/// then there is what helps.
#[tauri::command(async)]
pub fn open_place(app: AppHandle, place: Option<String>) -> bool {
    let keeper = app.state::<Keeper>();
    let run = keeper.run();
    let is_there = show(&app, &STUDIO, place.as_deref(), run.as_ref());
    if !is_there {
        keeper.want(Wanted::Studio(None));
        if run.is_none() {
            keeper.hurry();
        }
        rescue::show(&app);
    }
    is_there
}

/// Help, where it was, once it can be shown again.
pub fn help_again(app: &AppHandle) {
    show(app, &HELP, None, app.state::<Keeper>().run().as_ref());
}

/// Shows the studio at its first start, for Settings.
#[tauri::command(async)]
pub fn open_first_start(app: AppHandle) {
    open_studio(&app, Some("first-run"));
}

/// The settings are others now, and saved: what the app itself does with them counts at once. The server can listen anew, with a new token.
#[tauri::command(async)]
pub fn settings_changed(app: AppHandle) {
    login::follow(app.state::<Keeper>().root(), &app.package_info().name);
    zoom(&app);
    follow_server(&app);
    updater::follow(&app);
}

/// All windows but those on monitors, which only show a display.
pub fn ours(app: &AppHandle) -> Vec<WebviewWindow> {
    let all = app.webview_windows().into_values();
    all.filter(|window| !displays::is_one(window.label()))
        .collect()
}

/// How large everything in our own windows is, as the settings say.
pub fn zoom(app: &AppHandle) {
    let scale = scale(app);
    for window in ours(app) {
        let _ = window.set_zoom(scale);
    }
}

pub fn scale(app: &AppHandle) -> f64 {
    let (settings, _) = store::settings(app.state::<Keeper>().root(), Duration::ZERO);
    settings.look.and_then(|look| look.zoom).unwrap_or(100.0) / 100.0
}

/// The server can be at another port than before, or have another token, and every window hears of it.
pub fn follow_server(app: &AppHandle) {
    let keeper = app.state::<Keeper>();
    if keeper.look_again()
        && let Some(run) = keeper.run()
    {
        server_is_there(app, &run);
    }
}

/// Opens the browser's own tools for the studio, or for Settings when that is all there is. Only when the user wants more written down:
/// what is in the window can be changed with them.
#[tauri::command]
pub fn open_tools(app: AppHandle) {
    let (settings, _) = store::settings(app.state::<Keeper>().root(), Duration::ZERO);
    let windows = [&STUDIO, &SETTINGS].map(|kind| app.get_webview_window(kind.label));
    if settings.debug == Some(true)
        && let Some(window) = windows.into_iter().flatten().next()
    {
        window.open_devtools();
    }
}

/// Has the server started again. It takes as long as the server needs to stop.
#[tauri::command(async)]
pub fn restart_server(app: AppHandle) {
    app.state::<Keeper>().again();
}

/// Shows a window, and makes it when the server is there. Whether it is there now.
fn show(app: &AppHandle, kind: &Kind, section: Option<&str>, run: Option<&Run>) -> bool {
    if run.is_some_and(|run| make(app, kind, section, run, false)) {
        // One that can be shown says that the others can be too.
        if app.state::<Rescue>().is_about_windows() {
            app.state::<Keeper>().arrive(app);
        }
        return true;
    }
    if let Some(window) = app.get_webview_window(kind.label) {
        // One that was about to close is wanted again.
        app.state::<Closing>().forget(&window);
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        if let Some(section) = section {
            // As a press in the dock: it asks first when something isn't saved. At that address already, the page is told of it all the same.
            let _ = window.eval(format!(
                "{{ const before = location.href; location.hash = {}; if (location.href === before) dispatchEvent(new Event('hashchange')); }}",
                quoted(section)
            ));
        }
        true
    } else {
        false
    }
}

/// Makes the window when it isn't there. Whether it did.
fn make(app: &AppHandle, kind: &Kind, section: Option<&str>, run: &Run, is_down: bool) -> bool {
    let making = app.state::<Making>();
    let _one = making.0.lock().unwrap_or_else(PoisonError::into_inner);
    if app.get_webview_window(kind.label).is_some() {
        return false;
    }
    // Without a section it is where the user was last, also when that window is long gone.
    let last = app.state::<Engine>().at(kind.label);
    let section = section.or(last.as_deref());
    let mut tries = TRIES;
    while let Err(e) = create(app, kind, section, run, is_down) {
        log::say(&format!("a window cannot be opened: {e}"));
        tries -= 1;
        if tries == 0 {
            let say = "Windows doesn't give Sidegrid a window with a page.";
            rescue::engine_ended(app, kind.label, Fault::new(fault::Kind::Window, say));
            return false;
        }
        // An engine that ended just now can still be in the way of the next.
        std::thread::sleep(AGAIN);
    }
    true
}

/// A window whose engine ended is there again. Without a server it waits for that.
pub fn come_back(app: &AppHandle, label: &str, is_down: bool) {
    if label == rescue::LABEL {
        return rescue::open(app);
    }
    let kinds = [&STUDIO, &SETTINGS, &HELP];
    let Some(kind) = kinds.into_iter().find(|kind| kind.label == label) else {
        return;
    };
    let keeper = app.state::<Keeper>();
    match (keeper.run(), Wanted::of(label)) {
        (Some(run), _) => {
            // That this one is back doesn't make another one right that stays away.
            make(app, kind, None, &run, is_down);
        }
        (None, Some(wanted)) => {
            keeper.want(wanted);
            rescue::show(app);
        }
        (None, None) => {}
    }
}

/// Where a web engine keeps what is its own: in the data folder, so a run on a scratch folder leaves nothing in the real one. It is there, and
/// can be written to.
pub fn own_web_folder(root: &Path, name: &str) -> io::Result<PathBuf> {
    let folder = root.join("cache").join(name);
    let probe = folder.join(".try");
    let tried = std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&probe, b""));
    let _ = std::fs::remove_file(&probe);
    tried.map(|()| folder)
}

/// The same for a window of ours: when nothing can be written there, a window is still worth more than what it keeps.
fn web_folder(root: &Path, name: &str) -> PathBuf {
    own_web_folder(root, name).unwrap_or_else(|_| {
        let of = disk::version(root.to_string_lossy().to_lowercase().as_bytes());
        std::env::temp_dir()
            .join(format!("sidegrid-{of}"))
            .join(name)
    })
}

/// What every window of ours has. `web` is the name of its engine's folder: those with the same one share an engine.
pub fn builder<'a>(
    app: &'a AppHandle,
    label: &str,
    url: WebviewUrl,
    web: &str,
) -> WebviewWindowBuilder<'a, Wry, AppHandle> {
    WebviewWindowBuilder::new(app, label, url)
        // The page's top line is the title bar. Windows still gives it round corners, a shadow and edges to pull.
        .decorations(false)
        // It shows when it is where it belongs.
        .visible(false)
        .background_color(BACKGROUND)
        // In a release not by a key: `open_tools` still opens them.
        .devtools(cfg!(debug_assertions))
        // Files that are dropped on it are for the page. Tauri would keep them.
        .disable_drag_drop_handler()
        .data_directory(web_folder(app.state::<Keeper>().root(), web))
        // Never a window of ours: a link goes to the user's browser.
        .on_new_window(|to, _| {
            browser::open(&to);
            NewWindowResponse::Deny
        })
}

fn create(
    app: &AppHandle,
    kind: &Kind,
    section: Option<&str>,
    run: &Run,
    is_down: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut url: Url = address(&origin(app, run), kind).parse()?;
    url.set_fragment(section);
    let ours = app.clone();
    let window = builder(app, kind.label, WebviewUrl::External(url), "webview")
        .title(format!("{}{}", kind.title, app.package_info().name))
        .min_inner_size(kind.least.width, kind.least.height)
        // The page has the token, so the window shows nothing but our own.
        .on_navigation(move |to| {
            let is_ours = || {
                let run = ours.state::<Keeper>().run();
                run.is_some_and(|run| to.origin().ascii_serialization() == origin(&ours, &run))
            };
            // A page hears first that the server went to another port.
            is_ours() || {
                if ours.state::<Keeper>().look_again() {
                    let app = ours.clone();
                    // The others are told on their own: a window can't be while this one asks.
                    std::thread::spawn(move || {
                        if let Some(run) = app.state::<Keeper>().run() {
                            server_is_there(&app, &run);
                        }
                    });
                }
                is_ours()
            }
        })
        .on_page_load(|window, load| {
            let app = window.app_handle();
            if let (PageLoadEvent::Finished, Some(run)) =
                (load.event(), app.state::<Keeper>().run())
            {
                let _ = window.eval(hand_over(&origin(app, &run), &run));
                engine::say_covered(&window);
            }
        })
        .build()?;
    engine::watch(&window);
    engine::shows_menu_for_text(&window);
    window.set_zoom(scale(app))?;
    places::put(&window, kind.usual, kind.least)?;
    // Also one that is minimised: else it has no button in the taskbar.
    window.show()?;
    if is_down {
        window.minimize()?;
    } else {
        window.set_focus()?;
    }
    let of = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Moved(_) => of.state::<Places>().remember(&of),
        WindowEvent::Resized(_) => {
            of.state::<Places>().remember(&of);
            engine::rest(&of);
        }
        WindowEvent::CloseRequested { api, .. } => {
            of.state::<Places>().write();
            closing::pressed(&of, api);
        }
        WindowEvent::Destroyed => {
            of.state::<Closing>().forget(&of);
            of.state::<Engine>().forget(of.label());
        }
        _ => {}
    });
    engine::rests(&window);
    // It was made like this before anybody listened.
    engine::rest(&window);
    Ok(())
}

/// What is wrong with the server, or that nothing is any more: a window that is open says it where it says that nobody answers.
pub fn say(app: &AppHandle, wrong: Option<&str>) {
    let detail = wrong.map_or_else(|| "undefined".to_string(), quoted);
    let script =
        format!("dispatchEvent(new CustomEvent('sidegrid-wrong', {{ detail: {detail} }}));");
    for window in ours(app) {
        let _ = window.eval(&script);
    }
}

/// The server is there, with a token of its own: a window that is open gets it and keeps what it shows. One that was opened at another
/// port takes along what it keeps in the browser (web/studio/moved.ts). One that shows something else, as when the server was gone while
/// it loaded, goes to its page again.
pub fn server_is_there(app: &AppHandle, run: &Run) {
    let origin = origin(app, run);
    for kind in [&STUDIO, &SETTINGS, &HELP] {
        let Some(window) = app.get_webview_window(kind.label) else {
            continue;
        };
        let to = quoted(&address(&origin, kind));
        let script = format!(
            "{} else if (dispatchEvent(new CustomEvent('sidegrid-moved', {{ cancelable: true, detail: {} }}))) location.replace({to});",
            hand_over(&origin, run),
            run.port,
        );
        if let Err(e) = window.eval(script) {
            log::say(&format!("a window doesn't know the server is back: {e}"));
        }
    }
}

#[test]
fn a_folder_that_has_to_be_our_own_is_nowhere_else() {
    let root = std::env::temp_dir().join(format!("sidegrid-web-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("a folder");
    let own = root.join("cache").join("sites");
    assert_eq!(own_web_folder(&root, "sites").expect("a folder"), own);
    std::fs::remove_dir(&own).expect("nothing is left in it");
    std::fs::write(&own, "a file in its place").expect("a file");
    let tried = own_web_folder(&root, "sites");
    std::fs::remove_dir_all(&root).expect("ours");
    assert!(tried.is_err());
}
