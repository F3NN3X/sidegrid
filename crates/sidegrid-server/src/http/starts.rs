//! `/api/starts`: what the studio is told of the programs that a key may start, and what was started. The list itself is in the settings,
//! which only the app on this PC writes.
use super::answer::{Answer, Wrong, json};
use super::{Shared, said};
use crate::programs::start;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::json as value;
use sidegrid_formats::types::WireLookAtProgram;
use std::sync::Arc;

type App = State<Arc<Shared>>;

async fn work<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, Wrong> {
    let done = tokio::task::spawn_blocking(work).await;
    done.map_err(|_| Wrong::failed())
}

pub async fn all(State(shared): App) -> Answer {
    let programs = Arc::clone(&shared.programs);
    let told = work(move || value!({ "starts": programs.log(), "lacks": programs.lacks() }));
    Ok(json(StatusCode::OK, &told.await?))
}

/// Whether this could be on the list, and is there. Nothing is started or written.
pub async fn look(body: Bytes) -> Answer {
    let asked: WireLookAtProgram = said(&body)?;
    match work(move || start::lack(&asked.run)).await? {
        Some(why) => Err(Wrong::new(StatusCode::UNPROCESSABLE_ENTITY, "program", why)),
        None => Ok(StatusCode::NO_CONTENT.into_response()),
    }
}
