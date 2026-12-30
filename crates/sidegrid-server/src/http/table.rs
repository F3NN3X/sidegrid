//! Every route there is, with who may call it. The router is made from this list, so there is no route that is not in it.
use super::answer::Wrong;
use super::{
    Shared, agents, alerts, arrange, backups, connections, control, control_values, copies, copy,
    decks, display, displays, drafts, export, files, first_start, fonts, history, library, live,
    logs, market, monitors, network, outside_picture, own, packages, pages, pair, panel, parts,
    plugin_picture, programs, report, reset, rules, rust_panel, secure, send, sensors, setup,
    shown_by, shown_twice, sites, starts, status, ticket, uses, values, web_page,
};
use crate::connections::{BACK, DONE};
use crate::displays::keys::same;
use crate::displays::{Caller, Displays};
use crate::listen::Way;
use crate::log;
use crate::store::Kind;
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
    /// Another PC that edits may call it too. Of what is in files only the kinds that are for it.
    pub edits: bool,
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
        edits: false,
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

    fn and_editors(self) -> Self {
        let edits = true;
        Self { edits, ..self }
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
const SECURE: &str = "/api/secure";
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
const SHOW_HERE: &str = "/api/shown-by/sidegrid";
const DISPLAY_SETUP: &str = "/api/displays/{id}/setup";
const DISPLAY_SCREEN: &str = "/api/displays/{id}/screen";
const DISPLAY_SITES: &str = "/api/displays/{id}/sites";
const MONITORS_KEPT: &str = "/api/monitors/kept";
const ARRANGEMENT: &str = "/api/monitors/kept/{id}";
const MONITORS_QUESTION: &str = "/api/monitors/question";
const REMOTE: &str = "/api/remotes/{id}";
const CONNECTIONS: &str = "/api/connections";
const CONNECTION: &str = "/api/connections/{id}";
const CONNECTION_OFF: &str = "/api/connections/{id}/off";
const CONNECTION_USES: &str = "/api/connections/{id}/uses";
const SIGN_IN: &str = "/api/connections/{id}/sign-in";
const KINDS: &str = "/api/connection-kinds";
const TRY: &str = "/api/connection-try";
const RUST_PANEL: &str = "/api/rust-panel";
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
const SEND: &str = "/api/send";
const MARKET_UPDATES: &str = "/api/market-updates";
const MARKET_OFFER: &str = "/api/market/{id}/offer";
const MARKET_TRY: &str = "/api/market/{id}/try";
const TRIED: &str = "/api/market-try/{key}";
const TRIED_THEME: &str = "/api/market-try/{key}/themes/{package}/{theme}";
const TRIED_FILE: &str = "/api/market-try/{key}/themes/{package}/{theme}/{*file}";
const TRIED_SCRIPT: &str = "/api/market-try/{key}/widgets/{package}/{id}/view.js";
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
        route(Method::GET, "/api/before-quit", ThisPc, own::before_quit),
        route(Method::GET, FILES, ThisPc, files::kind).and_editors(),
        route(Method::PUT, FILES, ThisPc, files::save_only).and_editors(),
        route(Method::GET, FILE, ThisPc, files::one).and_editors(),
        route(Method::PUT, FILE, ThisPc, files::save).and_editors(),
        route(Method::DELETE, FILE, ThisPc, files::delete).and_editors(),
        route(Method::POST, PICTURES, ThisPc, files::picture)
            .most(MOST_PICTURE)
            .and_editors(),
        route(Method::POST, COPY, ThisPc, copy::copy).and_editors(),
        route(Method::POST, PUT_BACK, ThisPc, files::put_back).and_editors(),
        route(Method::GET, SCRIPT, ThisPc, files::script).and_editors(),
        route(Method::PUT, SCRIPT, ThisPc, files::save_script),
        route(Method::POST, GUIDE, ThisPc, files::guide),
        route(Method::POST, CHECK, ThisPc, files::check).and_editors(),
        route(Method::GET, "/api/parts", ThisPc, parts::all).and_editors(),
        route(Method::GET, PART_FILE, ThisPc, parts::screen_file).and_editors(),
        route(Method::GET, LIBRARY, ThisPc, library::all).and_editors(),
        route(Method::POST, LIBRARY, ThisPc, library::add)
            .most(MOST_PACKAGE)
            .and_editors(),
        route(Method::DELETE, LIBRARY_FILE, ThisPc, library::delete).and_editors(),
        route(Method::GET, LIBRARY_SMALL, ThisPc, library::small).and_editors(),
        route(Method::POST, LIBRARY_BACK, ThisPc, library::put_back).and_editors(),
        route(Method::POST, FONTS, ThisPc, fonts::get),
        route(Method::GET, "/api/programs", ThisPc, programs::all),
        route(Method::GET, PROGRAM_ICON, ThisPc, programs::icon),
        route(Method::POST, PROGRAM_ICON, ThisPc, programs::add),
        route(Method::GET, "/api/starts", ThisPc, starts::all),
        route(Method::POST, "/api/starts/look", ThisPc, starts::look),
        route(Method::POST, SETTINGS_BACK, ThisPc, files::settings_back),
        route(Method::GET, NETWORK, ThisPc, network::read),
        route(Method::POST, NETWORK, ThisPc, network::change),
        route(Method::GET, SECURE, ThisPc, secure::read),
        route(Method::PUT, SECURE, ThisPc, secure::switch),
        route(Method::POST, SECURE, ThisPc, secure::make),
        route(Method::DELETE, SECURE, ThisPc, secure::remove),
        route(Method::GET, secure::HELLO, Anyone, secure::hello),
        route(Method::GET, "/certificate.crt", Anyone, secure::certificate),
        route(Method::GET, LOG, ThisPc, logs::read),
        route(Method::GET, DRAFT, ThisPc, drafts::read).and_editors(),
        route(Method::PUT, DRAFT, ThisPc, drafts::keep).and_editors(),
        route(Method::DELETE, DRAFT, ThisPc, drafts::remove).and_editors(),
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
        route(Method::GET, "/api/displays", ThisPc, displays::all).and_editors(),
        route(Method::GET, "/api/monitors", ThisPc, monitors::all),
        route(Method::GET, MONITORS_KEPT, ThisPc, arrange::all),
        route(Method::POST, MONITORS_KEPT, ThisPc, arrange::keep),
        route(Method::POST, ARRANGEMENT, ThisPc, arrange::show),
        route(Method::DELETE, ARRANGEMENT, ThisPc, arrange::forget),
        route(Method::GET, MONITORS_QUESTION, ThisPc, arrange::question),
        route(Method::PUT, MONITORS_QUESTION, ThisPc, arrange::answer),
        route(Method::GET, "/api/touchscreens", ThisPc, panel::all),
        route(Method::GET, "/api/shown-twice", ThisPc, shown_twice::all),
        route(Method::GET, "/api/shown-by", ThisPc, shown_by::all),
        route(Method::POST, SHOW_HERE, ThisPc, shown_by::here),
        route(Method::PUT, "/api/windows", ThisPc, shown_by::windows),
        route(Method::GET, FIRST_START, ThisPc, first_start::read),
        route(Method::DELETE, FIRST_START, ThisPc, first_start::over),
        route(Method::GET, "/api/rules", ThisPc, rules::all),
        route(Method::POST, "/api/rules/try", ThisPc, rules::try_out),
        route(Method::PUT, DISPLAY_SCREEN, ThisPc, displays::give).and_editors(),
        route(Method::GET, DISPLAY_SITES, ThisPc, sites::of_display),
        route(Method::GET, "/api/web-page", ThisPc, web_page::look),
        route(Method::POST, "/api/displays/name", ThisPc, displays::name),
        route(Method::POST, "/api/displays/pair", ThisPc, pair::display),
        route(Method::DELETE, DISPLAY_KEY, ThisPc, pair::send_away),
        route(Method::POST, DISPLAY_WINDOW, ThisPc, pair::window),
        route(Method::POST, DISPLAY_ADDRESS, ThisPc, pair::address),
        route(Method::PUT, DISPLAY_SETUP, ThisPc, setup::put),
        route(Method::DELETE, DISPLAY_SETUP, ThisPc, setup::end),
        route(Method::GET, "/api/remotes", ThisPc, pair::remotes),
        route(Method::POST, "/api/remotes/pair", ThisPc, pair::remote),
        route(Method::POST, "/api/editors/pair", ThisPc, pair::editor),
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
        route(Method::GET, RUST_PANEL, ThisPc, rust_panel::get),
        route(Method::PUT, RUST_PANEL, ThisPc, rust_panel::put),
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
        route(Method::GET, MARKET_UPDATES, ThisPc, market::updates),
        route(Method::POST, MARKET_UPDATES, ThisPc, market::update),
        route(Method::POST, MARKET_OFFER, ThisPc, market::offer),
        route(Method::POST, MARKET_TRY, ThisPc, market::try_out),
        route(Method::DELETE, MARKET_TRY, ThisPc, market::end_trying),
        route(Method::GET, TRIED, ThisPc, market::tried_now),
        route(Method::GET, TRIED_THEME, ThisPc, market::tried_theme),
        route(Method::GET, TRIED_FILE, ThisPc, market::tried_file),
        route(Method::GET, TRIED_SCRIPT, ThisPc, market::tried_script),
        route(Method::GET, "/api/market-picture", ThisPc, market::picture),
        route(Method::POST, "/api/export", ThisPc, export::make),
        route(Method::GET, "/api/export/{name}", ThisPc, export::fetch),
        route(Method::GET, SEND, ThisPc, send::who),
        route(Method::DELETE, SEND, ThisPc, send::done),
        route(Method::POST, "/api/send/sign-in", ThisPc, send::sign_in),
        route(Method::GET, "/api/send/about", ThisPc, send::about),
        route(Method::POST, "/api/send/look", ThisPc, send::look),
        route(Method::POST, "/api/send/{name}", ThisPc, send::send),
        route(Method::GET, "/api/sent", ThisPc, send::sent),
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
        route(Method::GET, LIBRARY_FILE, Display, library::one).and_editors(),
        route(Method::GET, FONT, Display, fonts::faces).and_editors(),
        route(Method::GET, FONT_FILE, Display, fonts::face).and_editors(),
        route(Method::GET, THEME, Display, display::theme).and_editors(),
        route(Method::GET, THEME_FILE, Display, display::theme_file).and_editors(),
        route(Method::GET, WIDGET_FILE, Display, display::widget_file).and_editors(),
        route(Method::POST, "/api/touch", Display, display::touch),
        route(Method::GET, "/api/panel", Display, panel::fingers),
        route(Method::POST, "/api/setup", Display, setup::tell),
        route(Method::POST, "/api/seen", Display, alerts::seen),
        route(Method::POST, "/api/do", Display, display::command),
        route(
            Method::POST,
            super::search::PATH,
            Display,
            super::search::search,
        ),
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
        route(Method::GET, "/api/values", Display, values::list).and_editors(),
        route(Method::GET, "/api/value-uses", ThisPc, uses::of_value),
        route(Method::GET, "/api/values/now", Display, values::now),
        route(Method::GET, LIVE, Display, live::live).and_editors(),
        route(Method::POST, NAMES, Display, live::names)
            .most(MOST_NAMES)
            .and_editors(),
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
        )
        .and_editors(),
        route(Method::POST, "/api/stream", Display, ticket::ask),
        route(Method::GET, "/api/stream/{ticket}", Anyone, ticket::stream),
        route(Method::GET, HISTORY, Display, history::read).and_editors(),
        route(Method::DELETE, HISTORY, ThisPc, history::clear),
    ]
}

