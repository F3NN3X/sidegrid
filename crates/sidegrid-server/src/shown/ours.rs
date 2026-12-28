//! Our end of the pipe: what Rust Panel asks, and what it is told. One is served at a time, and none of it holds up anything else.
use super::theirs::{self, NotTaken};
use super::words::{Answer, Ask, Hello, Lines, Monitor, No, Whose, Window};
use super::{Away, write};
use crate::displays::keys;
use crate::http::Shared;
use crate::log;
use crate::pc::shown_pipe;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::windows::named_pipe::NamedPipeServer;
use tokio::sync::OwnedMutexGuard;
use tokio::time::{Instant, sleep};

/// How often it is tried again when somebody else has the name.
const TAKEN: Duration = Duration::from_secs(30);
/// Whoever is sent away doesn't keep it busy by coming again at once.
const REFUSED: Duration = Duration::from_millis(250);
/// How long whoever came may be silent: at first, after an answer, with a display that was let go, and with one that is taken.
const FIRST: Duration = Duration::from_secs(2);
const NEXT: Duration = Duration::from_secs(5);
const TAKES: Duration = Duration::from_secs(10);
const OPENS: Duration = Duration::from_secs(60);
const LAST: Duration = Duration::from_secs(1);
/// So many keys are looked up at once.
const KEYS: usize = 64;

/// Until the server stops. Without a pipe it is over at once.
pub async fn serve(shared: Arc<Shared>) {
    let stop = shared.stop.clone();
    tokio::select! {
        () = stop.wait() => {}
        () = always(&shared) => {}
    }
}

async fn always(shared: &Arc<Shared>) {
    let Some(pipes) = shared.shown.pipes.as_ref() else {
        return;
    };
    let mut pipe = made(&pipes.ours).await;
    loop {
        let is_there = pipe.connect().await.is_ok();
        if is_there && pipes.is_client(&pipe) {
            talk(shared, &mut pipe).await;
        } else {
            sleep(REFUSED).await;
        }
        let _ = pipe.disconnect();
    }
}

async fn made(name: &str) -> NamedPipeServer {
    let mut is_said = false;
    loop {
        match shown_pipe::create(name) {
            Ok(pipe) => return pipe,
            Err(e) if !is_said => {
                log::say(&format!("Rust Panel can't ask what is shown: {e}"));
                is_said = true;
            }
            Err(_) => {}
        }
        sleep(TAKEN).await;
    }
}

/// A display that was let go. When it is dropped before it is taken, its window comes back by itself.
struct Held {
    display: String,
    monitor: Monitor,
    /// The key it has once it is taken.
    key: String,
    /// None once it is taken.
    away: Option<Away>,
    /// When it is over, whatever is asked until then.
    until: Instant,
    _turn: OwnedMutexGuard<()>,
}

async fn talk<P: AsyncRead + AsyncWrite + Unpin>(shared: &Arc<Shared>, pipe: P) -> Option<()> {
    let mut them = Lines::new(pipe);
    let hello: Hello = them.next(FIRST).await?;
    them.say(&Hello::ours()).await?;
    if !hello.is_from("rust-panel") {
        them.ended(LAST).await;
        return None;
    }
    let mut held: Option<Held> = None;
    loop {
        let next = Instant::now() + NEXT;
        let until = held.as_ref().map_or(next, |held| held.until);
        let ask: Ask = them.next_until(until).await?;
        let answer = answer(shared, &mut held, ask).await;
        them.say(&answer.unwrap_or_else(Answer::No)).await?;
    }
}

