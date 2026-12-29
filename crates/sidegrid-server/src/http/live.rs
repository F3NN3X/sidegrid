//! `/api/live`: the one connection a page keeps open, and what it listens to on it.
use super::answer::{Answer, Wrong, json};
use super::limits::Lasts;
use super::patient::Writing;
use super::secure::IsSecure;
use super::table::is_this_pc;
use super::{Shared, asked};
use crate::displays::Caller;
use crate::displays::may::May;
use crate::listen::Way;
use crate::live::{self, NotTaken};
use crate::logic::No;
use crate::values::pattern::Pattern;
use axum::body::{Body, Bytes};
use axum::extract::{ConnectInfo, Extension, Path, State};
use axum::http::{StatusCode, Uri, header};
use axum::response::IntoResponse;
use axum::response::Response;
use futures_util::{Stream, stream};
use sidegrid_formats::names::is_id;
use sidegrid_formats::types::{WireLiveNames, WireLiveStale};
use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;

type App = State<Arc<Shared>>;

fn no_names(why: String) -> Wrong {
    Wrong::new(StatusCode::UNPROCESSABLE_ENTITY, "names", why)
}

/// The names in an address, with commas between them. None when it has none.
pub fn names_in(uri: &Uri) -> Result<Option<Vec<Pattern>>, Wrong> {
    let Some(names) = asked(uri, "names") else {
        return Ok(None);
    };
    let names = names.split(',').filter(|n| !n.is_empty());
    Pattern::read_all(names).map(Some).map_err(no_names)
}

pub fn not_on_it() -> Wrong {
    let say = "The screen of this display doesn't show that.";
    Wrong::new(StatusCode::FORBIDDEN, "not-on-it", say)
}

/// Whether all of these may be asked for.
pub fn all_on_it(may: Option<&May>, names: &[Pattern]) -> Result<(), Wrong> {
    let fits = may.is_none_or(|may| names.iter().all(|name| may.ask(name)));
    if fits { Ok(()) } else { Err(not_on_it()) }
}

/// What of these whoever asks is told. Another PC that edits can name what it likes: which of them it may read is looked at each time it is
/// told anything, and a name with a star is left out.
fn its(shared: &Shared, caller: &Caller, names: Vec<Pattern>) -> Result<Vec<Pattern>, Wrong> {
    if matches!(caller, Caller::Editor { .. }) {
        let is_one = |name: &Pattern| matches!(name, Pattern::Name(_));
        return Ok(names.into_iter().filter(is_one).collect());
    }
    all_on_it(shared.may(caller).as_deref(), &names)?;
    Ok(names)
}

/// An answer that goes on for as long as there is something to say.
pub fn goes_on(said: impl Stream<Item = Result<Vec<u8>, Infallible>> + Send + 'static) -> Response {
    let kind = [(header::CONTENT_TYPE, "text/event-stream; charset=utf-8")];
    let mut answer = (kind, Body::from_stream(said)).into_response();
    answer.extensions_mut().insert(Lasts);
    answer
}

pub fn too_many(most: usize) -> Wrong {
    let say = format!("Limit of {most} active connections reached. Disconnect one first.");
    Wrong::new(StatusCode::SERVICE_UNAVAILABLE, "full-house", say)
}

/// A display is who its key says. Only the app can ask as another one, by the name in the address.
pub async fn live(
    State(shared): App,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    Extension(writing): Extension<Arc<Writing>>,
    Extension(caller): Extension<Caller>,
    Extension(way): Extension<Way>,
    Extension(is_secure): Extension<IsSecure>,
    uri: Uri,
) -> Answer {
    let named = asked(&uri, "display");
    if named.as_ref().is_some_and(|display| !is_id(display)) {
        let say = "A display has a name of small letters, digits and dashes.";
        return Err(Wrong::new(StatusCode::BAD_REQUEST, "display", say));
    }
    let names = names_in(&uri)?.unwrap_or_default();
    let names = its(&shared, &caller, names)?;
    let is_editor = matches!(caller, Caller::Editor { .. });
    let display = match &caller {
        Caller::Display { id, .. } => Some(id.clone()),
        Caller::App => named,
        // What a display is told is not for it.
        _ => None,
    };
    let told = display.and_then(|display| shared.logic.hear(&display));
    if told.is_none() && caller != Caller::App && !is_editor {
        // It was let in this very moment, or sent away.
        return Err(No::Busy.into());
    }
    let who = (caller.clone(), told);
    let shows_asks = asked(&uri, "asks").is_some_and(|is| is == "1");
    let stop = shared.stop.clone();
    let files = match caller {
        // Before it opens, so whatever is another one after that is told.
        Caller::App | Caller::Editor { .. } => {
            Some(Arc::clone(&shared).files(|store| Ok(store.hear())).await?)
        }
        _ => None,
    };
    let line = (writing, way.spot.port);
    let feed = live::connect(&shared.values, names, who, shows_asks, files, line, stop);
    let feed = feed.ok_or_else(|| too_many(live::MOST))?;
    if !is_this_pc(from.ip()) {
        feed.set_far();
    }
    if is_secure == IsSecure(true) {
        feed.set_secure();
    }
    if !shared.displays.still(&caller) {
        // Sent away between the look at its key and here.
        let say = "Pair this display in Screens first.";
        return Err(Wrong::new(StatusCode::UNAUTHORIZED, "paired", say));
    }
    let said = stream::unfold(feed, |mut feed| async {
        let said = feed.next().await?;
        Some((Ok::<_, Infallible>(said), feed))
    });
    Ok(goes_on(said))
}

pub async fn names(
    State(shared): App,
    Extension(caller): Extension<Caller>,
    Path(connection): Path<String>,
    body: Bytes,
) -> Answer {
    let asked: WireLiveNames = serde_json::from_slice(&body)
        .map_err(|e| no_names(format!("These are not the names of values: {e}")))?;
    let names = Pattern::read_all(asked.names.iter().map(|n| n.as_str())).map_err(no_names)?;
    let names = its(&shared, &caller, names)?;
    let connections = &shared.values.connections;
    match connections.ask(&connection, &caller, Some(asked.seq.get()), names) {
        Ok(()) => Ok(StatusCode::NO_CONTENT.into_response()),
        Err(NotTaken::Gone) => Err(Wrong::missing()),
        Err(NotTaken::Late(seq)) => Ok(json(StatusCode::CONFLICT, &WireLiveStale { seq })),
    }
}
