//! `/api/monitors`: the monitors of this PC, for a new screen that is made for one of them.
use super::answer::{Answer, Wrong, json};
use crate::pc::monitors;
use axum::http::StatusCode;
use serde_json::json as value;

pub async fn all() -> Answer {
    let found = tokio::task::spawn_blocking(monitors::all).await;
    let found = found.map_err(|_| Wrong::failed())?;
    let monitors: Vec<_> = found
        .iter()
        .map(|m| value!({ "title": m.title, "path": m.path, "main": m.is_main(), "shared": m.is_shared(&found), "width": m.width, "height": m.height }))
        .collect();
    Ok(json(StatusCode::OK, &value!({ "monitors": monitors })))
}
