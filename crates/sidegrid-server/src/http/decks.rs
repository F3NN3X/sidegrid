//! `/api/decks`: the virtual decks in the Stream Deck app, for the studio. What they are doing and their keys are values, `deck.*`.
use super::answer::{Answer, Wrong, json};
use super::connections::files;
use super::{Shared, said};
use crate::connections::Change;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use sidegrid_formats::types::{WireAddedDeck, WireDeck};
use std::sync::Arc;

type App = State<Arc<Shared>>;

fn change_in(body: &[u8]) -> Result<Change, Wrong> {
    let deck: WireDeck = said(body)?;
    let side = |side: std::num::NonZeroU64| u32::try_from(side.get()).unwrap_or(u32::MAX);
    Ok(Change {
        name: deck.name.map(|name| name.to_string()),
        columns: deck.columns.map(side),
        rows: deck.rows.map(side),
    })
}

pub async fn add(State(shared): App, body: Bytes) -> Answer {
    let change = change_in(&body)?;
    let id = files(shared, move |saved| saved.add_deck(change)).await?;
    Ok(json(StatusCode::CREATED, &WireAddedDeck { id }))
}

pub async fn change(State(shared): App, Path(id): Path<String>, body: Bytes) -> Answer {
    let change = change_in(&body)?;
    files(shared, move |saved| saved.change_deck(&id, change)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// It goes in the app too: now, or when that is there again.
pub async fn forget(State(shared): App, Path(id): Path<String>) -> Answer {
    files(shared, move |saved| saved.forget_deck(&id)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
