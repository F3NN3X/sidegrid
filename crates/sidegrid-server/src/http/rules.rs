//! `/api/rules`: how the rules of a screen stand now, and trying a page out on one display.
use super::answer::{Answer, Wrong, json};
use super::{Shared, asked, said};
use crate::logic::{Act, countdowns_of, judged, when_of};
use crate::store::{Doc, Kind};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{StatusCode, Uri};
use axum::response::IntoResponse;
use serde_json::{Value, json as value};
use sidegrid_formats::types::{IslandRule, Rule, WirePageToTry, WireTryPage};
use std::sync::Arc;

type App = State<Arc<Shared>>;

/// Of one of the user's screens: each rule as the file has it, with whether it is true, and each display that shows the screen, with what
/// decides there.
pub async fn all(State(shared): App, uri: Uri) -> Answer {
    let screen = asked(&uri, "screen").ok_or_else(Wrong::missing)?;
    let id = screen.strip_prefix("mine/").ok_or_else(Wrong::missing)?;
    let doc = Doc::new(Kind::Screens, Some(id))?;
    let read = Arc::clone(&shared).files(move |store| {
        let read = store.read(&doc)?;
        let doc: Value = serde_json::from_slice(&read.json).unwrap_or_default();
        let own = countdowns_of(store, &doc);
        Ok((doc, own))
    });
    let (doc, own) = read.await?;
    if doc.is_null() {
        return Err(Wrong::failed());
    }
    let mut displays = shared.logic.rules(&screen).await?;
    for display in &mut displays {
        let id = display["id"].as_str().unwrap_or_default();
        display["connections"] = shared.values.connections.of(id).into();
    }
    let told = value!({
        "rules": with_rule(&doc["rules"], |all| judged(all, &shared.values, own.clone(), when_of::<Rule>)),
        "island": with_rule(&doc["island"]["rules"], |all| judged(all, &shared.values, own.clone(), when_of::<IslandRule>)),
        "displays": displays,
    });
    Ok(json(StatusCode::OK, &told))
}

/// Each of these rules as the file has it, with what is said of it.
fn with_rule(rules: &Value, judge: impl Fn(&[Value]) -> Vec<Value>) -> Vec<Value> {
    let rules = rules.as_array().map_or(&[][..], Vec::as_slice);
    let mut all = judge(rules);
    for (one, rule) in all.iter_mut().zip(rules) {
        one["rule"] = rule.clone();
    }
    all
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
