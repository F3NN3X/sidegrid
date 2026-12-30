//! What a display asks for beside its values: its screen, the files it is drawn with, and what a finger on it does. All of it is held
//! against what its screen names.
use super::answer::{Answer, Wrong, json, raw_json};
use super::control::within;
use super::live::not_on_it;
use super::scenes::{self, BACK, RUN, STOP};
use super::secure::IsSecure;
use super::{Shared, asked, display, no_display, pages, said};
use crate::displays::Caller;
use crate::displays::before::Rest;
use crate::displays::may::is_sent;
use crate::logic::told::Told;
use crate::logic::{Act, MOST_MUTED, No, SCRIPT, script, words};
use crate::programs::{GAME, PROGRAM, START, START_GAME};
use crate::store::{Refused, disk};
use crate::themes;
use crate::values::commands::{NotDone, check};
use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::http::{StatusCode, Uri, header};
use axum::response::IntoResponse;
use serde_json::{Map, Value, json as value};
use sidegrid_formats::foreign::{is_bound, is_of_scene};
use sidegrid_formats::installed::{self, Use};
use sidegrid_formats::screen::part_folder;
use sidegrid_formats::types::{WireDo, WireTouch};
use sidegrid_formats::used::Next;
use sidegrid_sources::Host;
use std::path::{Path as FilePath, PathBuf};
use std::sync::Arc;

type App = State<Arc<Shared>>;
type Who = Extension<Caller>;

pub async fn screen(
    State(shared): App,
    Extension(caller): Who,
    Extension(is_secure): Extension<IsSecure>,
    uri: Uri,
) -> Answer {
    let told = shared.logic.told(&display(&caller, &uri)?);
    let told = told.ok_or_else(Wrong::missing)?;
    let mut own = value!({
        "version": told.version, "display": told.display, "values": told.may.values(),
        "widgets": {}, "themes": {}, "changes": {}, "gone": [], "lacks": {}, "units": shared.values.units(),
        "frames": shared.frames(),
    });
    if is_secure == IsSecure(false) && shared.is_secure_offered() {
        own["secure"] = true.into();
    }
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
        show(&shared, &caller, &display, screen).await?;
        return Ok(StatusCode::NO_CONTENT.into_response());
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
    shared.logic.act(Some(&display), act).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// What still follows on the key that had this display show another screen, when this is the next of it.
fn next_of(shared: &Shared, caller: &Caller, is_it: impl Fn(&Next) -> bool) -> Option<Vec<Rest>> {
    let Caller::Display { key, .. } = caller else {
        return None;
    };
    shared.before.take(key, is_it)
}

/// Shows another screen on a display, when the one that is there says so or what was touched before did. What follows that is kept.
async fn show(shared: &Shared, caller: &Caller, display: &str, screen: &str) -> Result<(), Wrong> {
    let is_it = |next: &Next| matches!(next, Next::Screen(next) if next == screen);
    let (saves, told) = (shared.before.saves(), shared.logic.told(display));
    let may = shared.may(caller).is_none_or(|may| may.screen(screen));
    let was = next_of(shared, caller, is_it);
    if !may && was.is_none() {
        return Err(not_on_it());
    }
    turn_to(shared, display, screen).await?;
    follow(shared, caller, told.as_deref(), (was, saves), is_it);
    Ok(())
}

/// Shows another screen on a display, whoever says so.
pub(super) async fn turn_to(shared: &Shared, display: &str, screen: &str) -> Result<(), Wrong> {
    let act = Act::Screen(Some(screen.to_string()));
    let done = shared.logic.act(Some(display), act).await;
    // The user can delete one that this one opens.
    if done == Err(No::Missing) {
        let say = "Screen missing. Select another screen.";
        return Err(Wrong::new(StatusCode::NOT_FOUND, "missing", say));
    }
    Ok(done?)
}

/// Keeps what follows on the key that did this, which can have changed the screen. `told`, `was` and `saves` are from before that.
fn follow(
    shared: &Shared,
    caller: &Caller,
    told: Option<&Told>,
    (was, saves): (Option<Vec<Rest>>, u64),
    is_it: impl Fn(&Next) -> bool,
) {
    let Caller::Display { key, .. } = caller else {
        return;
    };
    let mut rests = was.unwrap_or_default();
    rests.iter_mut().for_each(|rest| drop(rest.remove(0)));
    let screen = told.and_then(|told| told.screen.as_ref());
    rests.extend(screen.into_iter().flat_map(|own| own.may.rests(&is_it)));
    rests.retain(|rest| !rest.is_empty());
    shared.before.leave(key, rests, saves);
}

/// The commands that go live.
const STREAMS: [&str; 3] = ["obs.stream", "meld.stream", "onair.stream"];

/// Whether the user has the buttons for streamers on. Their source looks at it too.
pub(super) fn has_twitch(shared: &Shared) -> bool {
    shared.values.setting("safety.twitch") == Some(Value::Bool(true))
}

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
        Some("twitch") => has_twitch(shared),
        Some("streamerbot") => setting("safety.streamerbot"),
        Some("wallpaper" | "monitors") => crate::wallpaper::is_on(&shared.values),
        _ => !STREAMS.contains(&command) || setting("safety.stream"),
    }
}

