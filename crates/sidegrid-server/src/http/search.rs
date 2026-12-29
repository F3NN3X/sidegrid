//! `/api/search`: searching in Spotify from a display. What is found goes back in the answer, to the display that asked. It is never a value,
//! so no other display, no page of the studio, no rule and no history has it.
use super::answer::{Answer, Wrong, json};
use super::live::not_on_it;
use super::{Shared, said};
use crate::displays::Caller;
use axum::body::Bytes;
use axum::extract::{Extension, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::{Map, Value, json as value};
use sidegrid_formats::types::WireSearch;
use std::sync::Arc;

pub const PATH: &str = "/api/search";
/// What a card sends that opens the search. The page opens it, and this is what lets the display ask here.
const OPENS: &str = "spotify.search";
const SOURCE: &str = "spotify";
const FIND: &str = "spotify.find";
const PLAY: &str = "spotify.play-found";

pub async fn search(
    State(shared): State<Arc<Shared>>,
    Extension(caller): Extension<Caller>,
    body: Bytes,
) -> Answer {
    let asked: WireSearch = said(&body)?;
    // Nobody but a display types here: not the app, and so nothing that speaks for it.
    let may = matches!(caller, Caller::Display { .. }).then(|| shared.may(&caller));
    let card = Some(asked.card.as_str());
    let is_on_it =
        |may: &crate::displays::may::May| may.command(OPENS, &Map::new(), card, |_| true);
    if !may.flatten().is_some_and(|may| is_on_it(&may)) {
        return Err(not_on_it());
    }
    let ask = |command, with: Value| {
        let with = with.as_object().cloned().unwrap_or_default();
        shared.values.find(SOURCE, command, with)
    };
    match (asked.find, asked.play) {
        (Some(words), None) => {
            let found = ask(FIND, value!({ "words": words.as_str() })).await?;
            let found = if found.is_array() { found } else { value!([]) };
            Ok(json(StatusCode::OK, &value!({ "found": found })))
        }
        (None, Some(uri)) => {
            ask(PLAY, value!({ "uri": uri.as_str() })).await?;
            Ok(StatusCode::ACCEPTED.into_response())
        }
        _ => {
            let say = "Say what to search for, or what to play.";
            Err(Wrong::new(StatusCode::BAD_REQUEST, "request", say))
        }
    }
}
