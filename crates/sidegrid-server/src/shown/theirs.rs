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
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY};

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
    /// Rust Panel runs and doesn't answer, so nobody knows whether it shows it.
    Silent,
    /// Its panel covers only a part of the monitor.
    Small,
    /// The display is another way than it was a moment ago.
    Changed,
}

/// Why Rust Panel can't be asked.
enum Away {
    /// It doesn't run, or is of a version without a pipe.
    Gone,
    /// Somebody is there who doesn't answer, or isn't Rust Panel.
    Silent,
}

struct Them(Lines<NamedPipeClient>);

impl Them {
    async fn call(shared: &Arc<Shared>) -> Result<Self, Away> {
        let pipes = shared.shown.pipes.as_ref().ok_or(Away::Gone)?;
        let name = &pipes.theirs;
        let mut tries = 0;
        let pipe = loop {
            match ClientOptions::new().open(name) {
                Ok(pipe) => break pipe,
                Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) && tries < TRIES => {
                    tries += 1;
                    sleep(AGAIN).await;
                }
                Err(e) if e.raw_os_error() == Some(ERROR_FILE_NOT_FOUND as i32) => {
                    return Err(Away::Gone);
                }
                Err(_) => return Err(Away::Silent),
            }
        };
        if !pipes.is_server(&pipe) {
            return Err(Away::Silent);
        }
        Self::greet(pipe).await.ok_or(Away::Silent)
    }

    async fn greet(pipe: NamedPipeClient) -> Option<Self> {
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

    /// Has it close this panel. Until it hears more, it opens it again only after asking whose the display is.
    async fn let_go(&mut self, panel: &Panel) -> Result<(), NotTaken> {
        let ask = AskThem::LetGo {
            panel: panel.panel.clone(),
            display: panel.display.clone(),
            monitor: panel.monitor.path.clone(),
        };
        match self.ask(&ask, CLOSES).await {
            Some(TheirAnswer::Done {}) => Ok(()),
            Some(TheirAnswer::No(No::Busy)) => Err(NotTaken::Busy),
            _ => Err(NotTaken::NotClosed),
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
    let Ok(mut them) = Them::call(shared).await else {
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
    let them = Them::call(shared).await;
    let mut them = them.map_err(|_| NotTaken::NotThere)?;
    let is_it = |p: &Panel| p.fills && p.panel == panel && p.display == display;
    let panels = them.panels().await.unwrap_or_default();
    let found = panels.into_iter().find(is_it);
    let found = found.filter(|_| is_page(&shared.displays, display));
    change(shared, them, found.ok_or(NotTaken::NotThere)?).await
}

/// Puts a display back in a window on the monitor that Rust Panel took it over from. That nothing shows it is no sign that Rust Panel has no panel
/// open, so it is asked first, and nothing is done while it is there and doesn't answer.
pub async fn back(shared: &Arc<Shared>, display: &str) -> Result<(), NotTaken> {
    let _turn = shared.shown.turn().ok_or(NotTaken::Busy)?;
    match Them::call(shared).await {
        Err(Away::Gone) => {}
        Err(Away::Silent) => return Err(NotTaken::Silent),
        Ok(mut them) => {
            let panels = them.panels().await.ok_or(NotTaken::Silent)?;
            if let Some(panel) = panels.into_iter().find(|p| p.display == display) {
                let is_whole = panel.fills && is_page(&shared.displays, display);
                return match is_whole {
                    true => change(shared, them, panel).await,
                    false => Err(NotTaken::Small),
                };
            }
        }
    }
    // No panel opens from here on: Rust Panel asks first whose it is, and isn't told as long as this is under way.
    let all = shared.displays.all();
    let own = all.iter().find(|d| d["id"] == display);
    let own = own.filter(|own| own["kind"] != "window");
    let own = own.ok_or(NotTaken::Changed)?;
    let text = |name: &str| own["taken"][name].as_str().map(str::to_string);
    let title = text("monitor").ok_or(NotTaken::Changed)?;
    let path = text("path").ok_or(NotTaken::Changed)?;
    let monitor = Monitor { title, path };
    if all.iter().any(|d| may_have_window_on(d, &monitor)) {
        return Err(NotTaken::Full);
    }
    let (id, key) = (display.to_string(), own["key"].as_str().map(str::to_string));
    let written = write(shared, move |shared| {
        let displays = &shared.displays;
        displays.page_to_window(&id, &monitor.title, &monitor.path, key.as_deref())
    });
    written.await.map(|_| ()).ok_or(NotTaken::Changed)
}

/// Puts a display in a window on the monitor that the user chose for it, wherever it is now, and closes its panel in Rust Panel first. Those in
/// `leaves` have their window there, and leave it. When no window comes it stays so all the same: the user wants it there, and the app goes on
/// trying.
pub async fn put(
    shared: &Arc<Shared>,
    display: &str,
    monitor: Monitor,
    leaves: Vec<String>,
) -> Result<(), NotTaken> {
    let _turn = shared.shown.turn().ok_or(NotTaken::Busy)?;
    if !is_page(&shared.displays, display) {
        return Err(NotTaken::Changed);
    }
    let all = shared.displays.all();
    let stays = |d: &&Value| !leaves.iter().any(|id| d["id"] == id.as_str());
    let mut others = all.iter().filter(stays);
    if others.any(|d| has_window_on(d, &monitor.path)) {
        return Err(NotTaken::Full);
    }
    let closed = match Them::call(shared).await {
        Err(Away::Gone) => None,
        Err(Away::Silent) => return Err(NotTaken::Silent),
        Ok(mut them) => {
            let mut panels = them.panels().await.ok_or(NotTaken::Silent)?;
            panels.retain(|p| p.display == display);
            // It closes all panels of a display with one of them.
            let whole = panels.iter().find(|p| p.fills);
            match (whole, panels.is_empty()) {
                (_, true) => None,
                (None, false) => return Err(NotTaken::Small),
                (Some(panel), false) => {
                    them.let_go(panel).await?;
                    Some((panel.panel.clone(), them))
                }
            }
        }
    };
    let id = display.to_string();
    let written = write(shared, move |shared| {
        let displays = &shared.displays;
        displays.put_on(&id, &monitor.title, &monitor.path, &leaves)
    });
    written.await.ok_or(NotTaken::Changed)?;
    if let Some((panel, mut them)) = closed {
        // When it doesn't hear it, it asks.
        let _ = them.ask(&AskThem::Taken { panel }, ANSWERS).await;
    }
    Ok(())
}

/// Rust Panel closes this panel, and a window comes. For who has the turn.
async fn change(shared: &Arc<Shared>, mut them: Them, found: Panel) -> Result<(), NotTaken> {
    let all = shared.displays.all();
    if all.iter().any(|d| may_have_window_on(d, &found.monitor)) {
        return Err(NotTaken::Full);
    }
    them.let_go(&found).await?;
    let (panel, display, monitor) = (found.panel, found.display, found.monitor);
    let (id, path) = (display.clone(), monitor.path.clone());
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
        // When it doesn't hear it, it asks.
        let _ = them.ask(&AskThem::Taken { panel }, ANSWERS).await;
        return Ok(());
    }
    // It goes back, but only once it is sure that the window doesn't come after all.
    let away = shared.shown.keep_away(&display);
    if !away.is_closed().await {
        return Err(NotTaken::Late);
    }
    let (id, path) = (display, monitor.path);
    let back = write(shared, move |shared| {
        shared.displays.window_to_page(&id, &path, key.as_deref())
    });
    back.await.ok_or(NotTaken::Late)?;
    Err(NotTaken::NotOpened)
}
