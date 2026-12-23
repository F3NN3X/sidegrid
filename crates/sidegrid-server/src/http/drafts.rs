//! `/api/drafts`: what is being worked on in the studio, so it is there again after a crash.
use super::answer::{Answer, Wrong, raw_json};
use super::{Shared, editors};
use crate::displays::Caller;
use crate::store::{Doc, Kind};
use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::Value;
use sidegrid_formats::types::WireDraft;
use std::sync::Arc;

type App = State<Arc<Shared>>;
type Name = Path<(String, String)>;

pub async fn read(State(shared): App, Path((kind, id)): Name) -> Answer {
    let doc = Doc::new(Kind::named(&kind)?, Some(&id))?;
    let json = shared.files(move |store| store.draft(&doc)).await?;
    Ok(raw_json(StatusCode::OK, json))
}

pub async fn keep(
    State(shared): App,
    Extension(caller): Extension<Caller>,
    Path((kind, id)): Name,
    body: Bytes,
) -> Answer {
    let doc = Doc::new(Kind::named(&kind)?, Some(&id))?;
    serde_json::from_slice::<WireDraft>(&body).map_err(|e| {
        let why = format!("This is not a draft: {e}");
        Wrong::new(StatusCode::UNPROCESSABLE_ENTITY, "unusable", why)
    })?;
    let new = || serde_json::from_slice(&body).map(|mut draft: Value| draft["doc"].take());
    editors::may_add(&shared, &caller, body.len()).await?;
    editors::may_say(&shared, &caller, &doc, new).await?;
    let keep = shared.files(move |store| store.keep_draft(&doc, &body));
    keep.await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub async fn remove(State(shared): App, Path((kind, id)): Name) -> Answer {
    let doc = Doc::new(Kind::named(&kind)?, Some(&id))?;
    shared.files(move |store| store.drop_draft(&doc)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
