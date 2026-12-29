//! `/api/report`: how the server is doing, for whoever helps the user. It is made of what may be in it, and nothing is taken out of it:
//! our own words, numbers, versions, and names out of lists that are Sidegrid's own. What the user called something, where it is and what
//! a source says about it are never put in, also not in part.
mod lines;

use super::Shared;
use super::answer::{Answer, Wrong, json};
use crate::listen::PORT;
use crate::log;
use crate::store::{Kind, Store};
use axum::extract::State;
use axum::http::StatusCode;
use lines::Lines;
use serde_json::Value;
use sidegrid_formats::types::{WireDataState, WireReport};
use sidegrid_sources::{Host, State as Doing};
use std::collections::BTreeMap;
use std::sync::Arc;

/// So many lines of each log are in it, the last ones.
const LAST: usize = 60;
/// Why a source or a connection doesn't read, as the sources say it. Any other word isn't told.
pub(super) const CODES: [&str; 42] = [
    "calendar.client",
    "calendar.fetch",
    "client",
    "crashed",
    "data",
    "deck",
    "discord",
    "empty",
    "ended",
    "gone",
    "login",
    "meld",
    "network",
    "not-allowed",
    "not-connected",
    "not-found",
    "not-running",
    "obs",
    "openrgb",
    "other-version",
    "pair",
    "news.client",
    "news.fetch",
    "news.most",
    "ping.host",
    "ping.no-answer",
    "ping.no-network",
    "ping.not-found",
    "refused",
    "service",
    "thread",
    "too-large",
    "twitch",
    "unavailable",
    "unreadable",
    "weather.fetch",
    "youtube",
    "spotify",
    "steam",
    "streamerbot",
    "chat",
    "notices",
];
/// How a connection is, as the studio is told it, and in words.
const STATES: [(&str, &str); 6] = [
    ("ok", "ok"),
    ("waiting", "waiting"),
    ("off", "switched off"),
    ("key", "needs its key or address"),
    ("out", "nobody is signed in"),
    ("wrong", "doesn't work now"),
];
const PACKAGE_STATES: [&str; 4] = ["ok", "missing", "changed", "unknown"];
/// The files of `state/` that can be put aside. Of the others only the folder is told.
const FILES: [&str; 7] = [
    "state/settings.json",
    "state/displays.json",
    "state/connections.json",
    "state/alerts.json",
    "state/scenes.json",
    "state/library.json",
    "state/secrets.json",
];

/// The word when it is one of these.
fn known<'a>(word: &str, all: &[&'a str]) -> &'a str {
    let found = all.iter().find(|one| **one == word);
    found.copied().unwrap_or("something else")
}

fn doing(state: &Doing) -> String {
    match state {
        Doing::Waiting => "waiting".into(),
        Doing::Ok { note: None } => "ok".into(),
        Doing::Ok { note: Some(_) } => "ok, with a note".into(),
        Doing::Stopped { code, .. } => format!("stopped: {}", known(code, &CODES)),
    }
}

/// Each once, with how many there are of it.
fn tally(all: impl Iterator<Item = String>) -> String {
    let mut counts = BTreeMap::<String, usize>::new();
    all.for_each(|one| *counts.entry(one).or_default() += 1);
    let one = |(word, count): (String, usize)| format!("{count} {word}");
    counts.into_iter().map(one).collect::<Vec<_>>().join(", ")
}

/// The ids of Sidegrid's own sources, and of InfoPanel 2, which one of them reads.
pub(super) fn own_sources() -> Vec<&'static str> {
    let all = sidegrid_sources::all();
    let ids = all.iter().map(|s| s.id());
    ids.chain([sidegrid_sources::infopanel::ID]).collect()
}

fn sources(shared: &Shared, own: &[&str]) -> Vec<String> {
    let states = shared.values.states();
    let (ours, plugins): (Vec<_>, Vec<_>) = states
        .iter()
        .partition(|(id, _)| own.contains(&id.as_ref()));
    let mut told: Vec<_> = ours
        .into_iter()
        .map(|(id, state)| format!("  {id}: {}", doing(state)))
        .collect();
    let plugins = plugins.into_iter().filter(|(id, _)| id.contains('.'));
    let plugins = tally(plugins.map(|(_, state)| doing(state)));
    if !plugins.is_empty() {
        told.push(format!("  of packages: {plugins}"));
    }
    told
}

fn connections(shared: &Shared, own: &[&str]) -> Vec<String> {
    let states: BTreeMap<_, _> = shared.values.states().into_iter().collect();
    let told = shared
        .values
        .saved
        .told(|source| states.get(source).cloned());
    let all = told["connections"].as_array().into_iter().flatten();
    let mut by_kind = BTreeMap::<&str, Vec<String>>::new();
    for one in all {
        let kind = own.iter().find(|id| one["for"] == **id);
        let state = one["state"].as_str().unwrap_or_default();
        let kind = by_kind.entry(kind.copied().unwrap_or("of packages"));
        let state = STATES.iter().find(|(word, _)| *word == state);
        let state = state.map_or("something else", |(_, say)| *say);
        kind.or_default().push(state.into());
    }
    let one =
        |(kind, states): (&str, Vec<String>)| format!("  {kind}: {}", tally(states.into_iter()));
    by_kind.into_iter().map(one).collect()
}

