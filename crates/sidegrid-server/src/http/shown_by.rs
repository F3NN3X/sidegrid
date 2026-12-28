//! `/api/shown-by`: the displays that Rust Panel shows on this PC, and how one gets a window of ours instead. `PUT /api/windows`: the app says
//! which windows it has.
use super::answer::{Answer, Wrong, json};
use super::{Shared, said};
use crate::shown::Open;
use crate::shown::theirs::{self, NotTaken};
use crate::shown::words::Monitor;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::json as value;
use sidegrid_formats::types::{WireShowHere, WireWindows};
use std::sync::Arc;

type App = State<Arc<Shared>>;

pub async fn all(State(shared): App) -> Answer {
    let one = |p: crate::shown::words::Panel| {
        let (monitor, path) = (p.monitor.title, p.monitor.path);
        value!({ "panel": p.panel, "name": p.name, "display": p.display, "monitor": monitor, "path": path, "fills": p.fills })
    };
    let Some(panels) = theirs::panels(&shared).await else {
        return Ok(json(
            StatusCode::OK,
            &value!({ "panels": [], "silent": true }),
        ));
    };
    let panels: Vec<_> = panels.into_iter().map(one).collect();
    Ok(json(StatusCode::OK, &value!({ "panels": panels })))
}

pub async fn here(State(shared): App, body: Bytes) -> Answer {
    let WireShowHere { panel, display, on } = said(&body)?;
    match (on, panel) {
        (Some(on), _) => {
            let (title, path) = (on.monitor.to_string(), on.path.to_string());
            theirs::put(&shared, &display, Monitor { title, path }, on.leaves).await?;
        }
        (None, Some(panel)) => theirs::take(&shared, &panel, &display).await?,
        (None, None) => theirs::back(&shared, &display).await?,
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub async fn windows(State(shared): App, body: Bytes) -> Answer {
    let WireWindows {
        app,
        number,
        windows,
    } = said(&body)?;
    let windows = windows.into_iter().map(|one| Open {
        display: one.display,
        is_seen: one.seen,
    });
    let away = shared.shown.tell(app, number, windows.collect());
    Ok(json(StatusCode::OK, &value!({ "away": away })))
}

impl From<NotTaken> for Wrong {
    fn from(why: NotTaken) -> Self {
        let (code, say) = match why {
            NotTaken::Busy => ("busy", "Another display is moving. Try again shortly."),
            NotTaken::NotThere => (
                "not-there",
                "Start Rust Panel and check that it shows this display.",
            ),
            NotTaken::Full => (
                "monitor-taken",
                "Monitor already assigned. Choose another monitor.",
            ),
            NotTaken::NotClosed => (
                "not-closed",
                "Rust Panel couldn't close its panel. Close it there and retry. Nothing changed.",
            ),
            NotTaken::NotOpened => (
                "not-opened",
                "Couldn't open the window. Rust Panel resumed showing this display.",
            ),
            NotTaken::Silent => (
                "silent",
                "Rust Panel is running but doesn't answer, so it can still have this display open. Nothing was changed. Close Rust Panel, or try again.",
            ),
            NotTaken::Small => (
                "small",
                "Rust Panel has this display in a panel that doesn't fill the monitor. Turn that panel off there first.",
            ),
            NotTaken::Changed => (
                "changed",
                "Display changed. Check its current location and retry.",
            ),
            NotTaken::Late => (
                "late",
                "Display not visible. Sidegrid is retrying automatically.",
            ),
        };
        Self::new(StatusCode::CONFLICT, code, say)
    }
}
