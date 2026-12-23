//! Every route there is, with who may call it. The router is made from this list, so there is no route that is not in it.
use super::answer::Wrong;
use super::{
    Shared, agents, alerts, backups, connections, control, control_values, copies, copy, decks,
    display, displays, drafts, export, files, first_start, fonts, history, library, live, logs,
    market, monitors, network, outside_picture, own, packages, pages, pair, panel, parts,
    plugin_picture, programs, report, reset, rules, sensors, setup, starts, status, ticket, uses,
    values,
};
use crate::connections::{BACK, DONE};
use crate::displays::keys::same;
use crate::displays::{Caller, Displays};
use crate::listen::Way;
use crate::log;
use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Extension, Request, State};
use axum::handler::Handler;
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodFilter, MethodRouter, on};
use sidegrid_agent::PROOF;
use sidegrid_agent::run::{ASK, SAY};
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    /// Any page of ours, on any device that gets in.
    Anyone,
    /// The app and the studio on this PC, with the token the app has.
    ThisPc,
    /// A display that is paired, and the app. A display is given only what its screen names.
    Display,
    /// A remote, a script or a Stream Deck with a key, and the app.
    Control,
    /// The program that a coding agent starts on this PC. Nobody else, also not the app.
    Hook,
}

/// A document is never this large.
const MOST: usize = 2 * 1024 * 1024;
const MOST_PICTURE: usize = 20 * 1024 * 1024;
const MOST_PACKAGE: usize = sidegrid_formats::LARGEST_FILE as usize;
/// The body is too large for the memory: the handler reads it bit by bit, and holds it to a limit of its own.
const READS_ITSELF: usize = usize::MAX;
/// What a display or a remote says is short, but for the names of the values it asks for.
const MOST_SAID: usize = 16 * 1024;
const MOST_NAMES: usize = 512 * 1024;
/// A remote asks for fewer.
const MOST_OF_REMOTE: usize = 64 * 1024;
/// What an agent asks is at most some thousand characters, of which each can be written with twelve.
const MOST_ASKED: usize = 64 * 1024;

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
        most: match who {
            Who::Anyone => 0,
            Who::ThisPc => MOST,
            Who::Display | Who::Control | Who::Hook => MOST_SAID,
        },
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
const COPY: &str = "/api/files/{kind}/{id}/copy";
const PUT_BACK: &str = "/api/files/{kind}/{id}/back";
const SCRIPT: &str = "/api/files/{kind}/{id}/script";
const GUIDE: &str = "/api/files/{kind}/{id}/guide";
const CHECK: &str = "/api/check/{kind}/{id}";
const SETTINGS_BACK: &str = "/api/settings/back";
const FIRST_START: &str = "/api/first-start";
const NETWORK: &str = "/api/network";
const LOG: &str = "/api/logs/{program}";
const DRAFT: &str = "/api/drafts/{kind}/{id}";
const BACKUPS: &str = "/api/backups";
const BACKUP: &str = "/api/backups/{name}";
const RESTORE: &str = "/api/backups/{name}/restore";
const BACKUP_FILE: &str = "/api/backup-file";
pub const LIVE: &str = "/api/live";
const NAMES: &str = "/api/live/{connection}/names";
const CONTROL_VALUES: &str = "/api/control/live/{connection}/values";
const HISTORY: &str = "/api/history";
const DISPLAY_KEY: &str = "/api/displays/{id}/key";
const DISPLAY_WINDOW: &str = "/api/displays/{id}/window";
const DISPLAY_ADDRESS: &str = "/api/displays/{id}/address";
const DISPLAY_SETUP: &str = "/api/displays/{id}/setup";
const REMOTE: &str = "/api/remotes/{id}";
const CONNECTIONS: &str = "/api/connections";
const CONNECTION: &str = "/api/connections/{id}";
const CONNECTION_OFF: &str = "/api/connections/{id}/off";
const CONNECTION_USES: &str = "/api/connections/{id}/uses";
const SIGN_IN: &str = "/api/connections/{id}/sign-in";
const KINDS: &str = "/api/connection-kinds";
const TRY: &str = "/api/connection-try";
const DECK: &str = "/api/decks/{id}";
const PACKAGES: &str = "/api/packages";
const PACKAGE: &str = "/api/packages/{id}";
const PACKAGE_FOLDER: &str = "/api/package-folder";
const PACKAGE_CHANGED: &str = "/api/packages/{id}/offer";
const PACKAGE_LIST: &str = "/api/package-list";
const OFFER: &str = "/api/package-offers/{name}";
const PACKAGE_USES: &str = "/api/packages/{id}/uses";
const ACCOUNT: &str = "/api/market-account";
const ACCOUNT_SIGN_IN: &str = "/api/market-account/sign-in";
const MARKET_OFFER: &str = "/api/market/{id}/offer";
const ALERT_TEST: &str = "/api/alerts/{id}/test";
const ALERT_PAST: &str = "/api/alerts/past";
const SCREEN_FILE: &str = "/api/screen/files/{name}";
const PART_FILE: &str = "/api/screens/{package}/{id}/{*file}";
const LIBRARY: &str = "/api/library";
const LIBRARY_FILE: &str = "/api/library/{name}";
const LIBRARY_SMALL: &str = "/api/library/{name}/small";
const LIBRARY_BACK: &str = "/api/library/{name}/back";
const FONTS: &str = "/api/fonts";
const FONT: &str = "/api/fonts/{name}";
const FONT_FILE: &str = "/api/fonts/{name}/{file}";
const PROGRAM_ICON: &str = "/api/programs/{id}/icon";
const THEME: &str = "/api/themes/{package}/{theme}";
const THEME_FILE: &str = "/api/themes/{package}/{theme}/{*file}";
const AGENT_LIMITS: &str = "/api/agents/limits";
const WIDGET_FILE: &str = "/api/widgets/{package}/{id}/{*file}";

