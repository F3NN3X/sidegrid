//! What only the desktop app asks: to be watched, and to stop.
use super::Shared;
use super::answer::{Answer, Wrong, json};
use crate::app::Refused;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};
use sidegrid_formats::types::WireBeforeQuit;
use std::path::PathBuf;
use std::sync::Arc;

/// An app that finds the server running says which process it is, which version, and what the server is to start again. Without a
/// program the server stops when the app is gone.
#[derive(Serialize, Deserialize)]
pub struct Me {
    pub pid: u32,
    pub version: String,
    pub program: Option<PathBuf>,
}

pub async fn follow(State(shared): State<Arc<Shared>>, body: Bytes) -> Answer {
    let me: Me = serde_json::from_slice(&body)
        .map_err(|e| Wrong::new(StatusCode::BAD_REQUEST, "app", e.to_string()))?;
    let done = shared
        .app
        .follow(me.pid, me.program.as_deref(), &me.version);
    match done {
        Ok(()) => Ok(StatusCode::NO_CONTENT.into_response()),
        Err(Refused::Unknown) => {
            let say = "This is not the app it says it is.";
            Err(Wrong::new(StatusCode::BAD_REQUEST, "app", say))
        }
        Err(Refused::Other) => {
            crate::log::say("another version of the app is here, so this server makes room");
            shared.stop.begin();
            let say = "This server belongs to another version of the app, and stops.";
            Err(Wrong::new(StatusCode::CONFLICT, "other", say))
        }
    }
}

/// Said when the user quits or installs an update while muted in a call from here.
const UNMUTES: &str = "You are in a Discord call, and Sidegrid muted you. Discord will probably unmute you when Sidegrid closes. Mute yourself in Discord first.";

pub async fn before_quit() -> Answer {
    let say = sidegrid_sources::holds_mute().then(|| UNMUTES.to_string());
    Ok(json(StatusCode::OK, &WireBeforeQuit { say }))
}

pub async fn stop(State(shared): State<Arc<Shared>>) -> Answer {
    shared.stop.begin();
    Ok(json(StatusCode::ACCEPTED, &serde_json::json!({})))
}
