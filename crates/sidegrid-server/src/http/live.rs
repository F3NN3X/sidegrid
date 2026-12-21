//! `/api/live`: the one connection a page keeps open, and what it listens to on it.
use super::answer::{Answer, Wrong, json};
use super::limits::Lasts;
use super::patient::Writing;
use super::{Shared, asked};
use crate::live::{self, NotTaken};
use crate::values::pattern::Pattern;
use axum::body::{Body, Bytes};
use axum::extract::{Extension, Path, State};
use axum::http::{StatusCode, Uri, header};
use axum::response::IntoResponse;
use futures_util::stream;
use sidegrid_formats::names::is_id;
use sidegrid_formats::types::{WireLiveNames, WireLiveStale};
use std::convert::Infallible;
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

pub async fn live(
    State(shared): App,
    Extension(writing): Extension<Arc<Writing>>,
    uri: Uri,
) -> Answer {
    // Which display it is has no meaning yet: only this PC with the token gets here.
    if asked(&uri, "display").is_some_and(|display| !is_id(&display)) {
        let say = "A display has a name of small letters, digits and dashes.";
        return Err(Wrong::new(StatusCode::BAD_REQUEST, "display", say));
    }
    let names = names_in(&uri)?.unwrap_or_default();
    let feed = live::connect(&shared.values, names, writing, shared.stop.clone());
    let feed = feed.ok_or_else(|| {
        let say = format!(
            "There are {} live connections, and there can't be more.",
            live::MOST
        );
        Wrong::new(StatusCode::SERVICE_UNAVAILABLE, "full-house", say)
    })?;
    let said = stream::unfold(feed, |mut feed| async {
        let said = feed.next().await?;
        Some((Ok::<_, Infallible>(said), feed))
    });
    let kind = [(header::CONTENT_TYPE, "text/event-stream; charset=utf-8")];
    let mut answer = (kind, Body::from_stream(said)).into_response();
    answer.extensions_mut().insert(Lasts);
    Ok(answer)
}

pub async fn names(State(shared): App, Path(connection): Path<String>, body: Bytes) -> Answer {
    let asked: WireLiveNames = serde_json::from_slice(&body)
        .map_err(|e| no_names(format!("These are not the names of values: {e}")))?;
    let names = Pattern::read_all(asked.names.iter().map(|n| n.as_str())).map_err(no_names)?;
    match shared
        .values
        .connections
        .ask(&connection, asked.seq.get(), names)
    {
        Ok(()) => Ok(StatusCode::NO_CONTENT.into_response()),
        Err(NotTaken::Gone) => Err(Wrong::missing()),
        Err(NotTaken::Late(seq)) => Ok(json(StatusCode::CONFLICT, &WireLiveStale { seq })),
    }
}
