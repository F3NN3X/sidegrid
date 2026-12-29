//! What a display asks for beside its values: its screen, the files it is drawn with, and what a finger on it does. All of it is held
//! against what its screen names.
use super::answer::{Answer, Wrong, json, raw_json};
use super::control::within;
use super::live::not_on_it;
use super::{Shared, asked, display, pages, said};
use crate::displays::Caller;
use crate::displays::may::May;
use crate::logic::{Act, MOST_MUTED, No, SCRIPT, script, words};
use crate::programs::{PROGRAM, START};
use crate::store::{Refused, disk};
use crate::themes;
use crate::values::commands::{NotDone, check};
use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::http::{StatusCode, Uri, header};
use axum::response::IntoResponse;
use serde_json::{Map, Value, json as value};
use sidegrid_formats::installed::{self, Use};
use sidegrid_formats::screen::part_folder;
use sidegrid_formats::types::{WireDo, WireTouch};
use sidegrid_sources::Host;
use std::path::{Path as FilePath, PathBuf};
use std::sync::Arc;

type App = State<Arc<Shared>>;
type Who = Extension<Caller>;

pub async fn screen(State(shared): App, Extension(caller): Who, uri: Uri) -> Answer {
    let told = shared.logic.told(&display(&caller, &uri)?);
    let told = told.ok_or_else(Wrong::missing)?;
    let mut own = value!({
        "version": told.version, "display": told.display, "values": told.may.values(),
        "widgets": {}, "themes": {}, "changes": {}, "gone": [], "lacks": {}, "units": shared.values.units(),
        "frames": shared.frames(),
    });
    if let Some(screen) = &told.screen {
        own["name"] = screen.name.clone().into();
        own["screen"] = screen.shown.screen.clone();
        own["widgets"] = value!(screen.shown.widgets);
        if let Some(scripts) = &screen.scripts {
            own["scripts"] = value!(scripts);
        }
        own["themes"] = value!(screen.themes);
        own["changes"] = screen.changes.clone().into();
        own["gone"] = value!(screen.shown.gone);
        own["lacks"] = words(&screen.shown.lacks);
        own["connections"] = screen.connections.clone();
        own["commands"] = screen.commands.clone();
    }
    if let Some(gestures) = &told.gestures {
        add(&mut own["commands"], &gestures.commands);
        add(&mut own["connections"], &gestures.connections);
    }
    if let Some((name, package, why)) = &told.gone {
        // It shows another one meanwhile, and says why.
        let gone = own["gone"].as_array_mut();
        let _ = gone.map(|gone| gone.push(name.clone().into()));
        if *why != Use::Yes {
            own["lacks"][package] = why.word().into();
        }
    }
    Ok(json(StatusCode::OK, &own))
}

/// Puts what is new in one to the other, both lists or both maps.
fn add(all: &mut Value, more: &Value) {
    match (all, more) {
        (Value::Array(all), Value::Array(more)) => {
            let new = more.iter().filter(|one| !all.contains(one));
            let new: Vec<_> = new.cloned().collect();
            all.extend(new);
        }
        (Value::Object(all), Value::Object(more)) => {
            all.extend(more.iter().map(|(key, one)| (key.clone(), one.clone())));
        }
        (all, more) if all.is_null() => *all = more.clone(),
        _ => {}
    }
}

/// Whether it is something a page draws with, and not a document.
pub(super) fn is_drawn(name: &str) -> bool {
    let kind = pages::kind(name);
    kind.starts_with("image/") || kind.starts_with("video/") || kind == "font/woff2"
}

/// A file of the data folder that a page draws with. `within` is the folder it is in.
pub(super) async fn data_file(shared: &Arc<Shared>, within: PathBuf, name: String) -> Answer {
    if !pages::is_plain(&name) || !is_drawn(&name) {
        return Err(Wrong::missing());
    }
    let kind = pages::kind(&name);
    let read = Arc::clone(shared).files(move |store| {
        let file = within.join(name);
        let read = store.within(|root| disk::read(root, &file));
        read.map_err(|e| disk::refused(&e))?.ok_or(Refused::Missing)
    });
    let headers = [
        (header::CONTENT_TYPE, kind),
        (header::CACHE_CONTROL, "no-cache"),
    ];
    Ok((headers, read.await?).into_response())
}

