//! A copy of a screen, a widget or a theme, with its files, as one of the user's own.
use super::answer::Answer;
use super::{Shared, files, said};
use crate::store::{Doc, Kind, Refused, Store};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde_json::{Value, json};
use sidegrid_formats::copied;
use sidegrid_formats::types::WireMakeCopy;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// How many px a screen can have on a side, as in screen.schema.json: one that breaks it could be read by nobody.
const SIDE: std::ops::RangeInclusive<i64> = 100..=16384;

pub async fn copy(
    State(shared): State<Arc<Shared>>,
    Path((kind, id)): Path<(String, String)>,
    body: Bytes,
) -> Answer {
    let kind = Kind::named(&kind)?;
    let to = Doc::new(kind, Some(&id))?;
    let asked: WireMakeCopy = said(&body)?;
    let fits = |px: i64| SIDE.contains(&px);
    if asked
        .size
        .as_ref()
        .is_some_and(|size| !fits(size.width) || !fits(size.height))
    {
        let say = "A screen is 100 to 16384 px wide and high.";
        return Err(Refused::Unusable(say.into()).into());
    }
    let chosen = asked.connections.iter();
    let chosen: BTreeMap<_, _> = chosen
        .map(|(of, own)| (of.clone(), own.to_string()))
        .collect();
    let copy = Arc::clone(&shared).files(move |store| {
        let only = match kind {
            Kind::Screens => only_ones(store, &chosen)?,
            _ => BTreeMap::new(),
        };
        let from = asked.from.to_string();
        store.copy(&from, &to, &|root, doc| {
            copied(root, kind.word(), (&from, to.id()), doc, (&chosen, &only));
            if let Some(title) = &asked.title {
                doc["title"] = title.to_string().into();
            }
            if let Some(size) = asked.size.as_ref().filter(|_| kind == Kind::Screens) {
                doc["size"] = json!(size);
            }
        })
    });
    let done = copy.await?;
    files::saved(&shared, StatusCode::CREATED, done).await
}

/// The only connection of each kind that has one, by package/kind. What was chosen has to be one of its kind.
fn only_ones(
    store: &Store,
    chosen: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, Refused> {
    let found = store.read(&Doc::new(Kind::Connections, None)?);
    // What can't be read now is no reason to have no screen.
    let found: Value = found
        .ok()
        .and_then(|found| serde_json::from_slice(&found.json).ok())
        .unwrap_or_default();
    let mut all: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for own in found["connections"].as_array().into_iter().flatten() {
        if let (Some(of), Some(id)) = (own["for"].as_str(), own["id"].as_str()) {
            all.entry(of).or_default().insert(id);
        }
    }
    let is_there = |(of, own): (&String, &String)| {
        let own_ones = all.get(of.as_str());
        own_ones.is_some_and(|ids| ids.contains(own.as_str()))
    };
    if !chosen.iter().all(is_there) {
        let say = "There is no such connection of this kind.";
        return Err(Refused::Unusable(say.into()));
    }
    let only = all.iter().filter(|(_, ids)| ids.len() == 1);
    let only = only.filter_map(|(of, ids)| Some((of.to_string(), ids.first()?.to_string())));
    Ok(only.collect())
}
