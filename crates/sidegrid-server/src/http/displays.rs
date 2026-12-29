//! `GET /api/displays`: every display and how it is doing, for the studio. `PUT /api/displays/{id}/screen`: which screen it shows.
//! `POST /api/displays/name`: one or each shows what it is called.
use super::answer::{Answer, Wrong, json};
use super::{Shared, said};
use crate::displays::Caller;
use crate::logic::Act;
use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::{Value, json as value};
use sidegrid_formats::types::{WireGiveScreen, WireShowName};
use std::sync::Arc;

/// Every display, as `WireDisplays`. Another PC that edits isn't told which page is shown, nor of the island: with a rule of its own about a
/// private value it could read that by them. Until when the alerts are quiet is nothing for it either.
pub async fn all(
    State(shared): State<Arc<Shared>>,
    Extension(caller): Extension<Caller>,
) -> Answer {
    let all = shared.displays.all();
    let ids = all.iter().filter_map(|d| d["id"].as_str());
    let is_editor = matches!(caller, Caller::Editor { .. });
    let one = |id| {
        let mut about = shared.logic.told(id)?.about.clone();
        if is_editor && let Some(about) = about.as_object_mut() {
            about.insert("page".into(), "".into());
            about.insert("island".into(), false.into());
            about.remove("waits");
        }
        about["connections"] = shared.values.connections.of(id).into();
        if shared.values.connections.is_secure(id) {
            about["secure"] = true.into();
        }
        if let Some(port) = shared.displays.left_at(id) {
            about["left"] = port.into();
        }
        Some(about)
    };
    let displays: Vec<Value> = ids.filter_map(one).collect();
    let mut told = value!({ "displays": displays });
    if caller == Caller::App
        && let Some(muted) = shared.logic.alerts().muted
    {
        told["muted"] = muted.into();
    }
    Ok(json(StatusCode::OK, &told))
}

/// Has a display show this screen from now on, also when somebody had it show another one for a while.
pub async fn give(
    State(shared): State<Arc<Shared>>,
    Path(id): Path<String>,
    body: Bytes,
) -> Answer {
    let WireGiveScreen { screen } = said(&body)?;
    if let Some(name) = &screen
        && !shared
            .logic
            .choices()
            .screens
            .iter()
            .any(|s| s["name"] == name.as_str())
    {
        let say = "Screen not found. Check the screen name.";
        return Err(Wrong::new(StatusCode::NOT_FOUND, "missing", say));
    }
    let (own, display) = (Arc::clone(&shared), id.clone());
    let give = move || {
        let screen = screen.as_ref().map(|screen| screen.as_str());
        own.displays.give_screen(&display, screen)
    };
    let given = tokio::task::spawn_blocking(give).await;
    given.map_err(|_| Wrong::failed())??;
    shared.tell().await?;
    shared.logic.act(Some(&id), Act::Screen(None)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// Has a display that is open show its name for some seconds, or each its own. It is no touch, and changes nothing.
pub async fn name(State(shared): State<Arc<Shared>>, body: Bytes) -> Answer {
    let WireShowName { display } = said(&body)?;
    let all = shared.displays.all();
    let is_meant = |own: &Value| display.as_ref().is_none_or(|id| own["id"] == id.as_str());
    let mut names = all.iter().filter(|own| is_meant(own)).peekable();
    if names.peek().is_none() {
        return Err(Wrong::missing());
    }
    let names = names.filter_map(|own| Some((own["id"].as_str()?, own["title"].as_str()?)));
    if shared.values.connections.name(&names.collect()) {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let say = "Open the display before identifying it.";
    Err(Wrong::new(StatusCode::CONFLICT, "not-open", say))
}