pub(super) fn is_allowed(shared: &Shared, caller: &Caller, command: &str) -> Result<(), Wrong> {
    if is_on(shared, caller, command) {
        return Ok(());
    }
    let say = if command.starts_with("deck.") {
        "Enable Press Stream Deck keys for this display in Screens."
    } else if command.starts_with("twitch.") {
        "Turn on Twitch buttons in Settings › Safety."
    } else if command.starts_with("streamerbot.") {
        "Turn on Streamer.bot actions in Settings › Safety."
    } else if is_of_scene(command) {
        super::arrange::OFF
    } else {
        "Disabled. Check Settings and this display's permissions."
    };
    Err(Wrong::new(StatusCode::FORBIDDEN, "off", say))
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
    let with = match value!(asked.with) {
        Value::Object(with) => with,
        _ => Map::new(),
    };
    let card = asked.card.as_ref().map(|card| card.as_str());
    let is_only = |command: &str| shared.values.connections_for(command) <= 1;
    let is_it = |next: &Next| match next {
        Next::Sent(all) => is_sent(all, (&command, &with, card), is_only),
        Next::Screen(_) => false,
    };
    if unlocks(&command, &with) {
        // It may always be done, and is ticked off all the same, for what comes after it.
        next_of(&shared, &caller, is_it);
        let display = display(&caller, &uri)?;
        shared
            .logic
            .act(Some(&display), Act::Lock(Some(false)))
            .await?;
        return Ok(StatusCode::ACCEPTED.into_response());
    }
    // Whoever asks: it could leave nothing to go back to.
    if is_of_scene(&command) {
        return Err(not_on_it());
    }
    // It is for a card alone, so nothing else can have sent it.
    if is_bound(&command) && card.is_none() {
        return Err(not_on_it());
    }
    let finger = finger_of(&shared, &caller, &asked)?;
    let mut was = None;
    let on = display(&caller, &uri);
    let (saves, told) = (
        shared.before.saves(),
        on.as_ref().ok().and_then(|on| shared.logic.told(on)),
    );
    // What was pressed can always go up again: also when the screen is another one by now, or it was switched off.
    if finger.as_ref().is_none_or(|(finger, _)| finger != "up") {
        // Also when the screen that is there now has it too, so that what comes after it is the next.
        was = next_of(&shared, &caller, is_it);
        let may = shared.may(&caller);
        if was.is_none() && may.is_some_and(|may| !may.command(&command, &with, card, is_only)) {
            return Err(not_on_it());
        }
        is_allowed(&shared, &caller, &command)?;
    }
    let confirmed = asked.confirmed == Some(true);
    let by = (&caller, on.as_deref().ok());
    let done = if command == RUN {
        let seen = asked.seen.as_ref().map(|seen| seen.as_str());
        scenes::run(&shared, by, &with, confirmed, seen).await
    } else if command == STOP {
        scenes::stop(&shared, &with)
    } else if command == BACK {
        scenes::back(&shared, by, &with).await
    } else if let Some(finger) = finger {
        press(&shared, &command, with.clone(), (finger, confirmed)).await
    } else {
        send(&shared, by, &command, with.clone(), confirmed).await
    };
    match (&done, &caller, was) {
        (Err(wrong), Caller::Display { key, .. }, Some(was))
            if wrong.status == StatusCode::PRECONDITION_REQUIRED =>
        {
            shared.before.give_back(key, was);
        }
        // It can have shown another screen.
        (Ok(()), _, was) if command == RUN || command == BACK => {
            follow(&shared, &caller, told.as_deref(), (was, saves), is_it);
        }
        _ => {}
    }
    done.map(|()| StatusCode::ACCEPTED.into_response())
}

/// A key of a Stream Deck goes down or up with a finger.
async fn press(
    shared: &Shared,
    command: &str,
    mut with: Map<String, Value>,
    ((finger, by), confirmed): ((String, String), bool),
) -> Result<(), Wrong> {
    let source = check(command, &with, confirmed)?;
    with.insert("finger".into(), finger.into());
    with.insert("by".into(), by.into());
    Ok(shared.values.ask(source, command, with).await?)
}

/// Has a command done. `on` is the display it is for, when it is about one.
pub(super) async fn send(
    shared: &Arc<Shared>,
    (caller, on): (&Caller, Option<&str>),
    command: &str,
    with: Map<String, Value>,
    confirmed: bool,
) -> Result<(), Wrong> {
    if command.starts_with("pkg.") {
        // Who touched it hears how it went, so this waits for the server.
        return Ok(shared.plugins.command(command, with, confirmed).await?);
    }
    let source = check(command, &with, confirmed)?;
    if command == START || command == START_GAME {
        return start(shared, caller, command, &with).await;
    }
    if source != "app" {
        return Ok(shared.values.ask(source, command, with).await?);
    }
    let act = of_display(command, &with)?;
    let display = match act {
        // It is for all of them, whoever asks.
        Act::TurnMute(_) | Act::Mute(_) | Act::Unmute => None,
        _ => Some(on.ok_or_else(no_display)?),
    };
    Ok(shared.logic.act(display, act).await?)
}

/// Starts a program of the user's list, or a game on this PC. All that is taken from what was sent is its id.
async fn start(
    shared: &Shared,
    caller: &Caller,
    command: &str,
    with: &Map<String, Value>,
) -> Result<(), Wrong> {
    let is_game = command == START_GAME;
    let id = with.get(if is_game { GAME } else { PROGRAM });
    let id = id.and_then(Value::as_str).unwrap_or_default().to_string();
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
    let went = tokio::task::spawn_blocking(move || match is_game {
        true => programs.start_game(&id, display.as_deref()),
        false => programs.start(&id, display.as_deref()),
    });
    went.await
        .map_err(|_| Wrong::failed())?
        .map_err(NotDone::Failed)?;
    Ok(())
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
