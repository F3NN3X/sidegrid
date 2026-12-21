//! `/api/alerts`: what is wrong now and what was, and trying one out. `/api/seen`: somebody has seen one.
use super::answer::{Answer, json};
use super::{Shared, said};
use crate::displays::Caller;
use crate::logic::Act;
use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use sidegrid_formats::types::WireSeenAlert;
use std::sync::Arc;

type App = State<Arc<Shared>>;

pub async fn all(State(shared): App) -> Answer {
    let alerts = shared.logic.alerts();
    let told = serde_json::json!({ "open": alerts.open, "history": *alerts.history });
    Ok(json(StatusCode::OK, &told))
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