/// A file beside the display's screen, as `files/<name>` there.
pub async fn file(
    State(shared): App,
    Extension(caller): Who,
    Path(name): Path<String>,
    uri: Uri,
) -> Answer {
    let told = shared.logic.told(&display(&caller, &uri)?);
    let told = told.ok_or_else(Wrong::missing)?;
    let screen = told.screen.as_ref().filter(|_| told.may.file(&name));
    let screen = screen.ok_or_else(not_on_it)?;
    let folder = part_folder(shared.store.root(), &screen.name, "screens");
    let folder = folder.ok_or_else(Wrong::missing)?.join("files");
    data_file(&shared, folder, name).await
}

/// The palette and the options a theme is asked for with.
pub(super) fn chosen(uri: &Uri) -> Result<(Option<String>, Map<String, Value>), Wrong> {
    let options = asked(uri, "options");
    let options = options.map(|options| said(options.as_bytes()));
    Ok((
        asked(uri, "palette"),
        options.transpose()?.unwrap_or_default(),
    ))
}

/// A theme that the screen wears, whole.
pub async fn theme(
    State(shared): App,
    Extension(caller): Who,
    Path((package, theme)): Path<(String, String)>,
    uri: Uri,
) -> Answer {
    let name = format!("{package}/{theme}");
    if shared.may(&caller).is_some_and(|may| !may.theme(&name)) {
        return Err(not_on_it());
    }
    let (palette, options) = chosen(&uri)?;
    let themes = Arc::clone(&shared.themes);
    let runs = shared.values.may_run();
    let read =
        shared.files(move |store| themes.whole(store, &name, palette.as_deref(), &options, runs));
    Ok(raw_json(StatusCode::OK, read.await?))
}

/// A font or a picture of a theme that the screen wears.
pub async fn theme_file(
    State(shared): App,
    Extension(caller): Who,
    Path((package, theme, file)): Path<(String, String, String)>,
) -> Answer {
    let name = format!("{package}/{theme}");
    if shared.may(&caller).is_some_and(|may| !may.theme(&name)) {
        return Err(not_on_it());
    }
    if !pages::is_plain(&file) || !is_drawn(&file) {
        return Err(Wrong::missing());
    }
    let headers = [
        (header::CONTENT_TYPE, pages::kind(&file)),
        (header::CACHE_CONTROL, "no-cache"),
    ];
    let read = shared.files(move |store| {
        let found = store.within(|root| themes::file(root, &name, &file));
        found.ok_or(Refused::Missing)
    });
    Ok((headers, read.await?).into_response())
}

/// A picture of a widget that is on the screen, as `files/<name>` in the widget. The studio gets its script too: a display has that with its
/// screen.
pub async fn widget_file(
    State(shared): App,
    Extension(caller): Who,
    Path((package, widget, file)): Path<(String, String, String)>,
) -> Answer {
    let name = format!("{package}/{widget}");
    if shared.may(&caller).is_some_and(|may| !may.widget(&name)) {
        return Err(not_on_it());
    }
    let folder = part_folder(shared.store.root(), &name, "widgets");
    let is_studio = matches!(caller, Caller::App | Caller::Editor { .. });
    if is_studio && file == SCRIPT && shared.values.may_run() {
        let read = shared.files(move |store| {
            // One whose files are others now than those the user said yes to doesn't run.
            let is_used =
                |root: &FilePath| package == "mine" || installed::state(root, &package) == Use::Yes;
            let read = |root: &FilePath| is_used(root).then(|| script(root, &name))?;
            store.within(read).ok_or(Refused::Missing)
        });
        return Ok(([(header::CONTENT_TYPE, pages::kind(SCRIPT))], read.await?).into_response());
    }
    let folder = folder.filter(|_| file.starts_with("files/"));
    data_file(&shared, folder.ok_or_else(Wrong::missing)?, file).await
}

