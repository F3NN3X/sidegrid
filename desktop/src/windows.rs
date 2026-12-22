//! The app's windows: the studio, and Settings and Help beside it. Their pages come from the server, and are given the token here each
//! time they are loaded: no route gives it out, and a page keeps it nowhere. What a page may ask of the app is in `capabilities/`.
use crate::browser;
use crate::closing::{self, Closing};
use crate::places::{self, Places};
use crate::server::Keeper;
use sidegrid_server::log;
use sidegrid_server::run_file::Run;
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{AppHandle, LogicalSize, Manager, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const BACKGROUND: tauri::window::Color = tauri::window::Color(9, 9, 11, 255);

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

/// Shows the studio, or remembers to when the server isn't there yet. With a section it goes there, else it stays where it is.
pub fn open_studio(app: &AppHandle, section: Option<&'static str>) {
    let Some(run) = app.state::<Keeper>().run_or_want(section) else {
        return;
    };
    show(app, &STUDIO, section, &run);
}

/// Only the studio's window may ask for these two. Not on the thread of the windows: one can't be made while it waits.
#[tauri::command(async)]
pub fn open_settings(app: AppHandle) {
    open_beside(&app, &SETTINGS);
}

#[tauri::command(async)]
pub fn open_help(app: AppHandle) {
    open_beside(&app, &HELP);
}

fn open_beside(app: &AppHandle, kind: &Kind) {
    if let Some(run) = app.state::<Keeper>().run() {
        show(app, kind, None, &run);
    }
}

fn show(app: &AppHandle, kind: &Kind, section: Option<&str>, run: &Run) {
    if let Some(window) = app.get_webview_window(kind.label) {
        // One that was about to close is wanted again.
        app.state::<Closing>().forget(&window);
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        if let Some(section) = section {
            // As a press in the dock: it asks first when something isn't saved.
            let _ = window.eval(format!("location.hash = {}", quoted(section)));
        }
    } else if let Err(e) = create(app, kind, section, run) {
        log::say(&format!("a window cannot be opened: {e}"));
    }
}

fn create(
    app: &AppHandle,
    kind: &Kind,
    section: Option<&str>,
    run: &Run,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut url: Url = address(&origin(app, run), kind).parse()?;
    url.set_fragment(section);
    let keeper = app.state::<Keeper>();
    let ours = app.clone();
    let window = WebviewWindowBuilder::new(app, kind.label, WebviewUrl::External(url))
        .title(format!("{}{}", kind.title, app.package_info().name))
        // The page's top line is the title bar. Windows still gives it round corners, a shadow and edges to pull.
        .decorations(false)
        .min_inner_size(kind.least.width, kind.least.height)
        // It shows when it is where it belongs.
        .visible(false)
        .background_color(BACKGROUND)
        // Files that are dropped on it are for the page. Tauri would keep them.
        .disable_drag_drop_handler()
        // With the data folder, so a run on a scratch folder leaves nothing in the real one.
        .data_directory(keeper.root().join("cache").join("webview"))
        // The page has the token, so the window shows nothing but our own.
        .on_navigation(move |to| {
            let run = ours.state::<Keeper>().run();
            run.is_some_and(|run| to.origin().ascii_serialization() == origin(&ours, &run))
        })
        .on_page_load(|window, load| {
            let app = window.app_handle();
            if let (PageLoadEvent::Finished, Some(run)) =
                (load.event(), app.state::<Keeper>().run())
            {
                let _ = window.eval(hand_over(&origin(app, &run), &run));
            }
        })
        // Never a window of ours: a link goes to the user's browser.
        .on_new_window(|to, _| {
            browser::open(&to);
            NewWindowResponse::Deny
        })
        .build()?;
    places::put(&window, kind.usual, kind.least)?;
    window.show()?;
    window.set_focus()?;
    let of = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => of.state::<Places>().remember(&of),
        WindowEvent::CloseRequested { api, .. } => {
            of.state::<Places>().write();
            closing::pressed(&of, api);
        }
        WindowEvent::Destroyed => of.state::<Closing>().forget(&of),
        _ => {}
    });
    Ok(())
}

/// The server is there, with a token of its own: a window that is open gets it and keeps what it shows. One that shows something
/// else, as when the server was gone while it loaded, goes to its page again.
pub fn server_is_there(app: &AppHandle, run: &Run) {
    let origin = origin(app, run);
    for kind in [&STUDIO, &SETTINGS, &HELP] {
        let Some(window) = app.get_webview_window(kind.label) else {
            continue;
        };
        let script = format!(
            "{} else location.replace({});",
            hand_over(&origin, run),
            quoted(&address(&origin, kind)),
        );
        if let Err(e) = window.eval(script) {
            log::say(&format!("a window doesn't know the server is back: {e}"));
        }
    }
}
