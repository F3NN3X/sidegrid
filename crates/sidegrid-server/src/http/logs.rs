//! `/api/logs`: the end of what the server and the app wrote down.
use super::Shared;
use super::answer::{Answer, Wrong, json};
use crate::log;
use crate::store::disk;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use sidegrid_formats::types::WireLog;
use std::sync::Arc;

const PROGRAMS: [&str; 2] = ["server", "app"];

pub async fn read(State(shared): State<Arc<Shared>>, Path(program): Path<String>) -> Answer {
    let program = PROGRAMS.into_iter().find(|p| *p == program);
    let program = program.ok_or_else(Wrong::missing)?;
    let read =
        shared.files(move |store| log::last(store.root(), program).map_err(|e| disk::refused(&e)));
    let lines = read.await?.unwrap_or_default();
    Ok(json(StatusCode::OK, &WireLog { lines }))
}
