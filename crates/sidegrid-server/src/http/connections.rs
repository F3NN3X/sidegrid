//! `/api/connections`: what Sidegrid is connected to, for the studio. A key goes in here and never comes out again.
use super::answer::{Answer, Wrong, json};
use super::table::is_this_pc;
use super::{Shared, asked, said};
use crate::connections::{DONE as PAGE, Not, Saved, Typed};
use axum::body::Bytes;
use axum::extract::{ConnectInfo, Path, State};
use axum::http::{StatusCode, Uri, header};
use axum::response::{Html, IntoResponse};
use serde_json::{Value, json as value};
use sidegrid_formats::types::{
    WireAddedConnection, WireConnectionOff, WirePlace, WirePlaces, WireRemovedConnection,
};
use sidegrid_sources::Connection;
use sidegrid_sources::accounts::not_revoked;
use sidegrid_sources::infopanel;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::timeout;

type App = State<Arc<Shared>>;

/// How long whoever tries something or searches waits at most.
const PATIENCE: Duration = Duration::from_secs(25);
const LATE: &str = "It didn't answer in time.";
const DONE: &str = "You can close this page and go back to Sidegrid.";

impl From<Not> for Wrong {
    fn from(why: Not) -> Self {
        let no = |status, code, say: &str| Self::new(status, code, say);
        match why {
            Not::Files(why) => why.into(),
            Not::Missing => Self::missing(),
            Not::One => {
                let say = "This is connected already. Change that one.";
                no(StatusCode::CONFLICT, "one", say)
            }
            Not::Most => {
                let say = "There are as many connections as there can be.";
                no(StatusCode::CONFLICT, "most", say)
            }
            Not::Typed(say) => no(StatusCode::UNPROCESSABLE_ENTITY, "typed", &say),
            Not::Service(say) => no(StatusCode::BAD_GATEWAY, "service", &say),
        }
    }
}

/// What was typed. Why it can't be read isn't said: that would have a part of it in it, and it can be a key.
fn typed(body: &[u8]) -> Result<Typed, Wrong> {
    serde_json::from_slice(body).map_err(|_| Wrong::of(StatusCode::BAD_REQUEST))
}

/// Runs something that reads or writes the files where it holds up no other request.
pub(super) async fn files<T: Send + 'static>(
    shared: Arc<Shared>,
    work: impl FnOnce(&Saved) -> Result<T, Not> + Send + 'static,
) -> Result<T, Wrong> {
    let done = tokio::task::spawn_blocking(move || work(&shared.values.saved)).await;
    done.map_err(|_| Wrong::failed())?.map_err(Wrong::from)
}

pub async fn all(State(shared): App) -> Answer {
    let states = shared.values.states();
    let state = |source: &str| {
        let own = states.iter().find(|(id, _)| **id == *source);
        own.map(|(_, state)| state.clone())
    };
    Ok(json(StatusCode::OK, &shared.values.saved.told(state)))
}

pub async fn kinds(State(shared): App) -> Answer {
    let kinds = shared.values.saved.kinds();
    let kinds: Vec<_> = kinds.all().map(|kind| kind.told()).collect();
    Ok(json(StatusCode::OK, &value!({ "kinds": kinds })))
}

/// What is pasted for InfoPanel 2 can do everything there. It is used here for a key that only reads, and only that one is kept.
async fn lesser(mut typed: Typed) -> Result<Typed, Wrong> {
    let pasted = typed.secret(infopanel::KEY);
    let Some(pasted) = pasted.filter(|_| typed.belongs == infopanel::ID) else {
        return Ok(typed);
    };
    let key = timeout(PATIENCE, infopanel::key_of(pasted)).await;
    let key = key.unwrap_or_else(|_| Err(LATE.into()));
    typed.put_secret(infopanel::KEY, key.map_err(Not::Typed)?);
    Ok(typed)
}

pub async fn add(State(shared): App, body: Bytes) -> Answer {
    let typed = typed(&body)?;
    if typed.belongs == infopanel::ID && shared.values.saved.has(infopanel::ID) {
        return Err(Not::One.into());
    }
    let typed = lesser(typed).await?;
    let id = files(shared, move |saved| saved.add(typed)).await?;
    Ok(json(StatusCode::CREATED, &WireAddedConnection { id }))
}

