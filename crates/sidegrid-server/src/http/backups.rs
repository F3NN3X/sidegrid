//! `/api/backups`: making one, and putting one back.
use super::Shared;
use super::answer::{Answer, json};
use crate::store::{Made, Restored};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde_json::Value;
use sidegrid_formats::types::{WireBackup, WireBackupFile, WireBackups, WireRestored};
use std::sync::Arc;

type App = State<Arc<Shared>>;

fn told(Made { name, left }: Made) -> WireBackup {
    WireBackup { name, left }
}

pub async fn all(State(shared): App) -> Answer {
    let backups = shared.files(|store| store.backups()).await?;
    let one = |(name, bytes)| WireBackupFile { name, bytes };
    let backups = backups.into_iter().map(one).collect();
    Ok(json(StatusCode::OK, &WireBackups { backups }))
}

pub async fn make(State(shared): App) -> Answer {
    let made = shared.files(|store| store.back_up()).await?;
    Ok(json(StatusCode::CREATED, &told(made)))
}

/// Puts one back. When it doesn't have everything it says so first, and `{ "accept": true }` goes on.
pub async fn restore(State(shared): App, Path(name): Path<String>, body: Bytes) -> Answer {
    let said: Option<Value> = serde_json::from_slice(&body).ok();
    let accept = said.is_some_and(|s| s.get("accept") == Some(&Value::Bool(true)));
    let done = Arc::clone(&shared).files(move |store| store.restore(&name, accept));
    let Restored {
        before,
        backup,
        packages,
    } = done.await?;
    let own = Arc::clone(&shared.packages);
    let _ = tokio::task::spawn_blocking(move || own.expect(&packages)).await;
    shared.tell().await?;
    Ok(json(StatusCode::OK, &WireRestored { before, backup }))
}
