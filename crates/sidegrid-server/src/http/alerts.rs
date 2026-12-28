//! `/api/alerts`: what is wrong now, what was and how each stands, whether one would have come, and trying one out. `/api/seen`: somebody has seen one.
use super::answer::{Answer, Wrong, json};
use super::{Shared, said};
use crate::displays::Caller;
use crate::logic::{self, Act, judged_alerts, when_of};
use crate::store::{Doc, Kind};
use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::{Value, json as value};
use sidegrid_formats::types::{Alert, WireAlertToLookBack, WireSeenAlert};
use std::sync::Arc;

type App = State<Arc<Shared>>;

pub async fn all(State(shared): App) -> Answer {
    let stands = shared.logic.stands().await?;
    let file = file(&shared).await?;
    let each = file["alerts"].as_array().map_or(&[][..], Vec::as_slice);
    let alerts = shared.logic.alerts();
    let mut told = Vec::new();
    for (alert, mut one) in each
        .iter()
        .zip(judged_alerts(each, &shared.values, when_of::<Alert>))
    {
        let Some(id) = alert["id"].as_str() else {
            continue;
        };
        (one["id"], one["on"], one["seen"]) = (id.into(), false.into(), false.into());
        let stand = stands.iter().find(|stand| stand["id"] == id);
        for (key, value) in stand.and_then(Value::as_object).into_iter().flatten() {
            one[key] = value.clone();
        }
        let is_it = |row: &&Value| row["alert"] == id && row["test"] != true;
        if let Some(row) = alerts.history.iter().find(is_it) {
            one["last"] = row["started"].clone();
        }
        told.push(one);
    }
    let mut told = value!({ "open": alerts.open, "history": *alerts.history, "alerts": told });
    if let Some(muted) = alerts.muted {
        told["muted"] = muted.into();
    }
    Ok(json(StatusCode::OK, &told))
}

/// The alerts as the file has them. Null when it can't be read: what is wrong now is told all the same.
async fn file(shared: &Arc<Shared>) -> Result<Value, Wrong> {
    let doc = Doc::new(Kind::Alerts, None)?;
    let read = Arc::clone(shared).files(move |store| store.read(&doc));
    let read = read.await.ok();
    Ok(read
        .and_then(|read| serde_json::from_slice(&read.json).ok())
        .unwrap_or_default())
}

/// When an alert would have come in the last minutes, also one that isn't saved.
pub async fn past(State(shared): App, body: Bytes) -> Answer {
    let WireAlertToLookBack { alert } = said(&body)?;
    let usual = file(&shared).await?;
    let look = move || logic::past(alert, &usual, &shared.values, &shared.history);
    let told = tokio::task::spawn_blocking(look).await;
    Ok(json(StatusCode::OK, &told.map_err(|_| Wrong::failed())?))
}

pub async fn test(State(shared): App, Path(id): Path<String>) -> Answer {
    shared.logic.act(None, Act::Test(id)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// A display can only say it of what it shows.
pub async fn seen(State(shared): App, Extension(caller): Extension<Caller>, body: Bytes) -> Answer {
    let seen: WireSeenAlert = said(&body)?;
    let display = match &caller {
        Caller::Display { id, .. } => Some(id.as_str()),
        _ => None,
    };
    let id = seen.id.to_string();
    shared.logic.act(display, Act::Seen(id)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
