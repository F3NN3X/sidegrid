//! `/api/monitors`: the monitors of this PC, for a new screen that is made for one of them.
use super::Shared;
use super::answer::{Answer, Wrong, json};
use crate::displays::together::Together;
use crate::pc::monitors;
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::json as value;
use std::sync::Arc;

pub async fn all(State(app): State<Arc<Shared>>) -> Answer {
    let look = move || (monitors::all(), Together::read(app.store.root()));
    let found = tokio::task::spawn_blocking(look).await;
    let (found, together) = found.map_err(|_| Wrong::failed())?;
    let monitors: Vec<_> = found
        .iter()
        .map(|m| value!({ "title": m.title, "path": m.path, "main": m.is_main(), "shared": m.is_shared(&found), "width": m.width, "height": m.height }))
        .collect();
    let mut told = value!({ "monitors": monitors, "together": together.pairs() });
    if monitors::are_remote() {
        told["remote"] = true.into();
    }
    Ok(json(StatusCode::OK, &told))
}