/// What `admit` knows of a route.
#[derive(Clone, Copy)]
struct Rule {
    who: Who,
    edits: bool,
    most: usize,
    path: &'static str,
}

impl Rule {
    fn of(route: &Route) -> Self {
        let Route {
            who,
            edits,
            most,
            path,
            ..
        } = *route;
        Self {
            who,
            edits,
            most,
            path,
        }
    }

    /// Whether the kind of file that is asked for is for another PC that edits. As it is written in the address, so nothing is taken for
    /// another word than it is.
    fn is_for_editors(&self, asked: &str) -> bool {
        let mut kind = self.path.split('/').zip(asked.split('/'));
        let kind = kind.find(|(part, _)| *part == "{kind}");
        kind.is_none_or(|(_, kind)| Kind::named(kind).is_ok_and(Kind::is_for_editors))
    }
}

pub fn router(shared: &Arc<Shared>) -> Router<Arc<Shared>> {
    let router = table().into_iter().fold(Router::new(), |router, route| {
        let rule = (Arc::clone(shared), Rule::of(&route));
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
    (who, edits): (Who, bool),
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
    let caller = given(headers).and_then(|key| displays.who(key));
    if let Some(caller @ Caller::Editor { .. }) = caller {
        // Only what is marked for it, whoever else may call the rest.
        if !edits {
            return Err(Wrong::only_here());
        }
        if !displays.may_edit() {
            let say = "Enable remote editing in Settings › Network on the PC running Sidegrid.";
            return no(StatusCode::FORBIDDEN, "edit-off", say);
        }
        return Ok(Some(caller));
    }
    if who == Who::ThisPc {
        return if is_this_pc(from) {
            let say = "Open this from the Sidegrid app.";
            no(StatusCode::UNAUTHORIZED, "token", say)
        } else if edits && caller.is_none() && given(headers).is_some() {
            // One that was sent away hears that it was.
            if displays.wrong(from) {
                return Err(too_many());
            }
            let say = "PC not paired. Pair it in Screens.";
            no(StatusCode::UNAUTHORIZED, "paired", say)
        } else {
            Err(Wrong::only_here())
        };
    }
    match (caller, who) {
        (Some(caller @ Caller::Display { .. }), Who::Display)
        | (Some(caller @ Caller::Remote { .. }), Who::Control) => Ok(Some(caller)),
        (Some(_), _) => {
            let say = "This is not for a display, or not for a remote.";
            no(StatusCode::FORBIDDEN, "not-yours", say)
        }
        (None, _) if given(headers).is_some() && displays.wrong(from) => Err(too_many()),
        (None, _) => {
            let say = "This display or remote is not paired.";
            no(StatusCode::UNAUTHORIZED, "paired", say)
        }
    }
}

fn too_many() -> Wrong {
    let say = "Too many invalid keys. Try again in a minute.";
    Wrong::new(StatusCode::TOO_MANY_REQUESTS, "wait", say)
}

async fn admit(
    State((shared, rule)): State<(Arc<Shared>, Rule)>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    Extension(way): Extension<Way>,
    request: Request,
    next: Next,
) -> Response {
    let (method, began) = (request.method().clone(), Instant::now());
    let path = rule.path;
    let answer = admitted(&shared, rule, (from.ip(), &way), request, next).await;
    // The route and not the address: names, and what opens a stream, are in that. The log isn't about who reads it.
    if path != LOG {
        let (status, took) = (answer.status().as_u16(), began.elapsed().as_millis());
        log::more(|| format!("{method} {path}: {status}, {took} ms"));
    }
    answer
}

async fn admitted(
    shared: &Arc<Shared>,
    rule: Rule,
    (from, way): (IpAddr, &Way),
    mut request: Request,
    next: Next,
) -> Response {
    let Rule {
        who, edits, most, ..
    } = rule;
    if who == Who::Hook
        && let Some(hook) = hook(shared, from, &request)
    {
        request.extensions_mut().insert(hook);
        return handed(shared, request, most, next).await;
    }
    let who = (who, edits);
    match may(who, from, request.headers(), &way.token, &shared.displays) {
        Ok(None) => {}
        Ok(Some(caller)) => {
            let is_editor = matches!(caller, Caller::Editor { .. });
            if is_editor && !rule.is_for_editors(request.uri().path()) {
                return Wrong::only_here().into_response();
            }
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
    let caller = head.extensions.get::<Caller>().cloned();
    let caller = caller.filter(|caller| matches!(caller, Caller::Editor { .. }));
    match shared.bodies.read(body, most).await {
        // What it sent took its time, and it can have been sent away since.
        Ok(_) if caller.is_some_and(|caller| !shared.displays.still(&caller)) => {
            let say = "Editing access revoked. Pair this PC again.";
            Wrong::new(StatusCode::UNAUTHORIZED, "paired", say).into_response()
        }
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

    /// The address is made up: no test listens beyond this PC.
    #[test]
    fn another_pc_that_edits_is_let_in_by_its_own_key_alone() {
        let name = format!("sidegrid-other-pc-{}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("state")).expect("made");
        let put = |file: &str, doc: serde_json::Value| {
            std::fs::write(root.join("state").join(file), doc.to_string()).expect("written");
        };
        let one = |id: &str, edits: bool| serde_json::json!({ "id": id, "title": id, "key": crate::displays::keys::hash(id), "since": "2026-01-01T00:00:00Z", "edits": edits });
        let all = [one("laptop", true), one("deck", false)];
        put(
            "remotes.json",
            serde_json::json!({ "format": 1, "remotes": all }),
        );
        let settings = |edit: bool| serde_json::json!({ "format": 1, "network": { "edit": edit } });
        put("settings.json", settings(true));
        let store = Arc::new(crate::store::Store::open(&root, "2.0.0"));
        let readings = Arc::new(crate::history::History::open(Arc::clone(&store)));
        let values = crate::values::Values::new(Arc::clone(&store), readings, &[]);
        let displays = Displays::new(store, Arc::clone(&values), 1);
        displays.read();
        values.read_settings();
        let ask = |who: (Who, bool), key: &str| {
            let given = HeaderValue::try_from(format!("Bearer {key}")).expect("a header");
            let headers = [(header::AUTHORIZATION, given)].into_iter().collect();
            let from = "192.168.1.5".parse().expect("an address");
            let let_in = may(who, from, &headers, "secret", &displays);
            let_in.map_err(|wrong| wrong.into_response().status().as_u16())
        };
        let is_editor = |given| matches!(given, Ok(Some(Caller::Editor { .. })));
        for who in [Who::ThisPc, Who::Display] {
            assert!(is_editor(ask((who, true), "laptop")));
        }
        for who in [Who::ThisPc, Who::Display, Who::Control] {
            assert_eq!(ask((who, false), "laptop"), Err(403));
        }
        // Neither the app's token nor a remote's key is one from there, and one that was sent away hears so.
        assert_eq!(ask((Who::ThisPc, true), "deck"), Err(403));
        assert_eq!(ask((Who::ThisPc, true), "secret"), Err(401));
        assert_eq!(ask((Who::ThisPc, false), "secret"), Err(403));
        put("settings.json", settings(false));
        values.read_settings();
        assert_eq!(ask((Who::ThisPc, true), "laptop"), Err(403));
        drop((displays, values));
        let _ = std::fs::remove_dir_all(&root);
    }
}