/// The shape of what a display shows, in numbers.
fn shape(screen: &Value) -> String {
    let number = |of: &Value, key: &str| of[key].as_u64().unwrap_or_default();
    let (size, grid) = (&screen["size"], &screen["grid"]);
    let pages = screen["pages"].as_array().map_or(0, Vec::len);
    format!(
        "{} x {}, {} x {} cells, pages: {pages}",
        number(size, "width"),
        number(size, "height"),
        number(grid, "columns"),
        number(grid, "rows")
    )
}

fn displays(shared: &Shared) -> Vec<String> {
    let all = shared.displays.all();
    let one = |display: &Value| {
        let id = display["id"].as_str().unwrap_or_default();
        let told = shared.logic.told(id);
        let screen = told.as_ref().and_then(|told| told.screen.as_ref());
        let shows = screen.map_or_else(|| "no screen".into(), |s| shape(&s.shown.screen));
        let paired = if display["key"].is_string() {
            "paired"
        } else {
            "not paired"
        };
        let on = shared.values.connections.of(id);
        format!("  {shows}, {paired}, connected: {on}")
    };
    all.iter().map(one).collect()
}

fn count(store: &Store, kind: Kind) -> String {
    let all = store.list(kind);
    all.map_or_else(|_| "not known".into(), |all| all.len().to_string())
}

fn aside(store: &Store) -> String {
    let one = |file: &str| match file.split_once('/') {
        _ if FILES.contains(&file) => file.to_string(),
        Some(("mine", _)) => "a file of the user's own".into(),
        _ => "another file".into(),
    };
    let told = tally(store.aside().into_iter().map(|a| one(&a.file)));
    if told.is_empty() {
        "nothing".into()
    } else {
        told
    }
}

fn yes(is: bool) -> &'static str {
    if is { "yes" } else { "no" }
}

fn made(shared: &Shared) -> String {
    let (store, own) = (&shared.store, own_sources());
    let spot = shared.here.door().way.spot;
    let data = match store.state() {
        WireDataState::Ok => "ok",
        WireDataState::ReadOnly => "it can only be read",
        WireDataState::Full => "the disk is full",
    };
    let packages = shared.packages.told().ok();
    let packages = packages.as_ref().and_then(|p| p["packages"].as_array());
    let packages = packages.map_or_else(
        || "not known".into(),
        |all| {
            let state = |p: &Value| known(p["state"].as_str().unwrap_or_default(), &PACKAGE_STATES);
            match tally(all.iter().map(|p| state(p).into())) {
                none if none.is_empty() => "0".into(),
                states => states,
            }
        },
    );
    let is_debug = shared.values.setting("debug") == Some(Value::Bool(true));
    let mut text = vec![
        format!(
            "Server: {}, since {}",
            env!("CARGO_PKG_VERSION"),
            shared.started
        ),
        format!("Default port: {}", yes(spot.port == PORT)),
        format!("Other devices can connect: {}", yes(spot.others)),
        format!(
            "https for them: {}",
            shared
                .secure
                .until()
                .map_or("no".into(), |until| format!("yes, until {until}"))
        ),
        format!("Data folder: {data}"),
        format!("Put aside, as it couldn't be used: {}", aside(store)),
        format!("Notes to the user: {}", store.notes().len()),
        format!("More in the log: {}", yes(is_debug)),
        format!("Custom screens: {}", count(store, Kind::Screens)),
        format!("Custom widgets: {}", count(store, Kind::Widgets)),
        format!("Shared parts: {}", count(store, Kind::Pieces)),
        format!("Custom themes: {}", count(store, Kind::Themes)),
        format!("Packages: {packages}"),
    ];
    let mut list = |title: &str, lines: Vec<String>| {
        text.push(String::new());
        text.push(format!(
            "{title}: {}",
            if lines.is_empty() { "none" } else { "" }
        ));
        text.extend(lines);
    };
    list("Displays", displays(shared));
    list("Sources", sources(shared, &own));
    list("Connections", connections(shared, &own));
    let known = Lines::new(&own);
    for program in ["server", "app"] {
        let written = log::last(store.root(), program).ok().flatten();
        let mut written = written.unwrap_or_default();
        written.retain(|line| !known.went_well(line));
        let all: Vec<_> = written.iter().filter_map(|line| known.told(line)).collect();
        let left = written.len() - all.len();
        let why = match left {
            0 => String::new(),
            _ => format!(", without {left} that could name something of the user's"),
        };
        let lines = all[all.len().saturating_sub(LAST)..].to_vec();
        list(
            &format!("The last lines of the {program}'s log{why}"),
            lines,
        );
    }
    let text = text.iter().map(|line| line.trim_end());
    text.collect::<Vec<_>>().join("\n")
}

pub async fn read(State(shared): State<Arc<Shared>>) -> Answer {
    let text = tokio::task::spawn_blocking(move || made(&shared)).await;
    let text = text.map_err(|_| Wrong::failed())?;
    Ok(json(StatusCode::OK, &WireReport { text }))
}