pub fn table() -> Vec<Route> {
    use Who::{Anyone, Control, Display, Hook, ThisPc};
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
        route(Method::POST, COPY, ThisPc, copy::copy),
        route(Method::POST, PUT_BACK, ThisPc, files::put_back),
        route(Method::GET, SCRIPT, ThisPc, files::script),
        route(Method::PUT, SCRIPT, ThisPc, files::save_script),
        route(Method::POST, GUIDE, ThisPc, files::guide),
        route(Method::POST, CHECK, ThisPc, files::check),
        route(Method::GET, "/api/parts", ThisPc, parts::all),
        route(Method::GET, PART_FILE, ThisPc, parts::screen_file),
        route(Method::GET, LIBRARY, ThisPc, library::all),
        route(Method::POST, LIBRARY, ThisPc, library::add).most(MOST_PACKAGE),
        route(Method::DELETE, LIBRARY_FILE, ThisPc, library::delete),
        route(Method::GET, LIBRARY_SMALL, ThisPc, library::small),
        route(Method::POST, LIBRARY_BACK, ThisPc, library::put_back),
        route(Method::POST, FONTS, ThisPc, fonts::get),
        route(Method::GET, "/api/programs", ThisPc, programs::all),
        route(Method::GET, PROGRAM_ICON, ThisPc, programs::icon),
        route(Method::POST, PROGRAM_ICON, ThisPc, programs::add),
        route(Method::GET, "/api/starts", ThisPc, starts::all),
        route(Method::POST, "/api/starts/look", ThisPc, starts::look),
        route(Method::POST, SETTINGS_BACK, ThisPc, files::settings_back),
        route(Method::GET, NETWORK, ThisPc, network::read),
        route(Method::POST, NETWORK, ThisPc, network::change),
        route(Method::GET, LOG, ThisPc, logs::read),
        route(Method::GET, DRAFT, ThisPc, drafts::read),
        route(Method::PUT, DRAFT, ThisPc, drafts::keep),
        route(Method::DELETE, DRAFT, ThisPc, drafts::remove),
        route(Method::POST, "/api/copies/seen", ThisPc, copies::seen),
        route(Method::GET, BACKUPS, ThisPc, backups::all),
        route(Method::POST, BACKUPS, ThisPc, backups::make),
        route(Method::GET, BACKUP, ThisPc, backups::one),
        route(Method::DELETE, BACKUP, ThisPc, backups::delete),
        route(Method::POST, RESTORE, ThisPc, backups::restore),
        route(Method::POST, BACKUP_FILE, ThisPc, backups::take_in).most(READS_ITSELF),
        route(Method::GET, "/api/report", ThisPc, report::read),
        route(Method::POST, "/api/reset", ThisPc, reset::reset),
        route(Method::POST, "/api/pair", Anyone, pair::ask),
        route(Method::GET, "/api/pair", Anyone, pair::fetch),
        route(Method::GET, "/api/displays", ThisPc, displays::all),
        route(Method::GET, "/api/monitors", ThisPc, monitors::all),
        route(Method::GET, "/api/touchscreens", ThisPc, panel::all),
        route(Method::GET, FIRST_START, ThisPc, first_start::read),
        route(Method::DELETE, FIRST_START, ThisPc, first_start::over),
        route(Method::GET, "/api/rules", ThisPc, rules::all),
        route(Method::POST, "/api/rules/try", ThisPc, rules::try_out),
        route(Method::POST, "/api/displays/pair", ThisPc, pair::display),
        route(Method::DELETE, DISPLAY_KEY, ThisPc, pair::send_away),
        route(Method::POST, DISPLAY_WINDOW, ThisPc, pair::window),
        route(Method::POST, DISPLAY_ADDRESS, ThisPc, pair::address),
        route(Method::PUT, DISPLAY_SETUP, ThisPc, setup::put),
        route(Method::DELETE, DISPLAY_SETUP, ThisPc, setup::end),
        route(Method::GET, "/api/remotes", ThisPc, pair::remotes),
        route(Method::POST, "/api/remotes/pair", ThisPc, pair::remote),
        route(Method::PUT, REMOTE, ThisPc, pair::let_read),
        route(Method::DELETE, REMOTE, ThisPc, pair::send_remote_away),
        route(Method::GET, CONNECTIONS, ThisPc, connections::all),
        route(Method::POST, CONNECTIONS, ThisPc, connections::add),
        route(Method::PUT, CONNECTION, ThisPc, connections::change),
        route(Method::DELETE, CONNECTION, ThisPc, connections::remove),
        route(Method::PUT, CONNECTION_OFF, ThisPc, connections::off),
        route(Method::GET, CONNECTION_USES, ThisPc, uses::of_connection),
        route(Method::POST, SIGN_IN, ThisPc, connections::sign_in),
        route(Method::GET, SIGN_IN, ThisPc, connections::to_do),
        route(Method::GET, BACK, Anyone, connections::back),
        route(Method::GET, DONE, Anyone, connections::done),
        route(Method::GET, KINDS, ThisPc, connections::kinds),
        route(Method::POST, TRY, ThisPc, connections::attempt),
        route(Method::GET, "/api/places", ThisPc, connections::places),
        route(
            Method::GET,
            "/api/sensor-programs",
            ThisPc,
            sensors::programs,
        ),
        route(Method::POST, "/api/sensor-try", ThisPc, sensors::attempt),
        route(Method::POST, "/api/decks", ThisPc, decks::add),
        route(Method::PUT, DECK, ThisPc, decks::change),
        route(Method::DELETE, DECK, ThisPc, decks::forget),
        route(Method::GET, PACKAGES, ThisPc, packages::all),
        route(Method::POST, PACKAGES, ThisPc, packages::offer).most(MOST_PACKAGE),
        route(Method::POST, PACKAGE_FOLDER, ThisPc, packages::offer_folder),
        route(
            Method::POST,
            PACKAGE_CHANGED,
            ThisPc,
            packages::offer_changed,
        ),
        route(Method::POST, PACKAGE_LIST, ThisPc, packages::start_over),
        route(Method::POST, OFFER, ThisPc, packages::install),
        route(Method::DELETE, OFFER, ThisPc, packages::forget),
        route(Method::DELETE, PACKAGE, ThisPc, packages::remove),
        route(Method::GET, PACKAGE_USES, ThisPc, uses::of_package),
        route(Method::GET, "/api/market", ThisPc, market::all),
        route(Method::GET, ACCOUNT, ThisPc, market::account),
        route(Method::POST, ACCOUNT_SIGN_IN, ThisPc, market::sign_in),
        route(Method::DELETE, ACCOUNT, ThisPc, market::sign_out),
        route(Method::POST, MARKET_OFFER, ThisPc, market::offer),
        route(Method::GET, "/api/market-picture", ThisPc, market::picture),
        route(Method::POST, "/api/export", ThisPc, export::make),
        route(Method::GET, "/api/export/{name}", ThisPc, export::fetch),
        route(Method::GET, "/api/alerts", ThisPc, alerts::all),
        route(Method::POST, ALERT_TEST, ThisPc, alerts::test),
        route(Method::POST, ALERT_PAST, ThisPc, alerts::past),
        route(Method::GET, "/api/agents", ThisPc, agents::all),
        route(Method::PUT, "/api/agents", ThisPc, agents::switch),
        route(Method::PUT, AGENT_LIMITS, ThisPc, agents::switch_limits),
        route(Method::POST, SAY, Hook, agents::told),
        route(Method::POST, ASK, Hook, agents::asked).most(MOST_ASKED),
        route(Method::POST, "/api/answer", Display, agents::answer),
        route(Method::GET, "/api/screen", Display, display::screen),
        route(Method::GET, SCREEN_FILE, Display, display::file),
        route(Method::GET, LIBRARY_FILE, Display, library::one),
        route(Method::GET, FONT, Display, fonts::faces),
        route(Method::GET, FONT_FILE, Display, fonts::face),
        route(Method::GET, THEME, Display, display::theme),
        route(Method::GET, THEME_FILE, Display, display::theme_file),
        route(Method::GET, WIDGET_FILE, Display, display::widget_file),
        route(Method::POST, "/api/touch", Display, display::touch),
        route(Method::GET, "/api/panel", Display, panel::fingers),
        route(Method::POST, "/api/setup", Display, setup::tell),
        route(Method::POST, "/api/seen", Display, alerts::seen),
        route(Method::POST, "/api/do", Display, display::command),
        route(Method::GET, "/api/control", Control, control::read),
        route(Method::GET, "/api/control/live", Control, control::live),
        route(Method::POST, "/api/control", Control, control::change),
        route(
            Method::GET,
            "/api/control/values",
            Control,
            control_values::list,
        ),
        route(
            Method::GET,
            "/api/control/values/now",
            Control,
            control_values::now,
        ),
        route(Method::POST, CONTROL_VALUES, Control, control_values::ask).most(MOST_OF_REMOTE),
        route(Method::GET, "/api/values", Display, values::list),
        route(Method::GET, "/api/value-uses", ThisPc, uses::of_value),
        route(Method::GET, "/api/values/now", Display, values::now),
        route(Method::GET, LIVE, Display, live::live),
        route(Method::POST, NAMES, Display, live::names).most(MOST_NAMES),
        route(
            Method::GET,
            "/api/picture/{version}",
            Display,
            values::picture,
        ),
        route(
            Method::GET,
            "/api/plugin-picture/{key}",
            Display,
            plugin_picture::picture,
        ),
        route(
            Method::GET,
            "/api/outside-picture",
            Display,
            outside_picture::picture,
        ),
        route(Method::POST, "/api/stream", Display, ticket::ask),
        route(Method::GET, "/api/stream/{ticket}", Anyone, ticket::stream),
        route(Method::GET, HISTORY, Display, history::read),
        route(Method::DELETE, HISTORY, ThisPc, history::clear),
    ]
}

