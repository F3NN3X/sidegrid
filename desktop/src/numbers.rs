//! The numbers that are shown on the monitors for a moment, each in a window of its own.
use crate::engine;
use crate::still::{self, Rect};
use crate::windows;
use sidegrid_server::log;
use sidegrid_server::pc::monitors::{self, Monitor};
use std::borrow::Cow;
use std::time::Duration;
use tauri::http::Response;
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindow};

/// What the names of these windows begin with. No name in `capabilities/` does.
pub const FRONT: &str = "number-";
/// What a number's page has as its address: `http://number.localhost/2`.
pub const SCHEME: &str = "number";
/// How long the numbers are there.
const STAY: Duration = Duration::from_secs(4);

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
    let is_on = |label: &String| label.starts_with(FRONT);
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
    std::thread::sleep(STAY);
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
    let label = format!("{FRONT}{number}");
    let window = windows::builder(app, &label, WebviewUrl::CustomProtocol(url), "webview")
        .title(number.to_string())
        .shadow(false)
        .resizable(false)
        .focused(false)
        .focusable(false)
        .skip_taskbar(true)
        .build()?;
    still::make(&window);
    engine::shows_no_menu(&window);
    still::put(&window, middle(monitor), false);
    Ok(window)
}

/// A square in the middle, a third as large as the monitor.
fn middle(m: &Monitor) -> Rect {
    let side = m.width.min(m.height) / 3;
    let at = |from: i32, long: u32| from + ((long - side) / 2).cast_signed();
    (at(m.x, m.width), at(m.y, m.height), side, side)
}
