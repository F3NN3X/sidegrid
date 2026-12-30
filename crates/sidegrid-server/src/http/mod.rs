//! The routes: who is let in, what each one does, and what every answer carries.
mod agents;
mod alerts;
pub mod answer;
pub(crate) mod arrange;
mod backups;
mod connections;
mod control;
mod control_values;
mod copies;
mod copy;
mod copy_alerts;
mod decks;
mod display;
mod displays;
mod drafts;
mod editors;
mod export;
mod files;
mod first_start;
mod fonts;
mod frames;
pub mod guard;
mod headers;
mod history;
mod library;
pub mod limits;
mod live;
mod logs;
mod market;
mod monitors;
mod network;
mod outside_picture;
pub mod own;
mod packages;
mod pages;
mod pair;
mod panel;
mod parts;
mod patient;
mod places;
mod plugin_picture;
mod programs;
mod report;
mod reset;
mod rounds;
mod rules;
mod rust_panel;
pub mod scenes;
mod search;
mod secure;
mod send;
mod sensors;
mod setup;
mod several;
mod shown_by;
mod shown_twice;
mod sites;
mod starts;
mod status;
pub mod table;
mod ticket;
mod uses;
mod values;
mod web_page;

use crate::agents::Agents;
use crate::app::App;
use crate::arrange::Arranging;
use crate::displays::before::Before;
use crate::displays::may::May;
use crate::displays::{Caller, Displays};
use crate::history::History;
use crate::listen::Way;
use crate::logic::Logic;
use crate::market::Shop;
use crate::outside::Outside;
use crate::packages::Packages;
use crate::pc::rust_panel::RustPanel;
use crate::plugins::Plugins;
use crate::programs::Programs;
use crate::secure::Secure;
use crate::shown::Shown;
use crate::stop::Stop;
use crate::store::{Refused, Store};
use crate::themes::Themes;
use crate::values::Values;
use crate::wallpaper::Wallpaper;
use answer::Wrong;
pub use answer::words;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderName, HeaderValue, StatusCode, Uri, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use limits::Bodies;
pub use network::{Here, usable_port};
pub use panel::Panels;
pub use patient::Writing;
pub use rounds::serve;
use scenes::Scenes;
use secure::IsSecure;
use serde::de::DeserializeOwned;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
pub use ticket::Tickets;
use tokio::task::AbortHandle;

/// So many times it is asked again whether the displays were told of something that was saved.
const AGAIN: u32 = 30;
const SITE: HeaderName = HeaderName::from_static("sec-fetch-site");

/// What every route can reach.
pub struct Shared {
    pub store: Arc<Store>,
    pub here: Here,
    pub secure: Arc<Secure>,
    pub started: String,
    pub app: Arc<App>,
    pub stop: Stop,
    pub bodies: Bodies,
    pub values: Arc<Values>,
    pub history: Arc<History>,
    pub displays: Arc<Displays>,
    pub before: Arc<Before>,
    pub logic: Arc<Logic>,
    pub market: Shop,
    pub packages: Arc<Packages>,
    pub plugins: Arc<Plugins>,
    pub agents: Arc<Agents>,
    pub programs: Arc<Programs>,
    pub scenes: Arc<Scenes>,
    pub wallpaper: Arc<Wallpaper>,
    pub arranging: Arc<Arranging>,
    pub themes: Arc<Themes>,
    pub outside: Outside,
    pub tickets: Tickets,
    pub panels: Arc<Panels>,
    pub rust_panel: RustPanel,
    pub shown: Arc<Shown>,
}

impl Shared {
    /// Runs something that reads or writes files where it holds up no other request.
    async fn files<T: Send + 'static>(
        self: Arc<Self>,
        work: impl FnOnce(&Store) -> Result<T, Refused> + Send + 'static,
    ) -> Result<T, Wrong> {
        let done = tokio::task::spawn_blocking(move || work(&self.store)).await;
        done.map_err(|_| Wrong::failed())?.map_err(Wrong::from)
    }
}

