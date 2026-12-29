//! `/api/connections`: what Sidegrid is connected to, for the studio. A key goes in here and never comes out again.
use super::answer::{Answer, Wrong, json};
use super::rust_panel::NOT_KEPT;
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
use sidegrid_sources::accounts::not_revoked;
use sidegrid_sources::{Connection, Secret, infopanel, other_pcs, rust_panel};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::timeout;

type App = State<Arc<Shared>>;

/// How long whoever tries something or searches waits at most.
const PATIENCE: Duration = Duration::from_secs(25);
const LATE: &str = "Request timed out. Check the connection and retry.";
/// When InfoPanel 2 gets another key. The old one can't revoke itself, and who it was made by is forgotten.
const REPLACED: &str = "Saved. The key that Sidegrid had before stays in InfoPanel until it is removed there, in its editor.";
const DONE: &str = "You can close this page and go back to Sidegrid.";

impl From<Not> for Wrong {
    fn from(why: Not) -> Self {
        let no = |status, code, say: &str| Self::new(status, code, say);
        match why {
            Not::Files(why) => why.into(),
            Not::Missing => Self::missing(),
            Not::One => {
                let say = "Already connected. Edit the existing connection.";
                no(StatusCode::CONFLICT, "one", say)
            }
            Not::Most => {
                let say = "Connection limit reached. Remove one before adding another.";
                no(StatusCode::CONFLICT, "most", say)
            }
            Not::Typed(say) => no(StatusCode::UNPROCESSABLE_ENTITY, "typed", &say),
            Not::Service(say) => no(StatusCode::BAD_GATEWAY, "service", &say),
        }
    }
}

/// What was typed. Why it can't be read isn't said: that would have a part of it in it, and it can be a key.
fn typed(body: &[u8]) -> Result<Typed, Wrong> {
    let typed: Typed =
        serde_json::from_slice(body).map_err(|_| Wrong::of(StatusCode::BAD_REQUEST))?;
    // It has a way of its own, where a code is traded for its key.
    match typed.belongs == rust_panel::ID {
        true => Err(Wrong::missing()),
        false => Ok(typed),
    }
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
    // Rust Panel's own form asks for a code, and nobody has its key to type.
    let kinds = kinds.all().filter(|kind| kind.belongs != rust_panel::ID);
    let kinds: Vec<_> = kinds.map(|kind| kind.told()).collect();
    Ok(json(StatusCode::OK, &value!({ "kinds": kinds })))
}

/// What was pasted for InfoPanel 2, without the line breaks that a terminal puts in a long link. None: this is of something else, or
/// nothing was pasted.
fn pasted(typed: &mut Typed) -> Option<Secret> {
    let pasted = typed.secret(infopanel::KEY);
    let pasted = pasted.filter(|_| typed.belongs == infopanel::ID)?;
    let whole: String = pasted.expose().split_whitespace().collect();
    typed.put_secret(infopanel::KEY, Secret::new(&whole));
    Some(Secret::new(whole))
}

/// Saves a new one, or another one in the place of the one with this id, and gives its id and whether another key for InfoPanel was kept
/// before. What is pasted for InfoPanel 2 can do everything there: it is used here for a key that only reads, and only that one is kept.
async fn save(shared: Arc<Shared>, id: Option<String>, mut typed: Typed) -> Saving {
    if typed.belongs == other_pcs::ID {
        return save_pc(shared, id, typed).await;
    }
    let mut made = None;
    let mut is_other_key = false;
    if let Some(pasted) = pasted(&mut typed) {
        let (own, to) = (typed.clone(), id.clone());
        files(Arc::clone(&shared), move |saved| {
            saved.could_save(to.as_deref(), own)
        })
        .await?;
        let new = infopanel::key_of(&pasted).await.map_err(Not::Typed)?;
        let kept = (id.as_deref()).and_then(|id| shared.values.saved.kept(id, infopanel::KEY));
        is_other_key = kept.is_some_and(|kept| kept != new.key);
        typed.put_secret(infopanel::KEY, new.key.clone());
        made = Some(new);
    }
    let saved = files(shared, move |saved| match id {
        Some(id) => saved.change(&id, typed).map(|()| id),
        None => saved.add(typed),
    });
    let why = match saved.await {
        Ok(id) => return Ok((id, is_other_key)),
        Err(why) => why,
    };
    let is_none_left = match made {
        Some(made) => made.take_back().await,
        None => true,
    };
    if is_none_left {
        return Err(why);
    }
    let say = format!("{} {}", why.into_say(), infopanel::LEFT);
    Err(Wrong::new(StatusCode::CONFLICT, "key-left", say))
}

