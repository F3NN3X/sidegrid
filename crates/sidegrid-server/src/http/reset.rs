//! `/api/reset`: everything begins anew, after a backup.
use super::Shared;
use super::answer::{Answer, json};
use crate::store::Before;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::Value;
use sidegrid_formats::types::WireRestored;
use std::sync::Arc;

/// When the backup doesn't have everything it says so first, and `{ "accept": true }` goes on.
pub async fn reset(State(shared): State<Arc<Shared>>, body: Bytes) -> Answer {
    let said: Option<Value> = serde_json::from_slice(&body).ok();
    let accept = said.is_some_and(|s| s.get("accept") == Some(&Value::Bool(true)));
    let done = Arc::clone(&shared).files(move |store| store.begin_anew(accept));
    let Before { before, backup } = done.await?;
    let own = Arc::clone(&shared);
    // A key goes with it, and nobody would look for that in the backup.
    let secure = Arc::clone(&shared.secure);
    let gone = tokio::task::spawn_blocking(move || secure.remove()).await;
    if !matches!(gone, Ok(Ok(()))) {
        crate::log::say("the certificate for https couldn't be deleted");
    }
    let _ = tokio::task::spawn_blocking(move || own.displays.send_editors_away()).await;
    shared.tell().await?;
    Ok(json(StatusCode::OK, &WireRestored { before, backup }))
}
