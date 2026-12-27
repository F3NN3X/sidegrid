//! `/api/rust-panel`: where Rust Panel is on another PC. A code goes in, and the key that it is traded for never comes out.
use super::answer::{Answer, Wrong, json};
use super::connections::files;
use super::{Shared, said};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::Value;
use sidegrid_formats::types::{WireRustPanel, WireRustPanelAt};
use sidegrid_sources::{Host, Secret, rust_panel};
use std::sync::Arc;

type App = State<Arc<Shared>>;

const NOT_KEPT: &str = "Rust Panel let this PC in, and the key can't be saved here. Take this PC back in Rust Panel, and try again with a new code.";

pub async fn get(State(shared): App) -> Answer {
    let chosen = shared.values.setting("network.data.address");
    let chosen = chosen.as_ref().and_then(Value::as_str);
    let panel = shared.values.saved.panel(chosen);
    let paired = panel.as_ref().is_some_and(|panel| panel.key.is_some());
    let address = panel.map(|panel| panel.address);
    Ok(json(StatusCode::OK, &WireRustPanel { address, paired }))
}

pub async fn put(State(shared): App, body: Bytes) -> Answer {
    let WireRustPanelAt { address, code } = said(&body)?;
    let code = code.map(|code| Secret::new(code.to_string()));
    // It goes on when whoever asked is gone: a code is good once, and what came for it has to be kept.
    let done = tokio::spawn(keep(shared, address.to_string(), code)).await;
    done.map_err(|_| Wrong::failed())??;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn keep(shared: Arc<Shared>, address: String, code: Option<Secret>) -> Result<(), Wrong> {
    let saved = &shared.values.saved;
    saved.could_be_panel(&address)?;
    let kept = saved.panel_at(&address);
    let kept = kept.and_then(|panel| panel.key);
    let code = code.filter(|code| !code.expose().trim().is_empty());
    let key = rust_panel::key_of(&address, code.as_ref(), kept.as_ref()).await;
    let key = key.map_err(|why| {
        let code = if why.pairs { "pair" } else { "typed" };
        Wrong::new(StatusCode::UNPROCESSABLE_ENTITY, code, why.say)
    })?;
    let is_new = key.is_some();
    let done = files(shared, move |saved| saved.keep_panel(&address, key)).await;
    done.map_err(|why| match is_new {
        true => Wrong::new(StatusCode::CONFLICT, "key-left", NOT_KEPT),
        false => why,
    })
}
