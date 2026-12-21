//! The routes: who is let in, what each one does, and what every answer carries.
pub mod answer;
mod backups;
mod copies;
mod drafts;
mod files;
pub mod guard;
mod headers;
mod history;
pub mod limits;
mod live;
pub mod own;
mod pages;
mod patient;
mod places;
mod status;
pub mod table;
mod values;

use crate::app::App;
use crate::history::History;
use crate::stop::Stop;
use crate::store::{Refused, Store};
use crate::values::Values;
use answer::Wrong;
use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderName, Uri, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use guard::Guard;
use limits::Bodies;
pub use patient::Writing;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;

const SITE: HeaderName = HeaderName::from_static("sec-fetch-site");

/// What every route can reach.
pub struct Shared {
    pub store: Arc<Store>,
    pub guard: Guard,
    pub token: String,
    pub started: String,
    pub app: Arc<App>,
    pub stop: Stop,
    pub bodies: Bodies,
    pub values: Arc<Values>,
    pub history: Arc<History>,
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

/// What an address asks for by this name, after its question mark.
fn asked(uri: &Uri, name: &str) -> Option<String> {
    let query = uri.query().unwrap_or_default().as_bytes();
    let mut all = url::form_urlencoded::parse(query);
    all.find_map(|(n, value)| (n == name).then(|| value.into_owned()))
}

/// Answers until the server is to stop, and then ends what is still open.
pub async fn serve(listener: TcpListener, shared: Arc<Shared>, last: Duration) {
    let stop = shared.stop.clone();
    let routes = table::router(&shared).with_state(Arc::clone(&shared));
    // Around the router, not in it: a host that is not ours is refused before anything looks for a route.
    let asks = Arc::clone(&shared);
    let has_token = Arc::new(move |from, headers: &HeaderMap| {
        table::may(table::Who::ThisPc, from, headers, &asks.token).is_ok()
    });
    let all = Router::new()
        .fallback_service(routes)
        .layer(from_fn_with_state(shared, gate));
    limits::serve(listener, all, has_token, stop, last).await;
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
    let let_in = let_in(&shared.guard, &request);
    let path = request.uri().path().to_string();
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
    if pages::is_api(&path) && !status.is_success() && !is(&answer, "application/json") {
        answer = Wrong::of(status).into_response();
    }
    let framed = is(&answer, "text/html") && !pages::is_studio(&path);
    headers::put(&mut answer, framed);
    answer
}
