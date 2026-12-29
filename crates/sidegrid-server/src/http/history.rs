//! `/api/history`: the readings of one value over a time, and taking away those of one or of all.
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

fn not_kept() -> Wrong {
    let say = "No readings are kept of a value with this name.";
    Wrong::new(StatusCode::NOT_FOUND, "no-history", say)
}

pub async fn read(State(shared): App, Extension(caller): Extension<Caller>, uri: Uri) -> Answer {
    let name = asked(&uri, "name").unwrap_or_default();
    let may = |may: Arc<May>| {
        // One of a row is of the list: who may see that, may see it.
        may.value(&name) || shared.values.list_of(&name).is_some_and(|l| may.value(l))
    };
    if matches!(caller, Caller::Editor { .. }) {
        // Nothing tells one that is private from one that isn't there.
        let list = shared.values.list_of(&name).unwrap_or(&name);
        if !shared.values.is_open(list) {
            return Err(not_kept());
        }
    } else if shared.may(&caller).is_some_and(|its| !may(its)) {
        return Err(not_on_it());
    }
    if !shared.values.has_history(&name) {
        return Err(not_kept());
    }
    let span = asked(&uri, "span").and_then(|s| s.parse().ok());
    let span = span.filter(|minutes| (LEAST..=MOST).contains(minutes));
    let span = span.ok_or_else(|| {
        let say = "A span is a number of minutes, from 1 to 43200.";
        Wrong::new(StatusCode::BAD_REQUEST, "span", say)
    })?;
    let span = Duration::from_secs_f64(span * 60.0);
    let above = asked(&uri, "above").and_then(|limit| limit.parse().ok());
    let above = above.filter(|limit: &f64| limit.is_finite());
    let history = Arc::clone(&shared.history);
    let turn = shared.history.readers.acquire().await;
    let keep = shared.values.keep(&name);
    let read = tokio::task::spawn_blocking(move || history.read(&name, span, keep, above));
    let read = read.await.map_err(|_| Wrong::failed())?;
    drop(turn);
    Ok(json(StatusCode::OK, &read))
}

/// Takes them away for good: those of the value that is named, with a list those of its rows, or of all when none is.
pub async fn clear(State(shared): App, uri: Uri) -> Answer {
    let name = asked(&uri, "name");
    if let Some(name) = &name
        && !shared.values.keeps_any(name)
    {
        return Err(not_kept());
    }
    let (history, values) = (Arc::clone(&shared.history), Arc::clone(&shared.values));
    let clear = move || match name {
        Some(name) => history.forget(&|own| own == name || values.list_of(own) == Some(&name)),
        None => history.clear(),
    };
    let cleared = tokio::task::spawn_blocking(clear).await;
    cleared.map_err(|_| Wrong::failed())?.map_err(|why| {
        let say = "The history can't be cleared now. Try again in a moment.";
        crate::log::say(&format!("the history can't be cleared: {why}"));
        Wrong::new(StatusCode::SERVICE_UNAVAILABLE, "busy", say)
    })?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
