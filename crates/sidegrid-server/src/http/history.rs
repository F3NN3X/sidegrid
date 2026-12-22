//! `/api/history`: the readings of one value over a time, and taking all of them away.
use super::answer::{Answer, Wrong, json};
use super::live::not_on_it;
use super::{Shared, asked};
use crate::displays::Caller;
use crate::displays::may::May;
use axum::extract::{Extension, State};
use axum::http::{StatusCode, Uri};
use axum::response::IntoResponse;
use std::sync::Arc;
use std::time::Duration;

type App = State<Arc<Shared>>;

/// The minutes there can be, as `minutes.schema.json` has them.
const LEAST: f64 = 1.0;
const MOST: f64 = 43_200.0;

pub async fn read(State(shared): App, Extension(caller): Extension<Caller>, uri: Uri) -> Answer {
    let name = asked(&uri, "name").unwrap_or_default();
    let may = |may: Arc<May>| {
        // One of a row is of the list: who may see that, may see it.
        may.value(&name) || shared.values.list_of(&name).is_some_and(|l| may.value(l))
    };
    if shared.may(&caller).is_some_and(|its| !may(its)) {
        return Err(not_on_it());
    }
    if !shared.values.has_history(&name) {
        let say = "No readings are kept of a value with this name.";
        return Err(Wrong::new(StatusCode::NOT_FOUND, "no-history", say));
    }
    let span = asked(&uri, "span").and_then(|s| s.parse().ok());
    let span = span.filter(|minutes| (LEAST..=MOST).contains(minutes));
    let span = span.ok_or_else(|| {
        let say = "A span is a number of minutes, from 1 to 43200.";
        Wrong::new(StatusCode::BAD_REQUEST, "span", say)
    })?;
    let span = Duration::from_secs_f64(span * 60.0);
    let history = Arc::clone(&shared.history);
    let turn = shared.history.readers.acquire().await;
    let keep = shared.values.keep(&name);
    let read = tokio::task::spawn_blocking(move || history.read(&name, span, keep));
    let read = read.await.map_err(|_| Wrong::failed())?;
    drop(turn);
    Ok(json(StatusCode::OK, &read))
}

pub async fn clear(State(shared): App) -> Answer {
    let history = Arc::clone(&shared.history);
    let cleared = tokio::task::spawn_blocking(move || history.clear()).await;
    cleared.map_err(|_| Wrong::failed())?.map_err(|why| {
        let say = "The history can't be cleared now. Try again in a moment.";
        crate::log::say(&format!("the history can't be cleared: {why}"));
        Wrong::new(StatusCode::SERVICE_UNAVAILABLE, "busy", say)
    })?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
