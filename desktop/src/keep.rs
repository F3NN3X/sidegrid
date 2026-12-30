//! "Keep this?" on every monitor after the server has arranged them, each in a window of its own. The server keeps the time: without an answer
//! the monitors go back, whatever happens here.
use crate::running;
use crate::server::Keeper;
use crate::still::{self, Rect};
use crate::{engine, windows};
use sidegrid_server::log;
use sidegrid_server::pc::monitors::{self, Monitor};
use sidegrid_server::run_file::Run;
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};
use tauri::http::Response;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindow};

/// What the names of these windows begin with. No name in `capabilities/` does.
pub const FRONT: &str = "keep-";
/// The page has `http://keep.localhost/<seconds>` as its address, and goes to `/yes` or `/no`.
pub const SCHEME: &str = "keep";
/// How long is waited when there is no server that can be asked.
const AGAIN: Duration = Duration::from_secs(1);
/// How often it is looked whether another monitor is on by now: Windows needs a moment for each.
const LOOK: Duration = Duration::from_millis(500);

/// Its page: the seconds that its address says. What has the keys at first goes back, so nobody keeps anything by a key they didn't mean.
pub fn page(path: &str) -> Response<Cow<'static, [u8]>> {
    let seconds: u8 = path.trim_start_matches('/').parse().unwrap_or(0);
    let page = include_str!("keep.html").replace("{seconds}", &seconds.to_string());
    let answer = Response::builder()
        .header("content-type", "text/html; charset=utf-8")
        .header(
            "content-security-policy",
            "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'",
        )
        .body(Cow::Owned(page.into_bytes()));
    answer.expect("the headers are plain text")
}

/// What an address that the page goes to says. None: it is the page itself, or nothing of it.
fn answer(to: &Url) -> Option<bool> {
    match to.path() {
        "/yes" => Some(true),
        "/no" => Some(false),
        _ => None,
    }
}

enum Said {
    /// One of the windows shows it.
    Shown,
    Answer(bool),
}

/// Asks the server for the next question again and again, until the app ends.
pub fn keep(app: &AppHandle) {
    loop {
        let Some(run) = app.state::<Keeper>().run() else {
            std::thread::sleep(AGAIN);
            continue;
        };
        match running::question(&run, 0) {
            Ok(Some((id, seconds))) => ask(app, &run, id, seconds),
            Ok(None) => {}
            Err(_) => std::thread::sleep(AGAIN),
        }
    }
}

/// The seconds that a window counts down that comes so long after the first one: a monitor can take a while to be on.
fn left(seconds: u64, since: Option<Duration>) -> u64 {
    seconds.saturating_sub(since.unwrap_or_default().as_secs())
}

/// Shows one until it is over.
fn ask(app: &AppHandle, run: &Run, id: u64, seconds: u64) {
    let (says, hears) = channel();
    let mut open: HashMap<String, WebviewWindow> = HashMap::new();
    let over = {
        let (over, is_over) = channel();
        let run = run.clone();
        std::thread::spawn(move || {
            // Until the server says that it is over, or is gone.
            while let Ok(Some((now, _))) = running::question(&run, id) {
                if now != id {
                    break;
                }
            }
            let _ = over.send(());
        });
        is_over
    };
    // The server counts from when the first of them was there.
    let mut shown: Option<Instant> = None;
    loop {
        for monitor in monitors::all() {
            let at = middle(&monitor);
            let is_main = monitor.is_main();
            let label = format!("{FRONT}{}_{}", at.0, at.1);
            if open.contains_key(&label) {
                continue;
            }
            let left = left(seconds, shown.map(|at| at.elapsed()));
            match create(app, &label, (at, is_main), left, &says) {
                Ok(window) => _ = open.insert(label, window),
                Err(e) => log::say(&format!("a monitor can't ask whether to keep it: {e}")),
            }
        }
        match hears.recv_timeout(LOOK) {
            Ok(Said::Shown) if shown.is_none() => {
                shown = Some(Instant::now());
                running::answer(run, id, None);
            }
            Ok(Said::Answer(keeps)) => running::answer(run, id, Some(keeps)),
            _ => {}
        }
        if over.try_recv().is_ok() {
            break;
        }
    }
    for window in open.into_values() {
        let _ = window.destroy();
    }
}

fn create(
    app: &AppHandle,
    label: &str,
    (at, is_main): (Rect, bool),
    seconds: u64,
    says: &Sender<Said>,
) -> Result<WebviewWindow, Box<dyn std::error::Error>> {
    let url: Url = format!("{SCHEME}://localhost/{seconds}").parse()?;
    let (answers, shown) = (says.clone(), says.clone());
    let window = windows::builder(app, label, WebviewUrl::CustomProtocol(url), "webview")
        .title("Keep this?")
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .on_navigation(move |to| {
            let answer = answer(to);
            if let Some(keeps) = answer {
                let _ = answers.send(Said::Answer(keeps));
            }
            answer.is_none()
        })
        .on_page_load(move |window, load| {
            if load.event() == PageLoadEvent::Finished && window.is_visible().unwrap_or(false) {
                let _ = shown.send(Said::Shown);
            }
        })
        .build()?;
    engine::shows_no_menu(&window);
    still::put(&window, at, false);
    // By `still::put` it is among the others, and it has to be over a display's own window and a game.
    window.set_always_on_top(true)?;
    // The keys go to one of them.
    if is_main {
        window.set_focus()?;
    }
    if window.is_visible()? {
        // Its page can have been there before it was shown.
        let _ = says.send(Said::Shown);
    }
    Ok(window)
}

/// The middle of the monitor, large enough to be read from a chair, and never larger than a small one.
fn middle(m: &Monitor) -> Rect {
    let width = (m.width / 2).max(480).min(m.width);
    let height = (m.height / 3).max(240).min(m.height);
    let at = |from: i32, long: u32, own: u32| from + ((long - own) / 2).cast_signed();
    (
        at(m.x, m.width, width),
        at(m.y, m.height, height),
        width,
        height,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(x: i32, y: i32, width: u32, height: u32) -> Monitor {
        Monitor {
            title: String::new(),
            path: String::new(),
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn it_is_within_every_monitor_and_only_its_two_answers_count() {
        for (x, y, width, height) in [
            (0, 0, 3840, 2160),
            (-1080, -400, 1080, 1920),
            (3840, 0, 1920, 480),
            (0, 1080, 320, 200),
        ] {
            let (left, top, wide, high) = middle(&monitor(x, y, width, height));
            assert!(left >= x && top >= y && wide >= 320 && high >= 200);
            assert!(left + wide as i32 <= x + width as i32);
            assert!(top + high as i32 <= y + height as i32);
        }
        let to = |path: &str| answer(&format!("http://keep.localhost{path}").parse().expect("one"));
        assert_eq!(
            [to("/yes"), to("/no"), to("/15"), to("/")],
            [Some(true), Some(false), None, None]
        );
        let later = |since: u64| left(15, Some(Duration::from_secs(since)));
        assert_eq!((left(15, None), later(5), later(20)), (15, 10, 0));
        let said = page("/<b>").into_body();
        assert!(!String::from_utf8_lossy(&said).contains("{seconds}"));
    }
}
