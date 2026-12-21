//! Every route there is, with who may call it. The router is made from this list, so there is no route that is not in it.
use super::answer::Wrong;
use super::{Shared, backups, copies, drafts, files, history, live, own, pages, status, values};
use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, Request, State};
use axum::handler::Handler;
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodFilter, MethodRouter, on};
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    /// Any page of ours, on any device that gets in.
    Anyone,
    /// The app and the studio on this PC, with the token the app has.
    ThisPc,
    /// A display that is paired.
    Display,
    /// A remote, a script or a Stream Deck, with a key.
    Control,
}

/// A document is never this large.
const MOST: usize = 2 * 1024 * 1024;
const MOST_PICTURE: usize = 20 * 1024 * 1024;

pub struct Route {
    pub method: Method,
    pub path: &'static str,
    pub who: Who,
    /// The most bytes it takes.
    most: usize,
    handler: MethodRouter<Arc<Shared>>,
}

fn route<H, T>(method: Method, path: &'static str, who: Who, handler: H) -> Route
where
    H: Handler<T, Arc<Shared>>,
    T: 'static,
{
    let filter = MethodFilter::try_from(method.clone()).expect("a method of the table");
    Route {
        method,
        path,
        who,
        // Whoever has no token has nothing to bring.
        most: if who == Who::Anyone { 0 } else { MOST },
        handler: on(filter, handler),
    }
}

impl Route {
    fn most(self, most: usize) -> Self {
        Self { most, ..self }
    }
}

const FILES: &str = "/api/files/{kind}";
const FILE: &str = "/api/files/{kind}/{id}";
const PICTURES: &str = "/api/files/{kind}/{id}/files";
const DRAFT: &str = "/api/drafts/{kind}/{id}";
const BACKUPS: &str = "/api/backups";
const RESTORE: &str = "/api/backups/{name}/restore";
const NAMES: &str = "/api/live/{connection}/names";
const HISTORY: &str = "/api/history";

pub fn table() -> Vec<Route> {
    use Who::{Anyone, ThisPc};
    vec![
        route(Method::GET, "/", Anyone, pages::page),
        route(Method::GET, "/{*path}", Anyone, pages::page),
        route(Method::GET, "/api/status", Anyone, status::status),
        route(Method::POST, "/api/app", ThisPc, own::follow),
        route(Method::POST, "/api/stop", ThisPc, own::stop),
        route(Method::GET, FILES, ThisPc, files::kind),
        route(Method::PUT, FILES, ThisPc, files::save_only),
        route(Method::GET, FILE, ThisPc, files::one),
        route(Method::PUT, FILE, ThisPc, files::save),
        route(Method::DELETE, FILE, ThisPc, files::delete),
        route(Method::POST, PICTURES, ThisPc, files::picture).most(MOST_PICTURE),
        route(Method::GET, DRAFT, ThisPc, drafts::read),
        route(Method::PUT, DRAFT, ThisPc, drafts::keep),
        route(Method::DELETE, DRAFT, ThisPc, drafts::remove),
        route(Method::POST, "/api/copies/seen", ThisPc, copies::seen),
        route(Method::GET, BACKUPS, ThisPc, backups::all),
        route(Method::POST, BACKUPS, ThisPc, backups::make),
        route(Method::POST, RESTORE, ThisPc, backups::restore),
        route(Method::GET, "/api/values", ThisPc, values::list),
        route(Method::GET, "/api/values/now", ThisPc, values::now),
        route(Method::GET, "/api/live", ThisPc, live::live),
        route(Method::POST, NAMES, ThisPc, live::names),
        route(
            Method::GET,
            "/api/picture/{version}",
            ThisPc,
            values::picture,
        ),
        route(Method::GET, HISTORY, ThisPc, history::read),
        route(Method::DELETE, HISTORY, ThisPc, history::clear),
    ]
}

pub fn router(shared: &Arc<Shared>) -> Router<Arc<Shared>> {
    table().into_iter().fold(Router::new(), |router, route| {
        let rule = (Arc::clone(shared), route.who, route.most);
        // On the handler alone: what is not in the table is answered without a look at who asks.
        let handler = route.handler.route_layer(from_fn_with_state(rule, admit));
        router.route(route.path, handler)
    })
}

/// Whether this PC itself asks: over IPv4, IPv6, or the one in the other.
pub fn is_this_pc(from: IpAddr) -> bool {
    from.to_canonical().is_loopback()
}

/// Whether two texts are the same, in a time that doesn't tell how far they are.
fn same(given: &str, token: &str) -> bool {
    let differs = given
        .bytes()
        .zip(token.bytes())
        .fold(0, |differs, (a, b)| std::hint::black_box(differs | (a ^ b)));
    given.len() == token.len() && differs == 0
}

/// Whether someone at this address, with these headers, may call what is for `who`.
pub fn may(who: Who, from: IpAddr, headers: &HeaderMap, token: &str) -> Result<(), Wrong> {
    let given = headers.get(header::AUTHORIZATION);
    let given = given.and_then(|v| v.to_str().ok()?.strip_prefix("Bearer "));
    let (status, code, say) = match who {
        Who::Anyone => return Ok(()),
        Who::ThisPc if !is_this_pc(from) => (
            StatusCode::FORBIDDEN,
            "this-pc",
            "This can only be done on the PC that runs Sidegrid.",
        ),
        Who::ThisPc if given.is_some_and(|g| same(g, token)) => return Ok(()),
        Who::ThisPc => (
            StatusCode::UNAUTHORIZED,
            "token",
            "Open this from the Sidegrid app.",
        ),
        // Nothing is paired or has a key yet.
        Who::Display | Who::Control => (
            StatusCode::FORBIDDEN,
            "paired",
            "This display or remote is not paired.",
        ),
    };
    Err(Wrong::new(status, code, say))
}

async fn admit(
    State((shared, who, most)): State<(Arc<Shared>, Who, usize)>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    request: Request,
    next: Next,
) -> Response {
    if let Err(wrong) = may(who, from.ip(), request.headers(), &shared.token) {
        return wrong.into_response();
    }
    // Read here, and only from who may: a handler gets all of it or is not called.
    let (head, body) = request.into_parts();
    match shared.bodies.read(body, most).await {
        Ok((body, _room)) => next.run(Request::from_parts(head, Body::from(body))).await,
        Err(wrong) => wrong.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn only_this_pc_with_the_token_gets_in() {
        let ask = |who, from: &str, given: Option<&'static str>| {
            let from = from.parse().expect("an address");
            let given = given.map(HeaderValue::from_static);
            let headers = given
                .map(|g| (header::AUTHORIZATION, g))
                .into_iter()
                .collect();
            may(who, from, &headers, "secret").is_ok()
        };
        assert!(ask(Who::ThisPc, "127.0.0.1", Some("Bearer secret")));
        assert!(ask(Who::ThisPc, "::ffff:127.0.0.1", Some("Bearer secret")));
        for given in [
            None,
            Some("secret"),
            Some("Bearer "),
            Some("Bearer secre"),
            Some("Bearer secrets"),
        ] {
            assert!(!ask(Who::ThisPc, "127.0.0.1", given), "{given:?}");
        }
        assert!(!ask(Who::ThisPc, "192.168.1.5", Some("Bearer secret")));
        assert!(!ask(Who::Display, "127.0.0.1", Some("Bearer secret")));
        assert!(!ask(Who::Control, "127.0.0.1", Some("Bearer secret")));
        assert!(ask(Who::Anyone, "192.168.1.5", None));
    }
}
