//! `/api/fonts`: the fonts of the library with all their weights, for whoever draws with them, and one from Google for who edits.
use super::answer::{Answer, Wrong, json};
use super::live::not_on_it;
use super::{Shared, pages, said};
use crate::displays::Caller;
use crate::google_fonts;
use crate::store::Face;
use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use serde_json::{Value, json as value};
use sidegrid_formats::types::{WireAddedFile, WireGetFont};
use std::sync::Arc;

type App = State<Arc<Shared>>;

/// One at a time, so a font that is asked for twice is fetched once.
static FETCHING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Has a font from Google in the library. One that is there already is asked of nobody.
pub async fn get(State(shared): App, body: Bytes) -> Answer {
    let WireGetFont { google } = said(&body)?;
    let family = google.to_string();
    let _one = FETCHING.lock().await;
    let own = family.clone();
    let there = Arc::clone(&shared).files(move |store| store.from_google(&own));
    if let Some(name) = there.await? {
        return Ok(json(StatusCode::OK, &WireAddedFile { name, had: true }));
    }
    let found = google_fonts::fetch(&family).await;
    let found = found.map_err(|say| Wrong::new(StatusCode::BAD_GATEWAY, "font", say))?;
    let add = shared.files(move |store| {
        let named = |(at, (weight, bytes))| match at {
            0 => (format!("{family}.woff2"), bytes),
            _ => (format!("{family} {weight}.woff2"), bytes),
        };
        let files: Vec<_> = found.into_iter().enumerate().map(named).collect();
        store.add_font(&files)
    });
    let name = add.await?;
    Ok(json(
        StatusCode::CREATED,
        &WireAddedFile { name, had: false },
    ))
}

/// As `WireFontFace` has it.
pub(super) fn told(Face { name, about }: &Face) -> Value {
    value!({ "file": name, "weight": about.weights(), "slant": about.slant })
}

/// The files of a font that the display's screen or one of its themes names, one for each weight.
pub async fn faces(
    State(shared): App,
    Extension(caller): Extension<Caller>,
    Path(name): Path<String>,
) -> Answer {
    if shared.may(&caller).is_some_and(|may| !may.font(&name)) {
        return Err(not_on_it());
    }
    let all = shared.files(move |store| store.font(&name)).await?;
    let faces: Vec<_> = all.iter().map(told).collect();
    Ok(json(StatusCode::OK, &value!({ "faces": faces })))
}

pub async fn face(
    State(shared): App,
    Extension(caller): Extension<Caller>,
    Path((name, file)): Path<(String, String)>,
) -> Answer {
    if shared.may(&caller).is_some_and(|may| !may.font(&name)) {
        return Err(not_on_it());
    }
    let bytes = shared.files(move |store| store.face(&name, &file)).await?;
    let headers = [
        (header::CONTENT_TYPE, pages::kind(".woff2")),
        (header::CACHE_CONTROL, "no-cache"),
    ];
    Ok((headers, bytes).into_response())
}
