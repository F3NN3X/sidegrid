//! The other end: which displays Rust Panel shows, and how one of them gets a window of Sidegrid's own instead.
use super::words::{AskThem, Hello, Lines, Monitor, No, Panel, TheirAnswer};
use super::write;
use crate::displays::{Displays, has_window_on};
use crate::http::Shared;
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};
use tokio::time::sleep;
use windows_sys::Win32::Foundation::ERROR_PIPE_BUSY;

/// How often, and how soon again, it is tried while it speaks with somebody else.
const TRIES: u32 = 20;
const AGAIN: Duration = Duration::from_millis(50);
const ANSWERS: Duration = Duration::from_secs(2);
/// How long it has to close a panel.
const CLOSES: Duration = Duration::from_secs(10);
/// How long the app has to open the window. The engine of the first one takes its time.
const OPENS: Duration = Duration::from_secs(20);

/// Why Sidegrid doesn't show it now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotTaken {
    /// Another one is on its way.
    Busy,
    /// Rust Panel doesn't show it, or isn't there.
    NotThere,
    /// Another display has a window on that monitor.
    Full,
    /// Rust Panel still shows it.
    NotClosed,
    /// It couldn't be written, or no window came. Rust Panel shows it again.
    NotOpened,
    /// The window is still on its way, and nobody shows it until then.
    Late,
}

struct Them(Lines<NamedPipeClient>);

impl Them {
    /// None when it doesn't run, is of a version without a pipe, or isn't Rust Panel.
    async fn call(shared: &Arc<Shared>) -> Option<Self> {
        let name = &shared.shown.pipes.as_ref()?.theirs;
        let mut tries = 0;
        let pipe = loop {
            match ClientOptions::new().open(name) {
                Ok(pipe) => break pipe,
                Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) && tries < TRIES => {
                    tries += 1;
                    sleep(AGAIN).await;
                }
                Err(_) => return None,
            }
        };
        if !shared.shown.pipes.as_ref()?.is_server(&pipe) {
            return None;
        }
        let mut lines = Lines::new(pipe);
        lines.say(&Hello::ours()).await?;
        let hello: Hello = lines.next(ANSWERS).await?;
        hello.is_from("rust-panel").then_some(Self(lines))
    }

    async fn ask(&mut self, ask: &AskThem, within: Duration) -> Option<TheirAnswer> {
        self.0.say(ask).await?;
        self.0.next(within).await
    }

    async fn panels(&mut self) -> Option<Vec<Panel>> {
        match self.ask(&AskThem::Shown, ANSWERS).await? {
            TheirAnswer::Shown(panels) => Some(panels),
            _ => None,
        }
    }
}

/// Whether another window belongs there. One of an old version has only the name of its monitor.
fn may_have_window_on(display: &Value, monitor: &Monitor) -> bool {
    let text = |name: &str| display[name].as_str().unwrap_or_default();
    let name = text("monitor");
    let is_named =
        text("path").is_empty() && !name.is_empty() && name.eq_ignore_ascii_case(&monitor.title);
    has_window_on(display, &monitor.path) || display["kind"] == "window" && is_named
}

fn is_page(displays: &Displays, id: &str) -> bool {
    let all = displays.all();
    all.iter().any(|d| d["id"] == id && d["kind"] != "window")
}

/// The panels that show a display of ours. None as long as Rust Panel doesn't say.
pub async fn panels(shared: &Arc<Shared>) -> Vec<Panel> {
    let Some(mut them) = Them::call(shared).await else {
        return Vec::new();
    };
    let mut panels = them.panels().await.unwrap_or_default();
    panels.retain(|panel| is_page(&shared.displays, &panel.display));
    panels
}

/// Has a window of ours take the place of this panel. As long as nobody says that it is taken, Rust Panel asks us whose it is when the pipe ends,
/// and shows it again when it isn't ours.
pub async fn take(shared: &Arc<Shared>, panel: &str, display: &str) -> Result<(), NotTaken> {
    let _turn = shared.shown.turn().ok_or(NotTaken::Busy)?;
    let mut them = Them::call(shared).await.ok_or(NotTaken::NotThere)?;
    let is_it = |p: &Panel| p.fills && p.panel == panel && p.display == display;
    let panels = them.panels().await.unwrap_or_default();
    let found = panels.into_iter().find(is_it);
    let found = found.filter(|_| is_page(&shared.displays, display));
    let monitor = found.ok_or(NotTaken::NotThere)?.monitor;
    let all = shared.displays.all();
    if all.iter().any(|d| may_have_window_on(d, &monitor)) {
        return Err(NotTaken::Full);
    }
    let let_go = AskThem::LetGo {
        panel: panel.into(),
        display: display.into(),
        monitor: monitor.path.clone(),
    };
    match them.ask(&let_go, CLOSES).await {
        Some(TheirAnswer::Done {}) => {}
        Some(TheirAnswer::No(No::Busy)) => return Err(NotTaken::Busy),
        _ => return Err(NotTaken::NotClosed),
    }
    let (id, path) = (display.to_string(), monitor.path.clone());
    let title = monitor.title;
    // What the app said until now can be of a window that it had long ago: it says nothing more once no display is one.
    let before = shared.shown.count();
    let written = write(shared, move |shared| {
        shared.displays.page_to_window(&id, &title, &path, None)
    });
    // The key of the address that Rust Panel has.
    let key = written.await.ok_or(NotTaken::NotOpened)?;
    let is_there = |now: &super::Now| {
        let mut windows = now.windows.iter();
        now.count > before && windows.any(|one| one.is_seen && one.display == display)
    };
    if shared.shown.until(OPENS, is_there).await {
        let panel = panel.to_string();
        // When it doesn't hear it, it asks.
        let _ = them.ask(&AskThem::Taken { panel }, ANSWERS).await;
        return Ok(());
    }
    // It goes back, but only once it is sure that the window doesn't come after all.
    let away = shared.shown.keep_away(display);
    if !away.is_closed().await {
        return Err(NotTaken::Late);
    }
    let (id, path) = (display.to_string(), monitor.path);
    let back = write(shared, move |shared| {
        shared.displays.window_to_page(&id, &path, key.as_deref())
    });
    back.await.ok_or(NotTaken::Late)?;
    Err(NotTaken::NotOpened)
}
