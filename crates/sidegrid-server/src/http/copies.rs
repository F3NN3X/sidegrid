//! `/api/copies/seen`: the user knows of a text that was written by hand while the document was saved. `/api/status` tells of it until
//! then.
use super::Shared;
use super::answer::{Answer, Wrong};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use sidegrid_formats::types::WireSeen;
use std::sync::Arc;

pub async fn seen(State(shared): State<Arc<Shared>>, body: Bytes) -> Answer {
    let WireSeen { copy } = serde_json::from_slice(&body)
        .map_err(|e| Wrong::new(StatusCode::BAD_REQUEST, "request", e.to_string()))?;
    shared.files(move |store| store.seen(&copy)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
