//! `/api/pair`: a new display or remote asks for a code and waits for its key. `/api/displays` and `/api/remotes`: the studio lets it
//! in, and sends it away.
use super::answer::{Answer, Wrong, json};
use super::table::given;
use super::{Shared, said};
use crate::displays::pairing::{Fetched, Given, LASTS, Refused};
use crate::displays::{Displays, NotAway, NotIn, Place, Remote};
use axum::body::Bytes;
use axum::extract::{ConnectInfo, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use serde_json::json as value;
use sidegrid_formats::types::{WireLetIn, WireNewKey, WirePairing, WireRemoteReads};
use std::net::SocketAddr;
use std::sync::Arc;

type App = State<Arc<Shared>>;

impl From<NotIn> for Wrong {
    fn from(why: NotIn) -> Self {
        use StatusCode as Is;
        let (status, code, say) = match why {
            NotIn::Files(why) => return why.into(),
            NotIn::Missing => return Self::missing(),
            NotIn::NoWindow => (
                Is::CONFLICT,
                "no-window",
                "This display is no window on a monitor.",
            ),
            NotIn::NoEditors => (
                Is::CONFLICT,
                "edit-off",
                "Switch on \"Other PCs may edit\" first, in Settings under Network.",
            ),
            NotIn::Pairing(Refused::Failed) => return Self::failed(),
            NotIn::Most => (
                Is::CONFLICT,
                "most",
                "There are as many remotes as there can be.",
            ),
            NotIn::Pairing(Refused::Full) => (
                Is::TOO_MANY_REQUESTS,
                "full",
                "Too many wait to be paired. Try again in a few minutes.",
            ),
            NotIn::Pairing(Refused::Code) => (
                Is::NOT_FOUND,
                "code",
                "Nothing shows this code, or it is too old. Look at the display again.",
            ),
            NotIn::Pairing(Refused::Paused) => (
                Is::TOO_MANY_REQUESTS,
                "wait",
                "Too many codes were wrong. Try again in a minute.",
            ),
        };
        Self::new(status, code, say)
    }
}

/// Gives a code to show, and what to wait with.
pub async fn ask(State(shared): App, ConnectInfo(from): ConnectInfo<SocketAddr>) -> Answer {
    let (code, secret) = shared.displays.wait(from.ip()).map_err(NotIn::Pairing)?;
    let seconds = LASTS.as_secs();
    let pair = value!({ "code": code, "secret": secret, "seconds": seconds, "pc": shared.here.pc });
    Ok(json(StatusCode::CREATED, &pair))
}

/// The key, once, for whoever waits with this. Until then, that it has to wait.
pub async fn fetch(State(shared): App, headers: HeaderMap) -> Answer {
    match shared.displays.fetch(given(&headers).unwrap_or_default()) {
        Fetched::Waiting => Ok(json(StatusCode::ACCEPTED, &value!({}))),
        Fetched::Given(Given { kind, id, key }) => {
            let paired = value!({ "as": kind, "id": id, "key": key });
            Ok(json(StatusCode::OK, &paired))
        }
        Fetched::Ended => {
            let say = "This code is no good any more. Ask for another one.";
            Err(Wrong::new(StatusCode::NOT_FOUND, "ended", say))
        }
    }
}

/// Runs something that writes the displays or the remotes where it holds up no other request.
async fn write<T: Send + 'static, E: Into<Wrong> + Send + 'static>(
    shared: &Arc<Shared>,
    work: impl FnOnce(&Shared) -> Result<T, E> + Send + 'static,
) -> Result<T, Wrong> {
    let own = Arc::clone(shared);
    let done = tokio::task::spawn_blocking(move || work(&own)).await;
    let done = done.map_err(|_| Wrong::failed())?.map_err(Into::into)?;
    shared.tell().await?;
    Ok(done)
}

fn title(pairing: &WirePairing, usual: &str) -> String {
    let title = pairing.title.as_ref().map(|t| t.to_string());
    title.unwrap_or_else(|| usual.to_string())
}

pub async fn display(State(shared): App, body: Bytes) -> Answer {
    let pairing: WirePairing = said(&body)?;
    let pair = move |shared: &Shared| {
        let id = pairing.display.as_ref().map(|id| id.to_string());
        let screen = pairing.screen.as_ref().map(|s| s.to_string());
        let title = title(&pairing, "Display");
        let displays = &shared.displays;
        displays.pair_display(&pairing.code, id.as_deref(), &title, screen.as_deref())
    };
    let id = write(&shared, pair).await?;
    Ok(json(StatusCode::CREATED, &WireLetIn { id }))
}

/// Another key for a display on this PC, without a code. The answer is the only place where it is ever said.
async fn new_key(shared: &Arc<Shared>, id: String, place: Place) -> Answer {
    let key = write(shared, move |shared| shared.displays.new_key(&id, place)).await?;
    Ok(json(StatusCode::CREATED, &WireNewKey { key }))
}

/// For the app's own window, each time it opens one. None opens without it, so there is none while Rust Panel is taking the display over.
pub async fn window(State(shared): App, Path(id): Path<String>) -> Answer {
    if shared.shown.is_away(&id) {
        let say = "Rust Panel is taking this display over.";
        return Err(Wrong::new(StatusCode::CONFLICT, "away", say));
    }
    new_key(&shared, id, Place::Window).await
}

/// For an address that the user copies into another program.
pub async fn address(State(shared): App, Path(id): Path<String>) -> Answer {
    new_key(&shared, id, Place::Address).await
}

pub async fn remote(State(shared): App, body: Bytes) -> Answer {
    let pairing: WirePairing = said(&body)?;
    let pair = move |shared: &Shared| {
        let title = title(&pairing, "Remote");
        let reads = pairing.reads == Some(true);
        shared.displays.pair_remote(&pairing.code, &title, reads)
    };
    let id = write(&shared, pair).await?;
    Ok(json(StatusCode::CREATED, &WireLetIn { id }))
}

/// Another PC, which may edit from then on.
pub async fn editor(State(shared): App, body: Bytes) -> Answer {
    let pairing: WirePairing = said(&body)?;
    let pair = move |shared: &Shared| {
        let title = title(&pairing, "PC");
        shared.displays.pair_editor(&pairing.code, &title)
    };
    let id = write(&shared, pair).await?;
    Ok(json(StatusCode::CREATED, &WireLetIn { id }))
}

pub async fn remotes(State(shared): App) -> Answer {
    let connections = &shared.values.connections;
    let one = |r: Remote| {
        let is_connected = connections.has_remote(&r.id);
        let mut told = value!({ "id": r.id, "title": r.title, "since": r.since, "connected": is_connected, "reads": r.reads, "edits": r.edits });
        if let Some(port) = r.left {
            told["left"] = port.into();
        }
        told
    };
    let remotes: Vec<_> = shared.displays.remotes().into_iter().map(one).collect();
    Ok(json(StatusCode::OK, &value!({ "remotes": remotes })))
}

/// Has a remote read values, or not any more.
pub async fn let_read(State(shared): App, Path(id): Path<String>, body: Bytes) -> Answer {
    let WireRemoteReads { reads } = said(&body)?;
    let own = Arc::clone(&shared);
    let done = tokio::task::spawn_blocking(move || own.displays.let_read(&id, reads)).await;
    match done.map_err(|_| Wrong::failed())? {
        Ok(()) => Ok(StatusCode::NO_CONTENT.into_response()),
        Err(NotAway::Missing) => Err(Wrong::missing()),
        Err(NotAway::NotWritten(why)) => {
            crate::log::say(&format!(
                "what a remote may read isn't in the file: {why:?}"
            ));
            let say = if reads {
                "The file of the remotes could not be written, so it still reads no values."
            } else {
                "It reads no values now, but the file of the remotes could not be written. If that stays so, it reads them again when Sidegrid starts again."
            };
            let status = StatusCode::INTERNAL_SERVER_ERROR;
            Err(Wrong::new(status, "not-written", say))
        }
    }
}

/// Sends one away. The displays are told also when its file could not be written: it is gone all the same.
async fn away(
    shared: &Arc<Shared>,
    send: impl FnOnce(&Displays) -> Result<(), NotAway> + Send + 'static,
) -> Answer {
    let own = Arc::clone(shared);
    let done = tokio::task::spawn_blocking(move || send(&own.displays)).await;
    let done = done.map_err(|_| Wrong::failed())?;
    let told = shared.tell().await;
    match done {
        Ok(()) => told.map(|()| StatusCode::NO_CONTENT.into_response()),
        Err(NotAway::Missing) => Err(Wrong::missing()),
        Err(NotAway::NotWritten(why)) => {
            crate::log::say(&format!("who was sent away is still in the file: {why:?}"));
            let say = "It is sent away, but the file with its key could not be written. If that stays so, it is back when Sidegrid starts again.";
            let status = StatusCode::INTERNAL_SERVER_ERROR;
            Err(Wrong::new(status, "not-written", say))
        }
    }
}

pub async fn send_away(State(shared): App, Path(id): Path<String>) -> Answer {
    away(&shared, move |displays| displays.send_away(&id)).await
}

pub async fn send_remote_away(State(shared): App, Path(id): Path<String>) -> Answer {
    away(&shared, move |displays| displays.send_remote_away(&id)).await
}
