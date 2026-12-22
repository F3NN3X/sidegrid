//! `/api/control`: what a remote, a script or a Stream Deck can change, with a key of its own. It sees which displays there are and
//! their pages, and no value.
use super::answer::{Answer, Wrong, json};
use super::{Shared, said};
use crate::logic::{Act, MOST_MUTED};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::{Value, json as value};
use sidegrid_formats::types::{WireControl, WireControlMute};
use std::sync::Arc;

type App = State<Arc<Shared>>;

/// Every display, as `WireDisplays`.
pub async fn displays(State(shared): App) -> Answer {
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

/// A number that is from 0 to this, as its schema has it.
pub fn within(number: Option<f64>, what: &str, most: f64) -> Result<Option<f64>, Wrong> {
    if number.is_none_or(|n| (0.0..=most).contains(&n)) {
        return Ok(number);
    }
    let say = format!("\"{what}\" is from 0 to {most}.");
    Err(Wrong::new(StatusCode::UNPROCESSABLE_ENTITY, "range", say))
}

pub async fn change(State(shared): App, body: Bytes) -> Answer {
    let control: WireControl = said(&body)?;
    let mut acts = Vec::new();
    if control.own == Some(true) {
        acts.push(Act::Screen(None));
    } else if let Some(screen) = &control.screen {
        acts.push(Act::Screen(Some(screen.to_string())));
    }
    if let Some(page) = &control.page {
        let page = page.to_string();
        acts.push(Act::Page { page, key: true });
    }
    acts.extend(within(control.dim, "dim", 100.0)?.map(Act::Dim));
    acts.extend(control.island.map(|on| Act::Island(Some(on))));
    if let Some(WireControlMute::Number(minutes)) = control.mute {
        within(Some(minutes), "mute", MOST_MUTED)?;
    }
    acts.extend(control.mute.map(|mute| match mute {
        WireControlMute::Boolean(true) => Act::Mute(None),
        WireControlMute::Boolean(false) => Act::Unmute,
        WireControlMute::Number(minutes) => Act::Mute(Some(minutes)),
    }));
    if acts.is_empty() {
        let say = "This doesn't say what to change.";
        return Err(Wrong::new(StatusCode::BAD_REQUEST, "request", say));
    }
    let display = control.display.as_ref().map(|id| id.to_string());
    shared.logic.acts(display.as_deref(), acts).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
