//! `/api/rules`: how the rules of a screen stand now, and trying a page out on one display.
use super::answer::{Answer, Wrong, json};
use super::{Shared, asked, said};
use crate::logic::{Act, judged};
use crate::store::{Doc, Kind};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{StatusCode, Uri};
use axum::response::IntoResponse;
use serde_json::{Value, json as value};
use sidegrid_formats::types::{WirePageToTry, WireTryPage};
use std::sync::Arc;

type App = State<Arc<Shared>>;

/// Of one of the user's screens: each rule as the file has it, with whether it is true, and each display that shows the screen, with what
/// decides there.
pub async fn all(State(shared): App, uri: Uri) -> Answer {
    let screen = asked(&uri, "screen").ok_or_else(Wrong::missing)?;
    let id = screen.strip_prefix("mine/").ok_or_else(Wrong::missing)?;
    let doc = Doc::new(Kind::Screens, Some(id))?;
    let read = Arc::clone(&shared).files(move |store| store.read(&doc));
    let doc: Value = serde_json::from_slice(&read.await?.json).map_err(|_| Wrong::failed())?;
    let rules = doc["rules"].as_array().map_or(&[][..], Vec::as_slice);
    let mut displays = shared.logic.rules(&screen).await?;
    for display in &mut displays {
        let id = display["id"].as_str().unwrap_or_default();
        display["connections"] = shared.values.connections.of(id).into();
    }
    let told = value!({ "rules": judged(rules, &shared.values), "displays": displays });
    Ok(json(StatusCode::OK, &told))
}

pub async fn try_out(State(shared): App, body: Bytes) -> Answer {
    let WireTryPage { display, show } = said(&body)?;
    let act = show.map_or(Act::EndTry, |WirePageToTry { screen, page }| Act::Try {
        screen,
        page,
    });
    shared.logic.act(Some(&display), act).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
