//! `/api/first-start`: whether the studio begins with it, and the Sidegrid 1.x that is on this PC. Deleting it says that the user is through.
use super::Shared;
use super::answer::{Answer, json};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::{Value, json as value};
use std::path::PathBuf;
use std::sync::Arc;

type App = State<Arc<Shared>>;

/// What it was called, where it kept everything, and its program: both in the user's local app data. The newest first.
const EARLIER: [(&str, &str, &str); 2] = [
    (
        "Sidegrid 1.4",
        r"dev.themely.sidegrid\Dashboard",
        r"Sidegrid\sidegrid.exe",
    ),
    (
        "InfoPanel Studio",
        r"InfoPanel\Dashboard",
        r"InfoPanel Studio\infopanel-studio.exe",
    ),
];

/// `SIDEGRID_EARLIER_DIR`, or the user's local app data. A debug build only takes the first: a test never looks at someone's 1.x.
fn local() -> Option<PathBuf> {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let usual = || set("LOCALAPPDATA").filter(|_| !cfg!(debug_assertions));
    set("SIDEGRID_EARLIER_DIR")
        .or_else(usual)
        .map(PathBuf::from)
}

/// Only whether they are there: nothing in them is read.
fn earlier() -> Option<Value> {
    let local = local()?;
    EARLIER.iter().find_map(|(title, folder, program)| {
        let folder = local.join(folder);
        let program = local.join(program).is_file();
        folder.is_dir().then(
            || value!({ "title": title, "folder": folder.display().to_string(), "program": program }),
        )
    })
}

pub async fn read(State(shared): App) -> Answer {
    let found = shared
        .files(|store| Ok(value!({ "first": store.is_first_start()?, "earlier": earlier() })));
    Ok(json(StatusCode::OK, &found.await?))
}

pub async fn over(State(shared): App) -> Answer {
    shared.files(|store| store.first_start_is_over()).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
