//! `GET /api/displays`: every display and how it is doing, for the studio.
use super::Shared;
use super::answer::{Answer, json};
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::{Value, json as value};
use std::sync::Arc;

/// Every display, as `WireDisplays`.
pub async fn all(State(shared): State<Arc<Shared>>) -> Answer {
    let all = shared.displays.all();
    let ids = all.iter().filter_map(|d| d["id"].as_str());
    let one = |id| {
        let mut about = shared.logic.told(id)?.about.clone();
        about["connections"] = shared.values.connections.of(id).into();
        if let Some(port) = shared.displays.left_at(id) {
            about["left"] = port.into();
        }
        Some(about)
    };
    let displays: Vec<Value> = ids.filter_map(one).collect();
    let mut told = value!({ "displays": displays });
    if let Some(muted) = shared.logic.alerts().muted {
        told["muted"] = muted.into();
    }
    Ok(json(StatusCode::OK, &told))
}