pub async fn touch(State(shared): App, Extension(caller): Who, uri: Uri, body: Bytes) -> Answer {
    let display = display(&caller, &uri)?;
    let touch: WireTouch = said(&body)?;
    let act = if let Some(screen) = &touch.screen {
        let screen = screen.to_string();
        if shared.may(&caller).is_some_and(|may| !may.screen(&screen)) {
            return Err(not_on_it());
        }
        Act::Screen(Some(screen))
    } else if let Some(page) = &touch.page {
        Act::Page {
            page: page.to_string(),
            key: touch.key == Some(true),
        }
    } else if touch.end == Some(true) {
        Act::EndWait
    } else {
        Act::Touch
    };
    let is_screen = touch.screen.is_some();
    // Only what the screen itself names: what fingers do on the display holds on the next one too, for as long as the user has it so.
    let before = shared.logic.told(&display).filter(|_| is_screen);
    let before = before.and_then(|told| told.screen.as_ref().map(|screen| Arc::clone(&screen.may)));
    match shared.logic.act(Some(&display), act).await {
        // The user can delete one that this one opens.
        Err(No::Missing) if is_screen => {
            let say = "Screen missing. Select another screen.";
            Err(Wrong::new(StatusCode::NOT_FOUND, "missing", say))
        }
        done => {
            done?;
            if let (Caller::Display { key, .. }, Some(before)) = (&caller, before) {
                shared.before.leave(key, before);
            }
            Ok(StatusCode::NO_CONTENT.into_response())
        }
    }
}

/// The commands that go live.
const STREAMS: [&str; 3] = ["obs.stream", "meld.stream", "onair.stream"];

/// Whether what a command needs is switched on: in the settings, and for the display it comes from. The app is no display.
fn is_on(shared: &Shared, caller: &Caller, command: &str) -> bool {
    let setting = |path: &str| shared.values.setting(path) == Some(Value::Bool(true));
    let of_it = |key: &str| match caller {
        Caller::Display { id, .. } => {
            let told = shared.logic.told(id);
            told.is_some_and(|told| told.display[key] == true)
        }
        _ => true,
    };
    match command.split('.').next() {
        Some("deck") => of_it("press"),
        _ => !STREAMS.contains(&command) || setting("safety.stream"),
    }
}

/// What the mark of a locked page asks. A display may do it also when no key on its screen does, and it never locks one.
fn unlocks(command: &str, with: &Map<String, Value>) -> bool {
    command == "screen.lock" && with.len() == 1 && with.get("on") == Some(&Value::Bool(false))
}

/// What a finger does and whose it is, when the command is one of a finger. It is held to the live connection of the page: when that ends,
/// every key it holds goes up.
fn finger_of(
    shared: &Shared,
    caller: &Caller,
    asked: &WireDo,
) -> Result<Option<(String, String)>, Wrong> {
    let Some(finger) = &asked.finger else {
        return Ok(None);
    };
    if *asked.do_ != "deck.press" {
        let say = "Only a key of a Stream Deck stays down as long as a finger is on it.";
        return Err(Wrong::new(StatusCode::UNPROCESSABLE_ENTITY, "finger", say));
    }
    let by = asked.connection.as_ref().map(|c| c.to_string());
    let by = by.filter(|by| shared.values.connections.is_of(by, caller));
    let say = "Reconnect the display before holding a key.";
    let by = by.ok_or_else(|| Wrong::new(StatusCode::CONFLICT, "connection", say))?;
    Ok(Some((finger.to_string(), by)))
}