pub fn router(shared: &Arc<Shared>) -> Router<Arc<Shared>> {
    let router = table().into_iter().fold(Router::new(), |router, route| {
        let rule = (Arc::clone(shared), route.who, route.most, route.path);
        // On the handler alone: what is not in the table is answered without a look at who asks.
        let handler = route.handler.route_layer(from_fn_with_state(rule, admit));
        router.route(route.path, handler)
    });
    // `admit` holds each body to what its route takes. axum has a limit of its own, which is less than a picture or a package.
    router.layer(DefaultBodyLimit::disable())
}

/// Whether this PC itself asks: over IPv4, IPv6, or the one in the other.
pub fn is_this_pc(from: IpAddr) -> bool {
    from.to_canonical().is_loopback()
}

/// What was given as `Authorization: Bearer`.
pub fn given(headers: &HeaderMap) -> Option<&str> {
    let given = headers.get(header::AUTHORIZATION);
    given.and_then(|v| v.to_str().ok()?.strip_prefix("Bearer "))
}

/// Whether this is the app on this PC.
pub fn is_app(from: IpAddr, headers: &HeaderMap, token: &str) -> bool {
    is_this_pc(from) && given(headers).is_some_and(|g| same(g, token))
}

/// Who it is that asks for what is for `who`, or why not. None when it is for anyone.
pub fn may(
    who: Who,
    from: IpAddr,
    headers: &HeaderMap,
    token: &str,
    displays: &Displays,
) -> Result<Option<Caller>, Wrong> {
    if who == Who::Anyone {
        return Ok(None);
    }
    let no = |status, code, say: &str| Err(Wrong::new(status, code, say));
    if who == Who::Hook {
        // It is let in by what `admit` knows of it.
        let say = "This is only for the program that a coding agent starts.";
        return no(StatusCode::UNAUTHORIZED, "hook", say);
    }
    if is_app(from, headers, token) {
        return Ok(Some(Caller::App));
    }
    if who == Who::ThisPc {
        return if is_this_pc(from) {
            let say = "Open this from the Sidegrid app.";
            no(StatusCode::UNAUTHORIZED, "token", say)
        } else {
            let say = "This can only be done on the PC that runs Sidegrid.";
            no(StatusCode::FORBIDDEN, "this-pc", say)
        };
    }
    let caller = given(headers).and_then(|key| displays.who(key));
    match (caller, who) {
        (Some(caller @ Caller::Display { .. }), Who::Display)
        | (Some(caller @ Caller::Remote { .. }), Who::Control) => Ok(Some(caller)),
        (Some(_), _) => {
            let say = "This is not for a display, or not for a remote.";
            no(StatusCode::FORBIDDEN, "not-yours", say)
        }
        (None, _) if given(headers).is_some() && displays.wrong(from) => {
            let say = "Too many wrong keys came from here. Try again in a minute.";
            no(StatusCode::TOO_MANY_REQUESTS, "wait", say)
        }
        (None, _) => {
            let say = "This display or remote is not paired.";
            no(StatusCode::UNAUTHORIZED, "paired", say)
        }
    }
}