async fn answer(shared: &Arc<Shared>, held: &mut Option<Held>, ask: Ask) -> Result<Answer, No> {
    match ask {
        Ask::Shown => Ok(Answer::Shown(windows(shared))),
        Ask::Whose { display } => whose(shared, &display).map(Answer::Whose),
        Ask::Which { keys } => which(shared, &keys).map(Answer::Which),
        Ask::LetGo { display, monitor } => {
            // One that is held already has the turn, so there is never a second one.
            let new = let_go(shared, display, &monitor).await?;
            let (port, key) = (shared.here.port(), new.key.clone());
            *held = Some(new);
            Ok(Answer::LetGo { port, key })
        }
        Ask::Taken { display } => {
            let is_it = |held: &&mut Held| held.display == display && held.away.is_some();
            let held = held.as_mut().filter(is_it).ok_or(No::NotThere)?;
            let (id, path) = (display, held.monitor.path.clone());
            let hash = keys::hash(&held.key);
            let taken = write(shared, move |shared| {
                shared.displays.window_to_page(&id, &path, Some(&hash))
            });
            taken.await.ok_or(No::Changed)?;
            held.away = None;
            held.until = Instant::now() + OPENS;
            Ok(Answer::Done {})
        }
        Ask::Back { display } => {
            let is_it = |held: &mut Held| held.display == display && held.away.is_none();
            let held = held.take_if(is_it).ok_or(No::NotThere)?;
            let Monitor { title, path } = held.monitor.clone();
            let hash = keys::hash(&held.key);
            let back = write(shared, move |shared| {
                let displays = &shared.displays;
                displays.page_to_window(&display, &title, &path, Some(&hash))
            });
            back.await.ok_or(No::Changed)?;
            Ok(Answer::Done {})
        }
        Ask::Take { panel, display } => {
            let taken = theirs::take(shared, &panel, &display).await;
            taken.map_err(why)?;
            Ok(Answer::Done {})
        }
        Ask::Unknown => Err(No::Unknown),
    }
}

fn why(why: NotTaken) -> No {
    match why {
        NotTaken::Busy => No::Busy,
        NotTaken::NotThere | NotTaken::Silent | NotTaken::Small => No::NotThere,
        NotTaken::Full | NotTaken::Changed => No::Changed,
        NotTaken::NotClosed => No::NotClosed,
        NotTaken::NotOpened | NotTaken::Late => No::Failed,
    }
}

/// The displays that have a window on a monitor now.
fn windows(shared: &Shared) -> Vec<Window> {
    let all = shared.displays.all();
    let own = all.iter().filter(|d| d["kind"] == "window");
    let one = |d: &serde_json::Value| {
        let text = |name: &str| d[name].as_str().map(str::to_string);
        let display = text("id").filter(|id| shared.shown.is_seen(id))?;
        let monitor = Monitor {
            title: text("monitor")?,
            path: text("path")?,
        };
        let title = text("title")?;
        Some(Window {
            display,
            title,
            monitor,
        })
    };
    own.filter_map(one).collect()
}

/// Who shows it, or is to. While one is taken over nobody can say.
fn whose(shared: &Shared, display: &str) -> Result<Whose, No> {
    let _turn = shared.shown.turn().ok_or(No::Busy)?;
    let all = shared.displays.all();
    let own = all.iter().find(|d| d["id"] == display);
    Ok(match own.map(|own| own["kind"] == "window") {
        Some(true) => Whose::Window,
        Some(false) => Whose::Page,
        None => Whose::Nobody,
    })
}

/// The displays with these keys, which are given as they are kept.
fn which(shared: &Shared, keys: &[String]) -> Result<Vec<Option<String>>, No> {
    if keys.len() > KEYS {
        return Err(No::Failed);
    }
    let all = shared.displays.all();
    let one = |key: &String| {
        let has_it = |d: &&serde_json::Value| d["key"].as_str().is_some_and(|k| keys::same(k, key));
        let own = all.iter().find(has_it)?;
        own["id"].as_str().map(str::to_string)
    };
    Ok(keys.iter().map(one).collect())
}

/// Has the app close the window of this display, when it is on this monitor. Nothing is written yet.
async fn let_go(shared: &Arc<Shared>, display: String, monitor: &str) -> Result<Held, No> {
    let turn = shared.shown.turn().ok_or(No::Busy)?;
    let is_it = |w: &Window| w.display == display && w.monitor.path.eq_ignore_ascii_case(monitor);
    let window = windows(shared).into_iter().find(is_it);
    let monitor = window.ok_or(No::NotThere)?.monitor;
    let key = keys::new().ok_or(No::Failed)?;
    let away = shared.shown.keep_away(&display);
    if !away.is_closed().await {
        return Err(No::NotClosed);
    }
    Ok(Held {
        display,
        monitor,
        key,
        away: Some(away),
        until: Instant::now() + TAKES,
        _turn: turn,
    })
}