/// A command, when the display's screen sends it just like this.
pub async fn command(State(shared): App, Extension(caller): Who, uri: Uri, body: Bytes) -> Answer {
    let asked: WireDo = said(&body)?;
    let command = asked.do_.to_string();
    let mut with = match value!(asked.with) {
        Value::Object(with) => with,
        _ => Map::new(),
    };
    if unlocks(&command, &with) {
        let display = display(&caller, &uri)?;
        shared
            .logic
            .act(Some(&display), Act::Lock(Some(false)))
            .await?;
        return Ok(StatusCode::ACCEPTED.into_response());
    }
    let finger = finger_of(&shared, &caller, &asked)?;
    // What was pressed can always go up again: also when the screen is another one by now, or it was switched off.
    if finger.as_ref().is_none_or(|(finger, _)| finger != "up") {
        let may = shared.may(&caller);
        let is_only = |command: &str| shared.values.connections_for(command) <= 1;
        let before = match &caller {
            Caller::Display { key, .. } => shared.before.may(key),
            _ => None,
        };
        let is_on_it = |may: &May| may.command(&command, &with, is_only);
        if may.is_some_and(|may| !is_on_it(&may) && !before.is_some_and(|may| is_on_it(&may))) {
            return Err(not_on_it());
        }
        if !is_on(&shared, &caller, &command) {
            let say = if command.starts_with("deck.") {
                "Enable Press Stream Deck keys for this display in Screens."
            } else {
                "Disabled. Check Settings and this display's permissions."
            };
            return Err(Wrong::new(StatusCode::FORBIDDEN, "off", say));
        }
    }
    let confirmed = asked.confirmed == Some(true);
    if command.starts_with("pkg.") {
        // Who touched it hears how it went, so this waits for the server.
        shared.plugins.command(&command, with, confirmed).await?;
        return Ok(StatusCode::ACCEPTED.into_response());
    }
    let source = check(&command, &with, confirmed)?;
    if let Some((finger, by)) = finger {
        with.insert("finger".into(), finger.into());
        with.insert("by".into(), by.into());
    }
    if command == START {
        return start(shared, &caller, &with).await;
    }
    if source == "app" {
        let act = of_display(&command, &with)?;
        let display = match act {
            // It is for all of them, whoever asks.
            Act::TurnMute(_) | Act::Mute(_) | Act::Unmute => None,
            _ => Some(display(&caller, &uri)?),
        };
        shared.logic.act(display.as_deref(), act).await?;
    } else {
        shared.values.ask(source, &command, with).await?;
    }
    Ok(StatusCode::ACCEPTED.into_response())
}

/// Starts a program of the user's list. All that is taken from what was sent is its id.
async fn start(shared: Arc<Shared>, caller: &Caller, with: &Map<String, Value>) -> Answer {
    let program = with.get(PROGRAM).and_then(Value::as_str);
    let program = program.unwrap_or_default().to_string();
    let display = match caller {
        Caller::Display { id, .. } => {
            let displays = shared.displays.all();
            let own = displays.iter().find(|own| own["id"] == **id);
            let title = own.and_then(|own| own["title"].as_str());
            Some(title.unwrap_or(id).to_string())
        }
        _ => None,
    };
    let programs = Arc::clone(&shared.programs);
    let went = tokio::task::spawn_blocking(move || programs.start(&program, display.as_deref()));
    went.await
        .map_err(|_| Wrong::failed())?
        .map_err(NotDone::Failed)?;
    Ok(StatusCode::ACCEPTED.into_response())
}

/// What a command of the display itself does.
fn of_display(command: &str, with: &Map<String, Value>) -> Result<Act, Wrong> {
    let number = |key: &str, most| within(with.get(key).and_then(Value::as_f64), key, most);
    let on = with.get("on").and_then(Value::as_bool);
    Ok(match command {
        "screen.lock" => Act::Lock(on),
        "screen.next" => Act::Next,
        "screen.back" => Act::Back,
        "screen.brightness" => Act::Dim(number("value", 100.0)?.ok_or_else(Wrong::missing)?),
        "screen.island" => Act::Island(on),
        "screen.mute" => {
            let minutes = number("minutes", MOST_MUTED)?;
            match on {
                Some(true) => Act::Mute(minutes),
                Some(false) => Act::Unmute,
                None => Act::TurnMute(minutes),
            }
        }
        _ => return Err(Wrong::missing()),
    })
}

impl From<NotDone> for Wrong {
    fn from(why: NotDone) -> Self {
        use StatusCode as Is;
        let (status, code, say) = match why {
            NotDone::Unknown => return Self::missing(),
            NotDone::Wrong(say) => return Self::new(Is::UNPROCESSABLE_ENTITY, "with", say),
            NotDone::Failed(say) => return Self::new(Is::BAD_GATEWAY, "failed", say),
            NotDone::Confirm(how) if how == "twice" => {
                (Is::PRECONDITION_REQUIRED, "twice", "Tap again to confirm.")
            }
            NotDone::Confirm(_) => (
                Is::PRECONDITION_REQUIRED,
                "hold",
                "Press and hold to confirm.",
            ),
            NotDone::Stopped => (
                Is::SERVICE_UNAVAILABLE,
                "stopped",
                "Action unavailable. Check the connection and installed packages.",
            ),
        };
        Self::new(status, code, say)
    }
}
