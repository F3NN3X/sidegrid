//! A copy of a screen, a widget or a theme, with its files, as one of the user's own.
use super::answer::{Answer, Wrong};
use super::{Shared, copy_alerts, editors, files, said};
use crate::displays::Caller;
use crate::log;
use crate::store::{Doc, Kind, Refused, Store};
use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::http::StatusCode;
use serde_json::{Value, json};
use sidegrid_formats::types::{Id, WireMakeCopy};
use sidegrid_formats::{OnPages, copied};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

/// How many px a screen can have on a side, as in screen.schema.json: one that breaks it could be read by nobody.
const SIDE: std::ops::RangeInclusive<i64> = 100..=16384;

pub async fn copy(
    State(shared): State<Arc<Shared>>,
    Extension(caller): Extension<Caller>,
    Path((kind, id)): Path<(String, String)>,
    body: Bytes,
) -> Answer {
    let kind = Kind::named(&kind)?;
    let to = Doc::new(kind, Some(&id))?;
    let asked: WireMakeCopy = said(&body)?;
    let is_editor = matches!(caller, Caller::Editor { .. });
    let has_more = asked.alerts == Some(true) || !asked.connections.is_empty();
    if is_editor && (has_more || !asked.pages.is_empty()) {
        // Alerts and connections are none of another PC.
        return Err(Wrong::only_here());
    }
    if is_editor {
        editors::may_call(asked.title.as_ref().map_or("", |title| title.as_str()))?;
        editors::may_add(&shared, &caller, 0).await?;
    }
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
    let on_page = |(id, own): (&String, &HashMap<String, Id>)| {
        let own = own.iter().map(|(of, own)| (of.clone(), own.to_string()));
        (id.clone(), own.collect())
    };
    let pages: OnPages = asked.pages.iter().map(on_page).collect();
    let copy = Arc::clone(&shared).files(move |store| {
        let only = match kind {
            Kind::Screens if !is_editor => only_ones(store, &chosen, &pages)?,
            _ => BTreeMap::new(),
        };
        let from = asked.from.to_string();
        let alerts = RefCell::new((Vec::new(), Vec::new()));
        let saved = store.copy(&from, &to, &|root, doc| {
            if is_editor {
                editors::may_copy(root, kind, doc)?;
            }
            let unsure = copied(
                root,
                kind.word(),
                (&from, to.id()),
                doc,
                (&chosen, &only),
                &pages,
            );
            if let Some(Value::Array(own)) =
                doc.as_object_mut().and_then(|doc| doc.remove("alerts"))
            {
                alerts.replace((own, unsure));
            }
            if let Some(title) = &asked.title {
                doc["title"] = title.to_string().into();
            }
            if let Some(size) = asked.size.as_ref().filter(|_| kind == Kind::Screens) {
                doc["size"] = json!(size);
            }
            Ok(())
        })?;
        let (alerts, unsure) = alerts.into_inner();
        let added = match asked.alerts == Some(true) && !alerts.is_empty() {
            true => copy_alerts::add(store, alerts, &unsure),
            false => Ok(None),
        };
        Ok((saved, added))
    });
    let (done, added) = copy.await?;
    let say = added.as_ref().ok().cloned().flatten();
    let answer = files::saved_saying(&shared, StatusCode::CREATED, done, say).await?;
    match added {
        Ok(_) => Ok(answer),
        // The screen is there all the same, and whoever asked goes on with it.
        Err(why) => {
            log::say(&format!("the alerts of a screen weren't added: {why:?}"));
            let why = match why {
                Refused::Unusable(why) => why,
                _ => "Make them yourself under Rules.".into(),
            };
            let say = format!("Alerts weren't added. {why}");
            Err(Wrong::new(StatusCode::CONFLICT, "alerts", say))
        }
    }
}

/// The only connection of each kind that has one, by package/kind. What was chosen has to be one of its kind.
fn only_ones(
    store: &Store,
    chosen: &BTreeMap<String, String>,
    pages: &OnPages,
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
    let mut on_pages = pages.values().flatten();
    if !(chosen.iter().all(is_there) && on_pages.all(is_there)) {
        let say = "There is no such connection of this kind.";
        return Err(Refused::Unusable(say.into()));
    }
    let only = all.iter().filter(|(_, ids)| ids.len() == 1);
    let only = only.filter_map(|(of, ids)| Some((of.to_string(), ids.first()?.to_string())));
    Ok(only.collect())
}