async fn admit(
    State((shared, who, most, path)): State<(Arc<Shared>, Who, usize, &'static str)>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    Extension(way): Extension<Way>,
    request: Request,
    next: Next,
) -> Response {
    let (method, began) = (request.method().clone(), Instant::now());
    let answer = admitted(&shared, (who, most), (from.ip(), &way), request, next).await;
    // The route and not the address: names, and what opens a stream, are in that. The log isn't about who reads it.
    if path != LOG {
        let (status, took) = (answer.status().as_u16(), began.elapsed().as_millis());
        log::more(|| format!("{method} {path}: {status}, {took} ms"));
    }
    answer
}

async fn admitted(
    shared: &Arc<Shared>,
    (who, most): (Who, usize),
    (from, way): (IpAddr, &Way),
    mut request: Request,
    next: Next,
) -> Response {
    if who == Who::Hook
        && let Some(hook) = hook(shared, from, &request)
    {
        request.extensions_mut().insert(hook);
        return handed(shared, request, most, next).await;
    }
    match may(who, from, request.headers(), &way.token, &shared.displays) {
        Ok(None) => {}
        Ok(Some(caller)) => {
            shared.displays.came_by(&caller, way.spot.port);
            request.extensions_mut().insert(caller);
        }
        Err(wrong) => return wrong.into_response(),
    }
    handed(shared, request, most, next).await
}

/// Whether it is the program that asks: from this PC, and with the key that only it and we have.
fn hook(shared: &Shared, from: IpAddr, request: &Request) -> Option<agents::Hook> {
    let proof = request.headers().get(PROOF)?.to_str().ok()?;
    let nonce = is_this_pc(from).then(|| shared.agents.proven(request.uri().path(), proof));
    nonce.flatten().map(agents::Hook)
}

async fn handed(shared: &Shared, request: Request, most: usize, next: Next) -> Response {
    if most == READS_ITSELF {
        return next.run(request).await;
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
    fn only_this_pc_with_the_token_is_the_app() {
        let ask = |from: &str, given: Option<&'static str>| {
            let from = from.parse().expect("an address");
            let given = given.map(HeaderValue::from_static);
            let headers = given
                .map(|g| (header::AUTHORIZATION, g))
                .into_iter()
                .collect();
            is_app(from, &headers, "secret")
        };
        assert!(ask("127.0.0.1", Some("Bearer secret")));
        assert!(ask("::ffff:127.0.0.1", Some("Bearer secret")));
        for given in [
            None,
            Some("secret"),
            Some("Bearer "),
            Some("Bearer secre"),
            Some("Bearer secrets"),
        ] {
            assert!(!ask("127.0.0.1", given), "{given:?}");
        }
        assert!(!ask("192.168.1.5", Some("Bearer secret")));
    }
}
