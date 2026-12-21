//! `/api/values`: what every value is, and a picture of now. And `/api/picture`, for the values that are pictures.
use super::Shared;
use super::answer::{Answer, Wrong, json, raw_json};
use super::live::names_in;
use crate::values::pattern::Pattern;
use axum::extract::{Path, State};
use axum::http::{StatusCode, Uri, header};
use axum::response::IntoResponse;
use std::sync::Arc;

type App = State<Arc<Shared>>;

/// Another picture has another address. Only who asked for it may keep it.
const FOR_EVER: &str = "private, max-age=31536000, immutable";

pub async fn list(State(shared): App) -> Answer {
    Ok(json(StatusCode::OK, &shared.values.list()))
}

/// Of the names that are asked for, or of all of them.
pub async fn now(State(shared): App, uri: Uri) -> Answer {
    let names = names_in(&uri)?.unwrap_or_else(|| vec![Pattern::All]);
    Ok(raw_json(StatusCode::OK, shared.values.now(names)))
}

pub async fn picture(State(shared): App, Path(version): Path<String>) -> Answer {
    let found = shared.values.find_picture(&version);
    let picture = found.ok_or_else(Wrong::missing)?;
    let headers = [
        (header::CONTENT_TYPE, picture.media_type.as_str()),
        (header::CACHE_CONTROL, FOR_EVER),
    ];
    Ok((headers, picture.bytes.clone()).into_response())
}
