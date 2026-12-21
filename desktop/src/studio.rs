//! The studio's window. Its page comes from the server, and is given the token here each time it is loaded: no route gives it out,
//! and the page keeps it nowhere.
use crate::browser;
use crate::server::Keeper;
use sidegrid_server::log;
use sidegrid_server::run_file::Run;
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder};

const WINDOW: &str = "studio";
const BACKGROUND: tauri::window::Color = tauri::window::Color(9, 9, 11, 255);

/// Where the studio is: a name of its own on the server, so a display's page has another origin, or vite's while they are being worked on.
fn origin(app: &AppHandle, run: &Run) -> String {
    let dev = app.config().build.dev_url.as_ref();
    match dev.filter(|_| app.state::<Keeper>().dev) {
        Some(url) => url.origin().ascii_serialization(),
        None => format!("http://studio.localhost:{}", run.port),
    }
}

fn address(origin: &str) -> String {
    format!("{origin}/studio/")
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

/// Shows the studio, or remembers to when the server isn't there yet.
pub fn open(app: &AppHandle) {
    let Some(run) = app.state::<Keeper>().run_or_want() else {
        return;
    };
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    } else if let Err(e) = create(app, &run) {
        log::say(&format!("the studio cannot be opened: {e}"));
    }
}

fn create(app: &AppHandle, run: &Run) -> Result<(), Box<dyn std::error::Error>> {
    let url: Url = address(&origin(app, run)).parse()?;
    let keeper = app.state::<Keeper>();
    let ours = app.clone();
    WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::External(url))
        .title(&app.package_info().name)
        .inner_size(1280.0, 800.0)
        .background_color(BACKGROUND)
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
        // Never a window of ours. A page to sign in on goes to the user's browser.
        .on_new_window(|to, _| {
            browser::open(&to);
            NewWindowResponse::Deny
        })
        .build()?;
    Ok(())
}

/// The server is there, with a token of its own: a window that is open gets it and keeps what it shows. One that shows something
/// else, as when the server was gone while it loaded, goes to the studio again.
pub fn server_is_there(app: &AppHandle, run: &Run) {
    let Some(window) = app.get_webview_window(WINDOW) else {
        return;
    };
    let origin = origin(app, run);
    let script = format!(
        "{} else location.replace({});",
        hand_over(&origin, run),
        quoted(&address(&origin)),
    );
    if let Err(e) = window.eval(script) {
        log::say(&format!("the studio doesn't know the server is back: {e}"));
    }
}