/// The same of Rust Panel on another PC. What is typed as its secret is the code that it shows there, which is good once: it is traded for
/// a key, and only that is kept. As with the main source, nothing is spent on what can't be saved, and a key goes to its address alone.
async fn save_pc(shared: Arc<Shared>, id: Option<String>, mut typed: Typed) -> Saving {
    let is_lost = typed.has_emptied(rust_panel::KEY);
    let code = typed.take_secret(rust_panel::KEY);
    typed.by_http();
    let (own, to) = (typed.clone(), id.clone());
    files(Arc::clone(&shared), move |saved| {
        saved.could_save(to.as_deref(), own)
    })
    .await?;
    let address = typed.address().to_string();
    let saved = &shared.values.saved;
    let kept = id.as_deref().filter(|_| !is_lost);
    let kept = kept.and_then(|id| saved.kept_at(id, rust_panel::KEY, &address));
    let mut is_new = false;
    // Another name for one that is there needs nobody on the other PC.
    if code.is_some() || kept.is_none() {
        let own = kept.flatten();
        // It let this PC in already, as the main source.
        let of_main = own
            .is_none()
            .then(|| saved.panel_at(&address)?.key)
            .flatten();
        let kept = own.as_ref().or(of_main.as_ref());
        let new = other_pcs::key_of(&address, code.as_ref(), kept).await;
        let new = new.map_err(|why| {
            let code = if why.pairs { "pair" } else { "typed" };
            Wrong::new(StatusCode::UNPROCESSABLE_ENTITY, code, why.say)
        })?;
        is_new = new.is_some();
        match new.or(of_main) {
            Some(key) => typed.put_secret(rust_panel::KEY, key),
            // There it needs none, so the one of the address before isn't asked for again.
            None if id.is_some() && own.is_none() => {
                typed.put_secret(rust_panel::KEY, Secret::new(""));
            }
            None => {}
        }
    }
    let done = files(shared, move |saved| match id {
        Some(id) => saved.change(&id, typed).map(|()| id),
        None => saved.add(typed),
    });
    let id = done.await.map_err(|why| match is_new {
        true => Wrong::new(StatusCode::CONFLICT, "key-left", NOT_KEPT),
        false => why,
    })?;
    Ok((id, false))
}

type Saving = Result<(String, bool), Wrong>;

/// Goes on when whoever asked is gone: a key that was made has to be saved or taken back.
async fn saving(shared: Arc<Shared>, id: Option<String>, typed: Typed) -> Saving {
    let done = tokio::spawn(save(shared, id, typed)).await;
    done.map_err(|_| Wrong::failed())?
}

pub async fn add(State(shared): App, body: Bytes) -> Answer {
    let (id, _) = saving(shared, None, typed(&body)?).await?;
    Ok(json(StatusCode::CREATED, &WireAddedConnection { id }))
}

pub async fn change(State(shared): App, Path(id): Path<String>, body: Bytes) -> Answer {
    let (_, is_other_key) = saving(shared, Some(id), typed(&body)?).await?;
    if !is_other_key {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let say = REPLACED.to_string();
    Ok(json(StatusCode::OK, &WireRemovedConnection { say }))
}

pub async fn remove(State(shared): App, Path(id): Path<String>) -> Answer {
    let source = shared.values.saved.source_of(&id).unwrap_or_default();
    let has_key = shared.values.saved.kept(&id, rust_panel::KEY).is_some();
    let is_of_main = shared.values.saved.has_panel_key_of(&id);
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
    if source == other_pcs::ID && has_key {
        let say = if is_of_main {
            other_pcs::STILL
        } else {
            other_pcs::LEFT
        };
        let say = say.to_string();
        return Ok(json(StatusCode::OK, &WireRemovedConnection { say }));
    }
    // Only the session of InfoPanel 2 revokes a key, and that is forgotten.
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
    let to_do = saved
        .sign_in(&id, shared.here.port(), super::display::has_twitch(&shared))
        .await?;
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
        Some(Err(why)) => (StatusCode::BAD_REQUEST, "Sign-in failed", why),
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
    let mut typed = typed(&body)?;
    pasted(&mut typed);
    let is_pc = typed.belongs == other_pcs::ID;
    let code = is_pc.then(|| typed.take_secret(rust_panel::KEY)).flatten();
    let saved = typed.id.clone();
    if is_pc {
        typed.by_http();
        // With the key that saving it would go on with. None: it is asked without one, and says whether it wants a code.
        let (all, address) = (&shared.values.saved, typed.address());
        let kept = saved.as_deref();
        let kept = kept.and_then(|id| all.kept_at(id, rust_panel::KEY, address)?);
        let kept = kept.or_else(|| all.panel_at(address)?.key);
        let none = || Secret::new("");
        typed.put_secret(rust_panel::KEY, kept.unwrap_or_else(none));
    }
    let own = Arc::clone(&shared);
    let (source, connection) = files(own, move |saved| saved.typed(typed)).await?;
    if source.contains('/') {
        return attempt_plugin(&shared, source, connection, saved).await;
    }
    let done = timeout(PATIENCE, async {
        if is_pc {
            return other_pcs::attempt(&connection, code.is_some()).await;
        }
        let done = sidegrid_sources::attempt(&source, &connection).await;
        done.map(|()| "Connection successful.".into())
    });
    let done = done.await.unwrap_or_else(|_| Err(LATE.into()));
    let ok = done.is_ok();
    let say = done.unwrap_or_else(|why| why);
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
    let mut told = value!({ "ok": true, "say": "Connection successful." });
    match done.await.map_err(|_| Wrong::failed())? {
        Ok(None) => {}
        Ok(Some(name)) => told["say"] = format!("Connected to {name}.").into(),
        Err((say, shows)) => {
            told = value!({ "ok": false, "say": say });
            if let Some(shows) = shows {
                told["certificate"] = shows.into();
            }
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
