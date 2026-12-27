//! `/api/shown-by`: the displays that Rust Panel shows on this PC, and how one gets a window of ours instead. `PUT /api/windows`: the app says
//! which windows it has.
use super::answer::{Answer, Wrong, json};
use super::{Shared, said};
use crate::shown::Open;
use crate::shown::theirs::{self, NotTaken};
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
    let panels: Vec<_> = theirs::panels(&shared).await.into_iter().map(one).collect();
    Ok(json(StatusCode::OK, &value!({ "panels": panels })))
}

pub async fn here(State(shared): App, body: Bytes) -> Answer {
    let WireShowHere { panel, display } = said(&body)?;
    theirs::take(&shared, &panel, &display).await?;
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
            NotTaken::Busy => (
                "busy",
                "Another display is changing places right now. Try again in a moment.",
            ),
            NotTaken::NotThere => (
                "not-there",
                "Rust Panel doesn't show this display any more, or isn't running.",
            ),
            NotTaken::Full => (
                "monitor-taken",
                "Another display has a window on this monitor already.",
            ),
            NotTaken::NotClosed => (
                "not-closed",
                "Rust Panel didn't close its panel, so nothing was changed.",
            ),
            NotTaken::NotOpened => (
                "not-opened",
                "The window didn't open, so Rust Panel shows this display again.",
            ),
            NotTaken::Late => (
                "late",
                "Nothing shows this display right now. Sidegrid keeps trying to open its window.",
            ),
        };
        Self::new(StatusCode::CONFLICT, code, say)
    }
}
