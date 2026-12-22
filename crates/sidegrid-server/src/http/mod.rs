//! The routes: who is let in, what each one does, and what every answer carries.
mod agents;
mod alerts;
pub mod answer;
mod backups;
mod connections;
mod control;
mod copies;
mod copy;
mod decks;
mod display;
mod drafts;
mod export;
mod files;
mod frames;
pub mod guard;
mod headers;
mod history;
mod library;
pub mod limits;
mod live;
mod monitors;
mod outside_picture;
pub mod own;
mod packages;
mod pages;
mod pair;
mod parts;
mod patient;
mod places;
mod plugin_picture;
mod programs;
mod rules;
mod sensors;
mod status;
pub mod table;
mod ticket;
mod uses;
mod values;

use crate::agents::Agents;
use crate::app::App;
use crate::displays::may::May;
use crate::displays::{Caller, Displays};
use crate::history::History;
use crate::listen::Listeners;
use crate::logic::Logic;
use crate::outside::Outside;
use crate::packages::Packages;
use crate::plugins::Plugins;
use crate::stop::Stop;
use crate::store::{Refused, Store};
use crate::themes::Themes;
use crate::values::Values;
use answer::Wrong;
use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderName, StatusCode, Uri, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use guard::Guard;
use limits::Bodies;
pub use patient::Writing;
use serde::de::DeserializeOwned;
use std::sync::Arc;
use std::time::Duration;
pub use ticket::Tickets;

const SITE: HeaderName = HeaderName::from_static("sec-fetch-site");

/// What every route can reach.
pub struct Shared {
    pub store: Arc<Store>,
    pub guard: Guard,
    pub token: String,
    pub port: u16,
    pub started: String,
    pub app: Arc<App>,
    pub stop: Stop,
    pub bodies: Bodies,
    pub values: Arc<Values>,
    pub history: Arc<History>,
    pub displays: Arc<Displays>,
    pub logic: Arc<Logic>,
    pub packages: Arc<Packages>,
    pub plugins: Arc<Plugins>,
    pub agents: Arc<Agents>,
    pub themes: Arc<Themes>,
    pub outside: Outside,
    pub tickets: Tickets,
    /// What Windows calls this PC.
    pub pc: String,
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
    async fn tell(&self) -> Result<(), Wrong> {
        // It can be the connections, or a backup with others. The sources are not waited for.
        let values = Arc::clone(&self.values);
        drop(tokio::task::spawn_blocking(move || values.saved.look()));
        if self.logic.saved().await {
            return Ok(());
        }
        let say = "It is saved, but the displays don't have it yet.";
        Err(Wrong::new(StatusCode::SERVICE_UNAVAILABLE, "late", say))
    }

    /// What whoever asks may see. None: everything.
    fn may(&self, caller: &Caller) -> Option<Arc<May>> {
        let Caller::Display { id, .. } = caller else {
            return None;
        };
        let told = self.logic.told(id);
        Some(told.map(|told| Arc::clone(&told.may)).unwrap_or_default())
    }
}

/// The display this is about: whose key it is, or, asked by the app, the one that is named.
fn display(caller: &Caller, uri: &Uri) -> Result<String, Wrong> {
    match caller {
        Caller::Display { id, .. } => Ok(id.clone()),
        _ => asked(uri, "display").ok_or_else(|| {
            let say = "Say which display it is.";
            Wrong::new(StatusCode::BAD_REQUEST, "display", say)
        }),
    }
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

/// Answers until the server is to stop, and then ends what is still open.
pub async fn serve(listeners: Listeners, shared: Arc<Shared>, last: Duration) {
    let stop = shared.stop.clone();
    let routes = table::router(&shared).with_state(Arc::clone(&shared));
    // Around the router, not in it: a host that is not ours is refused before anything looks for a route.
    let asks = Arc::clone(&shared);
    let has_token =
        Arc::new(move |from, headers: &HeaderMap| table::is_app(from, headers, &asks.token));
    let all = Router::new()
        .fallback_service(routes)
        .layer(from_fn_with_state(shared, gate));
    limits::serve(listeners, all, has_token, stop, last).await;
}

fn let_in(guard: &Guard, request: &Request) -> Result<(), Wrong> {
    let text = |name| {
        let value = request.headers().get(name);
        value.map(|v| v.to_str().unwrap_or("?"))
    };
    let (host, site, origin) = (text(header::HOST), text(SITE), text(header::ORIGIN));
    guard.check(request.method(), host, site, origin)
}

async fn gate(State(shared): State<Arc<Shared>>, request: Request, next: Next) -> Response {
    let own = Arc::clone(&shared);
    let let_in = let_in(&shared.guard, &request);
    let path = request.uri().path().to_string();
    let host = request.headers().get(header::HOST);
    let at_studio = host.is_some_and(|h| h.to_str().is_ok_and(guard::is_studio));
    let mut answer = match let_in {
        Err(wrong) => wrong.into_response(),
        // On its own, so a panic ends this answer and not the connection, and a write goes on when whoever asked is gone. The log
        // has the text of a panic already.
        Ok(()) => tokio::spawn(next.run(request))
            .await
            .unwrap_or_else(|_| Wrong::failed().into_response()),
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
    }
    answer
}
