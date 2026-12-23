//! `/api/first-start`: whether the studio begins with it, the Sidegrid 1.x that is on this PC, and that everything here was the preview's.
//! Deleting it says that the user is through.
use super::Shared;
use super::answer::{Answer, json};
use crate::came::Came;
use crate::folder::local;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::{Value, json as value};
use sidegrid_build::{IS_REAL, PREVIEW};
use std::path::Path;
use std::sync::Arc;

type App = State<Arc<Shared>>;

/// What it was called, where it kept everything, and what only its program has: both in the user's local app data. The newest first. The real
/// Sidegrid 2 has the name and the place of the first, so its program's own file says nothing.
const EARLIER: [(&str, &str, &str); 2] = [
    (
        "Sidegrid 1.4",
        r"dev.themely.sidegrid\Dashboard",
        r"Sidegrid\app",
    ),
    (
        "InfoPanel Studio",
        r"InfoPanel\Dashboard",
        r"InfoPanel Studio\infopanel-studio.exe",
    ),
];
/// What the first of them never had: with this beside it, what is left there of it was put over.
const OURS: &str = "sidegrid-server.exe";

/// Whether the program of one of them can still be started.
fn is_installed(local: &Path, only: &str) -> bool {
    let only = local.join(only);
    only.exists() && !only.with_file_name(OURS).exists()
}

/// Only whether they are there: nothing in them is read. `instead`: this one has the place of it, so one of them has to go for the other.
fn earlier() -> Option<Value> {
    let local = local()?;
    EARLIER.iter().find_map(|(title, folder, only)| {
        let folder = local.join(folder);
        folder.is_dir().then(|| {
            value!({
                "title": title, "folder": folder.display().to_string(),
                "program": is_installed(&local, only), "instead": IS_REAL,
            })
        })
    })
}

/// Until the user was told. `program`: the preview is still installed.
fn came(root: &Path) -> Option<Value> {
    let came = Came::read(root).filter(|came| !came.seen)?;
    let program = format!(r"{}\{}.exe", PREVIEW.name, PREVIEW.program);
    let is_there = local().is_some_and(|local| local.join(program).is_file());
    Some(value!({ "from": came.from.display().to_string(), "program": is_there }))
}

pub async fn read(State(shared): App) -> Answer {
    let found = shared.files(|store| {
        let (first, came) = (store.is_first_start()?, store.within(came));
        Ok(value!({ "first": first, "earlier": earlier(), "came": came }))
    });
    Ok(json(StatusCode::OK, &found.await?))
}

pub async fn over(State(shared): App) -> Answer {
    let over = shared.files(|store| {
        store.first_start_is_over()?;
        let came = store.within(Came::read).filter(|came| !came.seen);
        let seen = came.map(|came| Came { seen: true, ..came });
        let written = seen.map_or(Ok(()), |seen| store.within(|root| seen.write(root)));
        written.map_err(|e| store.why(&e))
    });
    over.await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
