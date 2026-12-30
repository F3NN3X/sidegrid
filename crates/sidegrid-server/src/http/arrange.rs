//! `/api/monitors/kept`: the arrangements of the monitors that the user remembered, and putting one back. `/api/monitors/question`: what the app
//! asks on the monitors after that.
use super::answer::{Answer, Wrong, json};
use super::{Shared, said};
use crate::arrange::kept::{self, Kept, MOST};
use crate::arrange::{Found, is_same};
use crate::clock;
use crate::wallpaper::is_on;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{StatusCode, Uri};
use axum::response::IntoResponse;
use serde_json::{Value, json as value};
use sidegrid_formats::types::{WireKeepMonitors, WireMonitorsAnswer};
use std::sync::Arc;
use std::time::Duration;

type App = State<Arc<Shared>>;

/// How long the app waits for a question before it asks again.
const WAITS: Duration = Duration::from_secs(20);

fn no(code: &'static str, say: impl Into<String>) -> Wrong {
    Wrong::new(StatusCode::CONFLICT, code, say)
}

fn missing() -> Wrong {
    let say = "This arrangement was deleted.";
    Wrong::new(StatusCode::NOT_FOUND, "missing", say)
}

fn told(own: &Kept, found: Option<&Found>) -> Value {
    let one = |one: &crate::arrange::One| {
        let (width, height) = one.stands();
        value!({ "title": one.title, "x": one.x, "y": one.y, "width": width, "height": height })
    };
    let monitors: Vec<_> = own.monitors.iter().map(one).collect();
    let is_now = found.is_some_and(|found| is_same(&found.on, &own.monitors));
    let away = found.map(|found| found.away(&own.monitors));
    let away: Vec<_> = away.unwrap_or_default();
    let away: Vec<_> = away.iter().map(|one| one.called()).collect();
    value!({ "id": own.id, "title": own.title, "now": is_now, "missing": away, "monitors": monitors })
}

pub async fn all(State(shared): App) -> Answer {
    let found = shared.arranging.find().await;
    let kept = shared.files(kept::all).await?;
    let all = kept.iter().map(|own| told(own, found.as_ref().ok()));
    let mut all = value!({ "kept": all.collect::<Vec<_>>() });
    if let Err(why) = found {
        all["say"] = why.into();
    }
    Ok(json(StatusCode::OK, &all))
}

/// Remembers how the monitors are now.
pub async fn keep(State(shared): App, body: Bytes) -> Answer {
    let WireKeepMonitors { title } = said(&body)?;
    let title = title.trim().to_string();
    if title.is_empty() {
        return Err(no("title", "Give it a name first."));
    }
    let found = shared.arranging.find().await;
    let found = found.map_err(|why| no("unknown", why))?;
    if found.is_remote {
        let say = "Remote Desktop has the screen of this PC, so its own monitors can't be remembered now.";
        return Err(no("remote", say));
    }
    let _turn = shared.arranging.files.lock().await;
    let mut all = Arc::clone(&shared).files(kept::all).await?;
    if all.len() >= MOST {
        return Err(no("full", "Delete an arrangement first. There are 50."));
    }
    if all.iter().any(|own| own.title.eq_ignore_ascii_case(&title)) {
        return Err(no("taken", "Another arrangement has this name."));
    }
    // One that is deleted leaves its id behind in the scenes, so none comes twice.
    let mut number = clock::now();
    while all.iter().any(|own| own.id == format!("m{number}")) {
        number += 1;
    }
    all.push(Kept {
        id: format!("m{number}"),
        title,
        monitors: found.on,
    });
    let own = all.last().map(|own| told(own, None));
    Arc::clone(&shared)
        .files(move |store| kept::write(store, &all))
        .await?;
    Ok(json(StatusCode::CREATED, &own.unwrap_or_default()))
}

pub async fn forget(State(shared): App, Path(id): Path<String>) -> Answer {
    let _turn = shared.arranging.files.lock().await;
    let mut all = Arc::clone(&shared).files(kept::all).await?;
    let many = all.len();
    all.retain(|own| own.id != id);
    if all.len() == many {
        return Err(missing());
    }
    Arc::clone(&shared)
        .files(move |store| kept::write(store, &all))
        .await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// Puts one back. It answers once somebody has said whether it is to stay, or nobody did.
pub async fn show(State(shared): App, Path(id): Path<String>) -> Answer {
    if !is_on(&shared.values) {
        return Err(Wrong::new(StatusCode::FORBIDDEN, "off", OFF));
    }
    let own = one(&shared, &id).await?;
    let stop = shared.stop.clone();
    let went = shared
        .arranging
        .arrange(own.monitors, async move { stop.wait().await });
    went.await
        .map_err(|why| no("not-kept", why.named.unwrap_or(why.say)))?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub(super) const OFF: &str =
    "Turn on Let scenes change monitors and wallpaper in Settings › Safety.";

/// The one with this id, as it is remembered now.
pub(super) async fn one(shared: &Arc<Shared>, id: &str) -> Result<Kept, Wrong> {
    let all = Arc::clone(shared).files(kept::all).await?;
    all.into_iter().find(|own| own.id == id).ok_or_else(missing)
}

/// Only for the app: whoever waits here is taken for somebody who can show a question.
pub async fn question(State(shared): App, uri: Uri) -> Answer {
    let known = uri.query().and_then(|query| query.strip_prefix("known="));
    let known = known.and_then(|id| id.parse().ok()).unwrap_or(0);
    let question = tokio::select! {
        question = shared.arranging.question(known, WAITS) => question,
        () = shared.stop.wait() => None,
    };
    let question = question.map(|own| value!({ "id": own.id, "seconds": own.left }));
    let told = question.map_or_else(|| value!({}), |own| value!({ "question": own }));
    Ok(json(StatusCode::OK, &told))
}

pub async fn answer(State(shared): App, body: Bytes) -> Answer {
    let WireMonitorsAnswer { id, keep } = said(&body)?;
    match keep {
        Some(keeps) => shared.arranging.answer(id.into(), keeps),
        None => shared.arranging.is_shown(id.into()),
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}