pub async fn change(State(shared): App, Path(id): Path<String>, body: Bytes) -> Answer {
    let typed = lesser(typed(&body)?).await?;
    files(shared, move |saved| saved.change(&id, typed)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub async fn remove(State(shared): App, Path(id): Path<String>) -> Answer {
    let source = shared.values.saved.source_of(&id).unwrap_or_default();
    let values = Arc::clone(&shared.values);
    let (plugins, belongs) = (Arc::clone(&shared.plugins), source.clone());
    let done = tokio::task::spawn_blocking(move || {
        let done = values.disconnect(&id);
        // Also when something else of it couldn't be taken away.
        if belongs.contains('/') && values.saved.source_of(&id).is_none() {
            plugins.forget(&belongs, &id);
        }
        done
    });
    let done = done.await;
    // It is gone here. Whether it is at the service takes a moment more, and that goes on when nobody waits for it.
    let is_over = match done.map_err(|_| Wrong::failed())?? {
        Some(leaving) => leaving.await.unwrap_or(false),
        None => true,
    };
    // The key of InfoPanel 2 only reads, so it can't revoke itself.
    if is_over && source != infopanel::ID {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let say = not_revoked(&source).to_string();
    Ok(json(StatusCode::OK, &WireRemovedConnection { say }))
}

pub async fn off(State(shared): App, Path(id): Path<String>, body: Bytes) -> Answer {
    let WireConnectionOff { off } = said(&body)?;
    files(shared, move |saved| saved.turn_off(&id, off)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// Starts signing in to what this connects to, and says what the user has to do on the service's page.
pub async fn sign_in(State(shared): App, Path(id): Path<String>) -> Answer {
    let saved = Arc::clone(&shared.values.saved);
    let to_do = saved.sign_in(&id, shared.here.port()).await?;
    Ok(json(StatusCode::OK, &to_do))
}

/// What there is to do for one that is on.
pub async fn to_do(State(shared): App, Path(id): Path<String>) -> Answer {
    Ok(json(StatusCode::OK, &shared.values.saved.to_do(&id)?))
}

/// The browser comes back from a service's page. Anybody can open this address, so it does nothing but for the answer that is waited
/// for. Then it is sent on, so that what came with it isn't in its history.
pub async fn back(
    State(shared): App,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    uri: Uri,
) -> Answer {
    if !is_this_pc(from.ip()) {
        return Err(Wrong::missing());
    }
    let query = uri.query().unwrap_or_default().as_bytes();
    let answer = url::form_urlencoded::parse(query).into_owned().collect();
    let saved = Arc::clone(&shared.values.saved);
    let done = Arc::clone(&saved).came_back(answer).await;
    saved.tell_browser(done);
    Ok((StatusCode::SEE_OTHER, [(header::LOCATION, PAGE)]).into_response())
}

/// How it went. The page says nothing of the account.
pub async fn done(State(shared): App, ConnectInfo(from): ConnectInfo<SocketAddr>) -> Answer {
    if !is_this_pc(from.ip()) {
        return Err(Wrong::missing());
    }
    let (status, title, say) = match shared.values.saved.told_browser() {
        None => (StatusCode::OK, "Sidegrid", DONE.to_string()),
        Some(Ok(())) => (StatusCode::OK, "You are signed in", DONE.to_string()),
        Some(Err(why)) => (StatusCode::BAD_REQUEST, "The sign-in didn't work", why),
    };
    // Each of these is a sentence of our own: nothing of what came is in it.
    let page = format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><meta name=\"color-scheme\" content=\"light dark\">\
         <title>Sidegrid</title><body style=\"font:16px system-ui;margin:15vh auto;max-width:28rem;padding:0 1rem\">\
         <h1 style=\"font-size:1.4rem\">{title}</h1><p>{say}</p></body></html>"
    );
    Ok((status, Html(page)).into_response())
}

/// Asks once with what was typed, and saves nothing.
pub async fn attempt(State(shared): App, body: Bytes) -> Answer {
    let typed = typed(&body)?;
    let saved = typed.id.clone();
    let own = Arc::clone(&shared);
    let (source, connection) = files(own, move |saved| saved.typed(typed)).await?;
    if source.contains('/') {
        return attempt_plugin(&shared, source, connection, saved).await;
    }
    let done = timeout(PATIENCE, sidegrid_sources::attempt(&source, &connection)).await;
    let done = done.unwrap_or_else(|_| Err(LATE.into()));
    let ok = done.is_ok();
    let say = done.err().unwrap_or_else(|| "It works.".into());
    Ok(json(StatusCode::OK, &value!({ "ok": ok, "say": say })))
}

async fn attempt_plugin(
    shared: &Arc<Shared>,
    belongs: String,
    connection: Connection,
    saved: Option<String>,
) -> Answer {
    let plugins = Arc::clone(&shared.plugins);
    let done = tokio::task::spawn_blocking(move || {
        plugins.attempt(&belongs, connection, saved.as_deref())
    });
    let mut told = value!({ "ok": true, "say": "It works." });
    if let Err((say, shows)) = done.await.map_err(|_| Wrong::failed())? {
        told = value!({ "ok": false, "say": say });
        if let Some(shows) = shows {
            told["certificate"] = shows.into();
        }
    }
    Ok(json(StatusCode::OK, &told))
}

/// The places with a name. It goes out only here, when somebody searches.
pub async fn places(uri: Uri) -> Answer {
    let name = asked(&uri, "name").unwrap_or_default();
    let found = timeout(PATIENCE, sidegrid_sources::find_places(&name, "en")).await;
    let found = found.unwrap_or_else(|_| Err(LATE.into()));
    let found = found.map_err(|why| Wrong::new(StatusCode::BAD_GATEWAY, "places", why))?;
    let read = |mut place: Value| {
        // Not every place has a region.
        place.as_object_mut()?.retain(|_, part| !part.is_null());
        serde_json::from_value::<WirePlace>(place).ok()
    };
    let places = found.into_iter().filter_map(read).collect();
    Ok(json(StatusCode::OK, &WirePlaces { places }))
}