impl Shared {
    /// Has the displays told of something that was saved.
    pub async fn tell(&self) -> Result<(), Wrong> {
        // Now, and again when what the displays may do has been read anew: one can have been touched in between.
        self.before.forget();
        // Whoever may not edit any more is out before anything else.
        let (values, displays) = (Arc::clone(&self.values), Arc::clone(&self.displays));
        let (store, scenes) = (Arc::clone(&self.store), Arc::clone(&self.scenes));
        let look = move || {
            values.read_settings();
            displays.end_others();
            scenes.look(&store, &values);
        };
        let _ = tokio::task::spawn_blocking(look).await;
        if !panel::reads(self) {
            let panels = Arc::clone(&self.panels);
            let _ = tokio::task::spawn_blocking(move || panels.off()).await;
        }
        // It can be the connections, or a backup with others. The sources are not waited for.
        let values = Arc::clone(&self.values);
        drop(tokio::task::spawn_blocking(move || values.saved.look()));
        let is_told = self.logic.saved().await;
        self.before.forget();
        if is_told {
            return Ok(());
        }
        let (logic, before) = (Arc::clone(&self.logic), Arc::clone(&self.before));
        tokio::spawn(async move {
            for _ in 0..AGAIN {
                if logic.saved().await {
                    break;
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            before.forget();
        });
        let say = "Saved. Waiting for displays to update.";
        Err(Wrong::new(StatusCode::SERVICE_UNAVAILABLE, "late", say))
    }

    /// What whoever asks may see. None: everything, which is only the app's.
    fn may(&self, caller: &Caller) -> Option<Arc<May>> {
        match caller {
            Caller::App => None,
            Caller::Display { id, .. } => {
                let told = self.logic.told(id);
                Some(told.map(|told| Arc::clone(&told.may)).unwrap_or_default())
            }
            Caller::Editor { .. } => Some(Arc::new(May::of_editor())),
            Caller::Remote { .. } => Some(Arc::default()),
        }
    }
}

/// The display this is about: whose key it is, or, asked by the app, the one that is named.
fn display(caller: &Caller, uri: &Uri) -> Result<String, Wrong> {
    match caller {
        Caller::Display { id, .. } => Ok(id.clone()),
        _ => asked(uri, "display").ok_or_else(no_display),
    }
}

fn no_display() -> Wrong {
    Wrong::new(StatusCode::BAD_REQUEST, "display", "Specify a display.")
}

/// A body as it is written in `schemas/wire/`.
fn said<T: DeserializeOwned>(body: &[u8]) -> Result<T, Wrong> {
    serde_json::from_slice(body)
        .map_err(|e| Wrong::new(StatusCode::BAD_REQUEST, "request", e.to_string()))
}

/// What an address asks for by this name, after its question mark.
fn asked(uri: &Uri, name: &str) -> Option<String> {
    let query = uri.query().unwrap_or_default().as_bytes();
    let mut all = url::form_urlencoded::parse(query);
    all.find_map(|(n, value)| (n == name).then(|| value.into_owned()))
}

fn is_secure(request: &Request) -> bool {
    request.extensions().get::<IsSecure>() == Some(&IsSecure(true))
}

fn let_in(shared: &Shared, request: &Request) -> Result<(), Wrong> {
    let door = shared.here.door();
    let from = request.extensions().get::<ConnectInfo<SocketAddr>>();
    if !door.way.spot.others && from.is_some_and(|from| !table::is_this_pc(from.ip())) {
        // It came by a port where others were let in.
        let say = "Local connections only. Check Settings › Network.";
        return Err(Wrong::new(StatusCode::FORBIDDEN, "this-pc", say));
    }
    let text = |name| {
        let value = request.headers().get(name);
        value.map(|v| v.to_str().unwrap_or("?"))
    };
    let (host, site, origin) = (text(header::HOST), text(SITE), text(header::ORIGIN));
    // Our page at http asks that one, also by another name of this PC, and there is nothing in it.
    let is_hello = request.uri().path() == secure::HELLO;
    let origin = origin.filter(|origin| !(is_hello && door.guard.is_from_us(origin)));
    let is_secure = is_secure(request) && !is_hello;
    door.guard
        .check(request.method(), host, site, origin, is_secure)
}

/// What somebody is told who comes by a port that the server left: where it is now, and nothing else. None at the port where it is, for
/// the app, which saves what it has, for what a page needs to be drawn, and for the live connection, which says it itself.
fn elsewhere(shared: &Shared, request: &Request) -> Option<Response> {
    let way = request.extensions().get::<Way>()?;
    let to = shared.here.port();
    let (path, headers) = (request.uri().path(), request.headers());
    if way.spot.port == to || path == table::LIVE || pages::is_part(path) {
        return None;
    }
    let ConnectInfo(from) = request.extensions().get::<ConnectInfo<SocketAddr>>()?;
    if table::is_app(from.ip(), headers, &way.token) {
        return None;
    }
    let name = guard::name_of(headers.get(header::HOST)?.to_str().ok()?)?;
    let is_api = pages::is_api(path);
    let rest = request.uri().path_and_query().filter(|_| !is_api);
    let rest = rest.map_or("/", |rest| rest.as_str());
    let how = if is_secure(request) { "https" } else { "http" };
    let place = HeaderValue::from_str(&format!("{how}://{name}:{to}{rest}")).ok()?;
    let mut answer = if is_api {
        let say = format!("The server is at port {to} now.");
        Wrong::new(StatusCode::MISDIRECTED_REQUEST, "moved", say).into_response()
    } else {
        StatusCode::TEMPORARY_REDIRECT.into_response()
    };
    answer.headers_mut().insert(header::LOCATION, place);
    Some(answer)
}

/// Ends a task when whoever waits for it is gone.
struct Ends(AbortHandle);

impl Drop for Ends {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn gate(State(shared): State<Arc<Shared>>, request: Request, next: Next) -> Response {
    let own = Arc::clone(&shared);
    let told = match let_in(&shared, &request) {
        Err(wrong) => Some(wrong.into_response()),
        Ok(()) => elsewhere(&shared, &request),
    };
    let path = request.uri().path().to_string();
    let host = request.headers().get(header::HOST);
    let at_studio =
        host.is_some_and(|h| h.to_str().is_ok_and(guard::is_studio)) || pages::is_studio(&path);
    let secure_place = host.and_then(|host| own.secure_place(host.to_str().ok()?));
    let mut answer = match told {
        Some(answer) => answer,
        // On its own, so a panic ends this answer and not the connection, and a write goes on when whoever asked is gone. The log
        // has the text of a panic already.
        None => {
            let run = tokio::spawn(next.run(request));
            // A search saves nothing, and one that nobody waits for would hold up the next.
            let _ends = (path == search::PATH).then(|| Ends(run.abort_handle()));
            run.await
                .unwrap_or_else(|_| Wrong::failed().into_response())
        }
    };
    let is = |answer: &Response, kind: &str| {
        let found = answer.headers().get(header::CONTENT_TYPE);
        found.is_some_and(|v| v.as_bytes().starts_with(kind.as_bytes()))
    };
    let status = answer.status();
    // "You have it already" is no refusal.
    let is_fine = status.is_success() || status == StatusCode::NOT_MODIFIED;
    if pages::is_api(&path) && !is_fine && !is(&answer, "application/json") {
        answer = Wrong::of(status).into_response();
    }
    let kind = if pages::is_worker(&path) {
        headers::Kind::Worker
    } else if is(&answer, "text/html") && !at_studio {
        headers::Kind::Framed
    } else {
        headers::Kind::Page
    };
    // Read each time, so a page that is loaded again has what is listed now.
    let frames = is(&answer, "text/html").then(|| own.frames());
    headers::put(&mut answer, kind);
    if let Some(frames) = frames {
        headers::put_frames(&mut answer, &frames);
        if let Some(place) = secure_place {
            headers::put_reach(&mut answer, &place);
        }
    }
    answer
}
