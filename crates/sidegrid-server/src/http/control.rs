//! `/api/control`: what a remote, a script or a Stream Deck can change and what it is told, with a key of its own. These routes are all it
//! has. It is told which displays there are, their pages, how many alerts and agents wait, and what the screens and the alerts are
//! called: no text of an alert, and nothing that an agent asks. Values are apart from that, in `control_values.rs`.
use super::answer::{Answer, Wrong, json};
use super::live::{goes_on, too_many};
use super::patient::Writing;
use super::{Shared, said};
use crate::displays::Caller;
use crate::listen::Way;
use crate::live::{Heard, MOST_REMOTES, Remote};
use crate::log;
use crate::logic::told::Told;
use crate::logic::{Act, MOST_MUTED};
use axum::body::Bytes;
use axum::extract::{Extension, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use futures_util::stream;
use serde_json::{Value, json as value};
use sidegrid_formats::types::{IconName, WireControl, WireControlMute, WireControlTurn};
use std::convert::Infallible;
use std::sync::Arc;
use tokio::sync::Semaphore;

type App = State<Arc<Shared>>;

/// So many changes are asked for at a time. The rest wait here, and not where a touch on a display would have to wait behind them.
static AT_ONCE: Semaphore = Semaphore::const_new(8);

/// What a remote is told of a display: these fields and no others, whatever else is known of it.
fn display(told: &Told, is_connected: bool) -> Value {
    const SAME: [&str; 7] = [
        "id",
        "title",
        "screen",
        "page",
        "locked",
        "waits",
        "brightness",
    ];
    let about = &told.about;
    let mut one = value!({ "connected": is_connected, "island": about["island"] });
    for key in SAME {
        if !about[key].is_null() {
            one[key] = about[key].clone();
        }
    }
    let screen = told.screen.as_ref();
    let pages = screen.and_then(|screen| screen.shown.screen["pages"].as_array());
    let pages = pages.into_iter().flatten().map(|page| {
        let mut one = value!({ "id": page["id"], "title": page["title"] });
        if let Some(icon) = icon(&page["icon"]) {
            one["icon"] = icon;
        }
        one
    });
    one["pages"] = pages.collect();
    one
}

/// One of Sidegrid's icons, or a few letters. A picture is left out: a remote can't fetch it, and it can be an address or name a value.
fn icon(icon: &Value) -> Option<Value> {
    let is_name = serde_json::from_value::<IconName>(icon.clone()).is_ok();
    (is_name || icon["letters"].is_string()).then(|| icon.clone())
}

/// All that a remote is told, as `WireControlState`.
fn state(shared: &Shared) -> Value {
    let all = shared.displays.all();
    let ids = all.iter().filter_map(|d| d["id"].as_str());
    let one = |id| {
        let told = shared.logic.told(id)?;
        Some(display(&told, shared.values.connections.of(id) > 0))
    };
    let displays: Vec<Value> = ids.filter_map(one).collect();
    let alerts = shared.logic.alerts();
    let agents = shared.values.asks.hear().borrow().len();
    let choices = shared.logic.choices();
    let mut told = value!({
        "displays": displays, "alerts": alerts.open.len(), "agents": agents, "screens": choices.screens, "tests": choices.tests,
    });
    if let Some(muted) = alerts.muted {
        told["muted"] = muted.into();
    }
    told
}

/// Whether it wasn't sent away meanwhile.
pub fn still(shared: &Shared, caller: &Caller) -> Result<(), Wrong> {
    if shared.displays.still(caller) {
        return Ok(());
    }
    let say = "Pair this remote in Screens first.";
    Err(Wrong::new(StatusCode::UNAUTHORIZED, "paired", say))
}

pub async fn read(State(shared): App) -> Answer {
    Ok(json(StatusCode::OK, &state(&shared)))
}

/// The same, and again each time it is something else.
pub async fn live(
    State(shared): App,
    Extension(writing): Extension<Arc<Writing>>,
    Extension(caller): Extension<Caller>,
    Extension(way): Extension<Way>,
) -> Answer {
    let (own, displays, who) = (Arc::clone(&shared), Arc::clone(&shared), caller.clone());
    let heard = Heard {
        logic: shared.logic.changed.subscribe(),
        state: Box::new(move || state(&own)),
        reads: Box::new(move || displays.displays.reads(&who)),
    };
    let (line, stop) = ((writing, way.spot.port), shared.stop.clone());
    let remote = Remote::connect(&shared.values, caller.clone(), heard, line, stop);
    let remote = remote.ok_or_else(|| too_many(MOST_REMOTES))?;
    // It can have been sent away between the look at its key and here.
    still(&shared, &caller)?;
    Ok(goes_on(stream::unfold(remote, |mut remote| async {
        let said = remote.next().await?;
        Some((Ok::<_, Infallible>(said), remote))
    })))
}

/// A number that is from 0 to this, as its schema has it.
pub fn within(number: Option<f64>, what: &str, most: f64) -> Result<Option<f64>, Wrong> {
    if number.is_none_or(|n| (0.0..=most).contains(&n)) {
        return Ok(number);
    }
    let say = format!("\"{what}\" is from 0 to {most}.");
    Err(Wrong::new(StatusCode::UNPROCESSABLE_ENTITY, "range", say))
}

/// What is asked for, in the order in which it is done.
fn acts(control: &WireControl) -> Result<Vec<Act>, Wrong> {
    let mut acts = Vec::new();
    if control.own == Some(true) {
        acts.push(Act::Screen(None));
    } else if let Some(screen) = &control.screen {
        acts.push(Act::Screen(Some(screen.to_string())));
    }
    if let Some(page) = &control.page {
        let page = page.to_string();
        acts.push(Act::Page { page, key: true });
    }
    acts.extend(control.turn.map(|turn| match turn {
        WireControlTurn::Next => Act::Next,
        WireControlTurn::Back => Act::Back,
    }));
    acts.extend(control.lock.map(|on| Act::Lock(Some(on))));
    // The Stream Deck plugin that is out sends it as `dim`.
    let brightness = control.brightness.or(control.dim);
    acts.extend(within(brightness, "brightness", 100.0)?.map(Act::Dim));
    acts.extend(control.island.map(|on| Act::Island(Some(on))));
    if let Some(WireControlMute::Number(minutes)) = &control.mute {
        within(Some(*minutes), "mute", MOST_MUTED)?;
    }
    acts.extend(control.mute.as_ref().map(|mute| match mute {
        WireControlMute::Boolean(true) => Act::Mute(None),
        WireControlMute::Boolean(false) => Act::Unmute,
        WireControlMute::Number(minutes) => Act::Mute(Some(*minutes)),
    }));
    acts.extend((control.seen == Some(true)).then_some(Act::SeenAll));
    acts.extend(control.test.as_ref().map(|id| Act::Test(id.to_string())));
    Ok(acts)
}

/// What is written down of it, for who wonders later why an alert was quiet or a page stayed. Not each page and how bright it is.
fn noted(acts: &[Act], reloads: bool, display: Option<&str>) -> Vec<String> {
    let on = display.map_or("all displays".to_string(), |id| format!("\"{id}\""));
    let one = |act: &Act| {
        Some(match act {
            Act::Mute(None) => "muted the alerts".to_string(),
            Act::Mute(Some(minutes)) => format!("muted the alerts for {minutes} min"),
            Act::Unmute => "ended the mute".to_string(),
            Act::SeenAll => format!("said that the alerts on {on} were seen"),
            Act::Test(id) => format!("tried out the alert \"{id}\""),
            Act::Lock(Some(true)) => format!("locked the page on {on}"),
            Act::Lock(_) => format!("unlocked the page on {on}"),
            _ => return None,
        })
    };
    let mut done: Vec<_> = acts.iter().filter_map(one).collect();
    done.extend(reloads.then(|| format!("loaded {on} again")));
    done
}

/// What a remote is called.
fn title(shared: &Shared, caller: &Caller) -> String {
    let Caller::Remote { id, .. } = caller else {
        return String::new();
    };
    let own = shared.displays.remotes().into_iter().find(|r| r.id == *id);
    own.map_or_else(|| id.clone(), |own| own.title)
}

/// Does all of it, or nothing.
pub async fn change(
    State(shared): App,
    Extension(caller): Extension<Caller>,
    body: Bytes,
) -> Answer {
    let _turn = AT_ONCE.acquire().await.map_err(|_| Wrong::failed())?;
    // What it sends can have taken a while to come in, and so can its turn.
    still(&shared, &caller)?;
    let control: WireControl = said(&body)?;
    let acts = acts(&control)?;
    let reloads = control.reload == Some(true);
    if acts.is_empty() && !reloads {
        let say = "This doesn't say what to change.";
        return Err(Wrong::new(StatusCode::BAD_REQUEST, "request", say));
    }
    let display = control.display.as_ref().map(|id| id.to_string());
    let display = display.as_deref();
    let done = noted(&acts, reloads, display);
    let title = title(&shared, &caller);
    if acts.is_empty() {
        let all = shared.displays.all();
        if display.is_some_and(|id| all.iter().all(|own| own["id"] != id)) {
            return Err(Wrong::missing());
        }
    } else {
        shared.logic.acts(display, acts).await?;
    }
    if reloads {
        shared.values.connections.reload(display);
    }
    if !done.is_empty() {
        log::say(&format!("the remote {title:?} {}", done.join(", ")));
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}
