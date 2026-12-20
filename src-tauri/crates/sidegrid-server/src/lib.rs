// Sidegrid's dashboard server, the port of the Node server it replaced (_docs/server-contract.md is the spec,
// _docs/server-native.md the notes). `bind` takes the port and prints the start line; `Bound::serve` answers until its
// shutdown future resolves. Every request passes the request guard, then goes to the first route that matches its raw
// pathname, in the Node server's order; anything that is not /api/ is the static build.

pub mod actions;
pub mod agent_usage;
pub mod agents;
pub mod alerts;
pub mod alerts_engine;
pub mod alerts_rules;
pub mod app_icon;
pub mod approvals;
pub mod asset_types;
pub mod assets;
pub mod audio;
pub mod calendar;
pub mod canvases;
pub mod chat_hub;
pub mod claude_sessions;
pub mod config;
pub mod config_guard;
pub mod config_settings;
pub mod connections;
pub mod connector;
pub mod control;
pub mod control_auto;
pub mod control_setup;
pub mod control_store;
pub mod db;
pub mod debug;
pub mod devices;
pub mod env;
pub mod events_mux;
pub mod extras;
pub mod folder_move;
pub mod font_proxy;
pub mod foreground;
pub mod frame_check;
pub mod frame_policy;
pub mod fs_retry;
pub mod guarded_net;
pub mod history;
pub mod history_keys;
pub mod history_store;
pub mod hook_auth;
pub mod http;
pub mod ical;
pub mod infopanel_local;
pub mod integrations;
pub mod js;
pub mod js_date;
pub mod json;
pub mod key_file;
pub mod library;
pub mod locale;
pub mod marketplace;
pub mod media;
pub mod media_session;
pub mod obs;
pub mod obs_control;
pub mod pack_revocation;
pub mod pack_scripts;
pub mod pack_sign;
pub mod pack_trust;
pub mod packages;
pub mod packs;
pub mod peripherals;
pub mod ping;
pub mod proxy;
pub mod qa_channel;
pub mod qa_images;
pub mod qa_mcp;
pub mod qa_notes;
pub mod request_guard;
pub mod security_headers;
mod set_aside;
pub mod snmp;
pub mod sse;
pub mod static_files;
pub mod steam;
#[cfg(test)]
mod stop_tests;
mod stopping;
pub mod store;
mod store_folder;
pub mod streamdeck;
pub mod streaming;
pub mod studio_prefs;
pub mod supervisor;
pub mod svg_sanitize;
#[cfg(test)]
mod test_net;
pub mod themely_keys;
pub mod touch_hub;
pub mod twitch;
pub mod vault;
pub mod weather;
pub mod widget_keys;
/// Which built-in widget settings the server reads (generated from the widgets' meta.ts by tools/widgets/generate.mjs).
#[path = "widget_roles.generated.rs"]
pub mod widget_roles;
pub mod widget_sign;
pub mod widgets;
pub mod youtube;

use std::future::{Future, IntoFuture};
use std::net::{SocketAddr, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use axum::body::Body;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderValue, Method, Response, Version};
use serde_json::json;
use tokio::sync::watch;
use tower_http::catch_panic::CatchPanicLayer;

use crate::agent_usage::AgentUsage;
use crate::agents::{Agents, Sources};
use crate::alerts::{Alerts, Options as AlertsOptions};
use crate::assets::Assets;
use crate::audio::Audio;
use crate::canvases::{CanvasStore, Sweeper};
use crate::config::ConfigStore;
use crate::control_store::Control;
use crate::debug::Debug;
use crate::devices::Devices;
use crate::extras::Extras;
use crate::history::History;
use crate::http::Req;
use crate::library::LibraryStore;
use crate::marketplace::Marketplace;
use crate::packages::Packages;
use crate::packs::Packs;
use crate::ping::Ping;
use crate::request_guard::{config_write_refusal, remote_edit_refusal, RequestGuard};
use crate::stopping::REQUESTS;
use crate::streamdeck::StreamDeck;
use crate::studio_prefs::StudioPrefs;
use crate::weather::Weather;
use crate::widgets::Widgets;

pub use crate::stopping::Stopping;

/// The health route's app id, what the desktop app matches on (it still knows an older server's `infopanel-dashboard`).
pub const APP_ID: &str = "sidegrid";
/// The config version this build's studio writes (`CONFIG_VERSION` in src/lib/layout.ts, kept equal by
/// tests/lib/layout.test.ts): a saved config below it is updated, after a backup, the next time the studio opens.
pub const CONFIG_VERSION: u32 = 21;
const MAX_STUDIO_PREFS_BYTES: usize = 16 * 1024;

/// Whether `path` is a route family's root or anything under it.
fn is_family(path: &str, root: &str) -> bool {
    path == root || path.strip_prefix(root).is_some_and(|rest| rest.starts_with('/'))
}

/// What the server runs with: the same inputs as the Node server's environment.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// The listen address as given (HOST): an IP or a name; it also feeds the Host allowlist.
    pub host: String,
    /// 0: the OS picks.
    pub port: u16,
    pub allowed_hosts: Vec<String>,
    pub allow_remote_edit: bool,
    pub allow_remote_upload: bool,
    /// The action runner (actions.rs): touch actions may run approved commands. Off unless ACTION_RUNNER=on (or the app's
    /// Settings > Actions switch).
    pub action_runner: bool,
    /// OBS's go live and stop (obs_control.rs `stream`): off unless OBS_STREAM_CONTROL=on (or the app's Settings switch).
    pub obs_stream: bool,
    /// The agents whose permission requests the app's prompt window may answer (approvals.rs): none unless AGENT_APPROVALS names them
    /// (or the app's Settings > Coding agents switches).
    pub agent_approvals: Vec<String>,
    /// The key the approvals' answers are signed with (hook_auth.rs); None: this user's own (`key_file::key_file`). Tests
    /// give a scratch one.
    pub agent_key_file: Option<PathBuf>,
    pub dist: PathBuf,
    pub data_dir: PathBuf,
    pub infopanel_dir: PathBuf,
    pub debug: bool,
    /// What GET /api/health reports.
    pub version: String,
}

impl ServerConfig {
    /// The config from the environment, with its defaults. The build defaults to `./dist`.
    pub fn from_env() -> Result<Self, String> {
        let flag = |name: &str| std::env::var(name).is_ok_and(|v| v == "1");
        let switch = |name: &str| std::env::var(name).is_ok_and(|v| v == "1" || v == "on");
        Ok(Self {
            host: env::non_empty("HOST").unwrap_or_else(|| "127.0.0.1".into()),
            port: env::parse_port(std::env::var("PORT").ok().as_deref())?,
            allowed_hosts: request_guard::parse_allowed_hosts(std::env::var("ALLOWED_HOSTS").ok().as_deref()),
            allow_remote_edit: flag("ALLOW_REMOTE_EDIT"),
            allow_remote_upload: flag("ALLOW_REMOTE_UPLOAD"),
            action_runner: switch("ACTION_RUNNER"),
            obs_stream: switch("OBS_STREAM_CONTROL"),
            agent_approvals: approvals::parse_agents(std::env::var("AGENT_APPROVALS").ok().as_deref()),
            agent_key_file: None,
            dist: env::non_empty("DASHBOARD_DIST").map_or_else(|| env::resolve("dist"), |d| env::resolve(&d)),
            data_dir: env::non_empty("DASHBOARD_DATA_DIR").map_or_else(env::default_data_dir, |d| env::resolve(&d)),
            infopanel_dir: env::infopanel_dir(),
            debug: flag("DASHBOARD_DEBUG"),
            version: env::version(),
        })
    }

    pub fn config_file(&self) -> PathBuf {
        self.data_dir.join("config.json")
    }
}

/// Why the server could not start. The messages carry the substrings the app looks for (`listen EADDRINUSE`,
/// `listen EACCES`), as Node's do.
#[derive(Debug)]
pub enum StartError {
    AddrInUse(String),
    Access(String),
    Other(String),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AddrInUse(at) => write!(f, "Error: listen EADDRINUSE: address already in use {at}"),
            Self::Access(at) => write!(f, "Error: listen EACCES: permission denied {at}"),
            Self::Other(message) => write!(f, "Error: {message}"),
        }
    }
}

impl std::error::Error for StartError {}

/// The shared state the handlers read.
pub struct App {
    pub cfg: ServerConfig,
    guard: RequestGuard,
    started: Instant,
    pub debug: Arc<Debug>,
    pub config: Arc<ConfigStore>,
    pub control: Arc<Control>,
    pub alerts: Arc<Alerts>,
    pub extras: Arc<Extras>,
    /// The port the server listens on (the real one when the config asked for 0).
    pub port: u16,
    pub audio: Arc<Audio>,
    pub streamdeck: Arc<StreamDeck>,
    pub agents: Agents,
    pub assets: Assets,
    pub packs: Packs,
    pub widgets: Arc<Widgets>,
    /// Widget and theme packages in the new format (packages.rs, docs/package-format.md).
    pub packages: Packages,
    /// Themely's signed catalog and installs from it (marketplace.rs).
    pub marketplace: Marketplace,
    /// Package connections: the user's servers a widget's `sources` reach, their secrets sealed (connections.rs, vault.rs).
    pub connections: crate::connections::Connections,
    /// Package connectors: a widget's own server-side JavaScript, run in QuickJS (connector.rs).
    pub connectors: crate::connector::Connectors,
    /// This App, for work that must own it (a connector's run on a blocking thread); set once it is shared.
    me: std::sync::OnceLock<std::sync::Weak<App>>,
    pub weather: Arc<Weather>,
    pub ping: Arc<Ping>,
    /// What Windows says is playing (media_session.rs).
    pub media_session: Arc<media_session::MediaSession>,
    /// Device batteries (the ported batterymon core; Windows-only, off by default).
    pub devices: Arc<Devices>,
    /// Steam, read for the connected account (steam/).
    pub steam: Arc<steam::Steam>,
    /// studio.db (db.rs); None when no database could be opened, and the server runs without it.
    pub db: Option<Arc<db::Db>>,
    /// The sensor history recorder and its routes (history.rs).
    pub history: Arc<History>,
    pub canvases: Arc<CanvasStore>,
    pub library: LibraryStore,
    /// The action runner's approvals, test mode and log (actions.rs).
    pub actions: actions::Actions,
    /// The agents' permission requests waiting for the panel (approvals.rs).
    pub approvals: approvals::Approvals,
    /// Widget QA's notes in the data folder, for a built `?qa` page (qa_notes.rs).
    pub qa_notes: qa_notes::QaNotes,
    /// Widget QA's channel to a Claude Code session: the inbox, the page's relay and the proposals (qa_channel.rs, qa_mcp.rs).
    pub qa_channel: qa_channel::QaChannel,
    /// Widget QA's images in the data folder, by content hash (qa_images.rs).
    pub qa_images: qa_images::QaImages,
    prefs: StudioPrefs,
    pub shutdown: watch::Receiver<bool>,
}

impl App {
    /// This App as an owner (None once it is being dropped).
    pub fn me(&self) -> Option<Arc<App>> {
        self.me.get().and_then(std::sync::Weak::upgrade)
    }
}

impl App {
    /// The 403 (JSON) for a config write from another machine while ALLOW_REMOTE_EDIT is off.
    pub fn refuse_remote_edit(&self, req: &Req) -> Option<Response<Body>> {
        let refusal = remote_edit_refusal(Some(&req.peer), self.cfg.allow_remote_edit)?;
        Some(http::json(refusal.status, &json!({ "error": refusal.message })))
    }
}

/// How long a stop waits for alerts.json's last write (inside the desktop app's 5 s stop).
const ALERTS_STOP_LIMIT: std::time::Duration = std::time::Duration::from_secs(2);

/// How long a stop waits for open requests before it writes what it holds (`save_early`).
const SAVE_EARLY: std::time::Duration = std::time::Duration::from_secs(1);
const EARLY_SAVE: &str = "early save";

/// A server with its port taken, not yet answering.
pub struct Bound {
    listener: tokio::net::TcpListener,
    app: Arc<App>,
    stop: watch::Sender<bool>,
    stopping: Stopping,
}

fn listen_socket(addr: SocketAddr) -> std::io::Result<std::net::TcpListener> {
    use socket2::{Domain, Socket, Type};
    let socket = Socket::new(Domain::for_address(addr), Type::STREAM, None)?;
    if addr.is_ipv6() {
        // `::` takes IPv4 too, as Node's listen does.
        socket.set_only_v6(false)?;
    }
    #[cfg(not(windows))]
    socket.set_reuse_address(true)?;
    socket.bind(&addr.into())?;
    socket.listen(511)?;
    socket.set_nonblocking(true)?;
    Ok(socket.into())
}

/// Takes the port, loads the data folder and prints the start line (stdout), as the Node server did on listen.
pub async fn bind(cfg: ServerConfig) -> Result<Bound, StartError> {
    bind_inner(cfg, std::env::home_dir().unwrap_or_else(|| PathBuf::from(".")), true, None).await
}

/// `bind` with the user's home (where `.claude` and `.codex` are read) given, so a test never reads the real one. It does
/// not start the audio backends either: a test never reads or writes this PC's audio devices or Wave Link.
pub async fn bind_with_home(cfg: ServerConfig, home: PathBuf) -> Result<Bound, StartError> {
    bind_inner(cfg, home, false, None).await
}

/// Weak handles on the parts of one server generation, so a test can check that a stopped server, or one whose start
/// failed, has let go of all of them. It only records: the server runs the same with or without one, and the app never
/// passes one.
#[doc(hidden)]
#[derive(Default)]
pub struct Probe {
    parts: std::sync::Mutex<Vec<(&'static str, std::sync::Weak<dyn std::any::Any + Send + Sync>)>>,
    saves: Arc<std::sync::atomic::AtomicUsize>,
    /// How many times each named hook reached its target.
    hooks: std::sync::Mutex<std::collections::BTreeMap<&'static str, Arc<std::sync::atomic::AtomicUsize>>>,
}

impl Probe {
    fn add<T: Send + Sync + 'static>(&self, name: &'static str, part: &Arc<T>) {
        let weak = Arc::downgrade(part);
        let weak: std::sync::Weak<dyn std::any::Any + Send + Sync> = weak;
        self.parts.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((name, weak));
    }

    /// The parts recorded so far.
    pub fn names(&self) -> Vec<&'static str> {
        self.parts.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().map(|(name, _)| *name).collect()
    }

    /// The recorded parts something still owns.
    pub fn alive(&self) -> Vec<&'static str> {
        let parts = self.parts.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        parts.iter().filter(|(_, weak)| weak.strong_count() > 0).map(|(name, _)| *name).collect()
    }

    /// How many times each hook reached its target, by name.
    pub fn hook_calls(&self) -> std::collections::BTreeMap<&'static str, usize> {
        let hooks = self.hooks.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        hooks.iter().map(|(name, n)| (*name, n.load(std::sync::atomic::Ordering::SeqCst))).collect()
    }

    fn counter(&self, name: &'static str) -> Arc<std::sync::atomic::AtomicUsize> {
        let mut hooks = self.hooks.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::clone(hooks.entry(name).or_default())
    }

    /// How many times this generation's config store ran its after-save hooks.
    pub fn saves(&self) -> usize {
        self.saves.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// `bind_with_home`, recording the generation's parts in `probe` (tests only).
#[doc(hidden)]
pub async fn bind_probed(cfg: ServerConfig, home: PathBuf, probe: &Probe) -> Result<Bound, StartError> {
    bind_inner(cfg, home, false, Some(probe)).await
}

/// A probe's count of the calls of hook `name` (None without a probe).
type Calls = Option<Arc<std::sync::atomic::AtomicUsize>>;

fn calls(probe: Option<&Probe>, name: &'static str) -> Calls {
    probe.map(|probe| probe.counter(name))
}

fn count(calls: &Calls) {
    if let Some(n) = calls {
        n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// A hook that calls `f` on `target` while something else still owns it, for a target that owns the store the hook is
/// registered on: a strong hook there is a cycle that keeps a stopped server generation alive (F-017). The target
/// must have a strong owner for the server's life (an `App` field), or the hook stops reaching it.
fn weak_hook<T: Send + Sync + 'static>(
    probe: Option<&Probe>,
    name: &'static str,
    target: &Arc<T>,
    f: impl Fn(&T) + Send + Sync + 'static,
) -> impl Fn() + Send + Sync + 'static {
    let (target, calls) = (Arc::downgrade(target), calls(probe, name));
    move || {
        if let Some(target) = target.upgrade() {
            count(&calls);
            f(&target);
        }
    }
}

/// Records `part` in `probe`, when there is one.
fn note<T: Send + Sync + 'static>(probe: Option<&Probe>, name: &'static str, part: &Arc<T>) {
    if let Some(probe) = probe {
        probe.add(name, part);
    }
}

/// How long a stop or a failed start waits for every task of the generation to let go of it.
const QUIESCE_LIMIT: std::time::Duration = std::time::Duration::from_secs(2);

/// A stop slower than this says in the log which part of it took the time (the desktop app drops a server after 5 s).
const SLOW_STOP: std::time::Duration = std::time::Duration::from_secs(1);

/// What a slow stop logs, or `None` for one within `SLOW_STOP`: how long open requests took to end, the last writes to
/// finish and the tasks to let go.
fn slow_stop(requests: std::time::Duration, writes: std::time::Duration, tasks: std::time::Duration) -> Option<String> {
    let total = requests + writes + tasks;
    (total > SLOW_STOP).then(|| {
        let [total, requests, writes, tasks] = [total, requests, writes, tasks].map(|d| d.as_millis());
        format!("the server took {total} ms to stop: {requests} ms for open requests, {writes} ms for the last writes, {tasks} ms for its tasks")
    })
}

/// Waits until nothing holds the generation's shutdown receiver any more (its tasks, streams and parts are gone).
async fn quiesce(stop: &watch::Sender<bool>) {
    if tokio::time::timeout(QUIESCE_LIMIT, stop.closed()).await.is_err() {
        log::warn!(target: "server", "a stopped server is still referenced {} ms after its stop", QUIESCE_LIMIT.as_millis());
    }
}

async fn bind_inner(cfg: ServerConfig, home: PathBuf, live_audio: bool, probe: Option<&Probe>) -> Result<Bound, StartError> {
    std::fs::create_dir_all(&cfg.data_dir).map_err(|e| StartError::Other(format!("{}: {e}", cfg.data_dir.display())))?;
    let config = ConfigStore::load(&cfg.config_file());
    note(probe, "config", &config);
    if let Some(probe) = probe {
        let saves = Arc::clone(&probe.saves);
        config.on_saved(move || {
            saves.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        });
    }
    let prefs = StudioPrefs::load(&cfg.data_dir.join("studio-prefs.json"));

    let at = format!("{}:{}", cfg.host, cfg.port);
    let addr = (cfg.host.as_str(), cfg.port)
        .to_socket_addrs()
        .ok()
        .and_then(|mut addrs| addrs.next())
        .ok_or_else(|| StartError::Other(format!("getaddrinfo ENOTFOUND {}", cfg.host)))?;
    let listener = listen_socket(addr).and_then(tokio::net::TcpListener::from_std).map_err(|e| match e.kind() {
        std::io::ErrorKind::AddrInUse => StartError::AddrInUse(at.clone()),
        std::io::ErrorKind::PermissionDenied => StartError::Access(at.clone()),
        _ => StartError::Other(format!("listen {e} {at}")),
    })?;
    let port = listener.local_addr().map_err(|e| StartError::Other(e.to_string()))?.port();

    let (stop, shutdown) = watch::channel(false);
    // Everything after the port: a failure there stops what already started and waits for it before returning.
    let built = build(cfg, home, live_audio, probe, config, prefs, port, shutdown).await;
    let app = match built {
        Ok(app) => Arc::new(app),
        Err(e) => {
            // What started already stops with the generation's signal; nothing is left behind (F-017).
            let _ = stop.send(true);
            quiesce(&stop).await;
            return Err(e);
        }
    };
    note(probe, "app", &app);
    let _ = app.me.set(Arc::downgrade(&app));
    // Themely updates for what was installed from the marketplace (marketplace.rs), in a server that runs its backends.
    if live_audio {
        marketplace::start_updates(Arc::clone(&app));
    }
    Ok(Bound { listener, app, stop, stopping: Stopping::default() })
}

/// The server's parts once the port is taken: the stores, the engines and their tasks (stopped by `shutdown`).
#[allow(clippy::too_many_arguments)]
async fn build(
    cfg: ServerConfig,
    home: PathBuf,
    live_audio: bool,
    probe: Option<&Probe>,
    config: Arc<ConfigStore>,
    prefs: StudioPrefs,
    port: u16,
    shutdown: watch::Receiver<bool>,
) -> Result<App, StartError> {
    let machine_name = sysinfo::System::host_name().unwrap_or_default();
    let guard = RequestGuard::new(&cfg.host, &cfg.allowed_hosts, &machine_name);
    let debug = Debug::new(cfg.debug);
    debug.start_sampler(shutdown.clone());
    let control = Control::new(cfg.data_dir.join("control.json"), config::now_ms(), {
        let config = Arc::clone(&config);
        move || config.read()
    });
    // After every config save, as the Node server's saveConfig did.
    note(probe, "control", &control);
    config.on_saved(weak_hook(probe, "control", &control, Control::config_changed));
    control_store::start_tick(Arc::clone(&control), shutdown.clone());
    foreground::start(Arc::clone(&control), shutdown.clone());
    // The alert engine reads the Data API for the rules' sensors; re-reads the rules after control has on a save.
    let alerts = Alerts::new(AlertsOptions::live(cfg.data_dir.join("alerts.json"), Arc::clone(&control), shutdown.clone(), {
        let config = Arc::clone(&config);
        move || config.read()
    }));
    note(probe, "alerts", &alerts);
    alerts.start(&shutdown);
    config.on_saved(weak_hook(probe, "alerts", &alerts, Alerts::config_changed));
    // The coding agents: hook posts, Claude Code's session files and the transcripts' token use.
    let agents = Agents::new(
        Sources {
            usage: Arc::new(AgentUsage::new(&home)),
            claude_sessions: Box::new({
                let home = home.clone();
                move || claude_sessions::read_claude_sessions(&home, &claude_sessions::is_alive)
            }),
            now: Box::new(|| config::now_ms() as f64),
        },
        agents::PUBLISH_THROTTLE,
    );
    // The OBS connection and the calendar refresh.
    // A server that does not run its backends (a test) is given a Twitch and a Google it cannot reach.
    let twitch = if live_audio { twitch::auth::Endpoints::twitch() } else { twitch::auth::Endpoints::offline() };
    let google = if live_audio { youtube::auth::Endpoints::google() } else { youtube::auth::Endpoints::offline() };
    let extras = Extras::new(&cfg.data_dir.join("integrations.json"), twitch, google, {
        let agents = agents.clone();
        move || agents.state()
    })
    .map_err(StartError::Other)?;
    note(probe, "agents", &agents.probe());
    note(probe, "extras", &extras);
    note(probe, "integrations", &extras.integrations);
    note(probe, "obs", extras.obs());
    note(probe, "calendar", extras.calendar());
    note(probe, "twitch", extras.twitch());
    note(probe, "youtube", extras.youtube());
    agents.set_on_change(weak_hook(probe, "extras (agents)", &extras, Extras::publish));
    extras.start(&shutdown);
    agents.start(&shutdown);
    // Windows' audio and Wave Link, for the mixer.
    let audio = Audio::new(if live_audio { audio::local_ws_info() } else { None });
    if live_audio {
        audio.start(&shutdown);
    }
    // The Stream Deck app's virtual decks; a server that does not run its backends (a test) never reaches the real app.
    let endpoint = if live_audio { streamdeck::Endpoint::Local } else { streamdeck::Endpoint::Offline };
    let streamdeck = StreamDeck::new(Arc::clone(&extras.integrations), endpoint);
    note(probe, "streamdeck", &streamdeck);
    streamdeck.start(&shutdown);
    let canvases = Arc::new(CanvasStore::new(&cfg.data_dir.join("canvases")));
    // Canvas files the config no longer references: at start and after saves, off the request that triggered it.
    let sweeper = Sweeper::new(Arc::clone(&canvases), cfg.config_file());
    note(probe, "sweeper", &sweeper);
    // Strong: the hook is the Sweeper's only owner, and it holds the canvas store and a path, not the config store.
    config.on_saved({
        let (sweeper, calls) = (Arc::clone(&sweeper), calls(probe, "sweeper"));
        move || {
            count(&calls);
            sweeper.trigger();
        }
    });
    sweeper.trigger();
    let assets = Assets::new(cfg.data_dir.join("assets"), cfg.allow_remote_upload);
    // Themely's signing keys, from its root-signed key list (themely_keys.rs): the catalog, the revoke list and package statements.
    let themely_keys = Arc::new(themely_keys::ThemelyKeys::new(&cfg.data_dir, live_audio));
    themely_keys.start(&shutdown);
    let packs = Packs::new(
        cfg.data_dir.join("packs"),
        cfg.allow_remote_upload,
        widget_keys::KeyStore::new(&cfg.data_dir),
        Arc::clone(&themely_keys),
    );
    packs.revocations.start(&shutdown, live_audio);
    let widgets = Arc::new(Widgets::new(cfg.data_dir.join("widgets"), widget_keys::KeyStore::new(&cfg.data_dir), cfg.allow_remote_upload));
    let packages = Packages::new(&cfg.data_dir, widget_keys::KeyStore::new(&cfg.data_dir), cfg.allow_remote_upload);
    let marketplace = Marketplace::new(&cfg.data_dir, themely_keys);
    // what a package is checked against is whole from here: a set-aside copy is put back only when Themely is known not to have pulled it
    if marketplace.record_known() {
        packages.recover(&packages.ring_with(&marketplace));
    }
    let connections = crate::connections::Connections::new(&cfg.data_dir);
    let connectors = crate::connector::Connectors::new(&cfg.data_dir);
    // Weather by place: the places the stored recipe placements reference, read again after every save. A server that does not
    // run its backends (a test) is given a provider it cannot reach, unless a debug build names a fake one (WEATHER_BASE_URL).
    let endpoints = weather::Endpoints::from_env(live_audio).map_err(StartError::Other)?;
    let weather = Weather::new(Weather::enabled_from_env(), endpoints, weather::Limits::default(), {
        let (config, widgets) = (Arc::clone(&config), Arc::clone(&widgets));
        move || {
            config
                .read()
                .map(|c| weather::referenced_places(&c, &|id| widgets.recipe_json(id), weather::Limits::default().places_max))
                .unwrap_or_default()
        }
    });
    note(probe, "weather", &weather);
    config.on_saved(weak_hook(probe, "weather", &weather, Weather::reconfigure));
    weather.start(&shutdown);
    // Ping: the hosts the stored Ping placements name, read again after every save (and probed only while one does).
    let ping = Ping::new(Ping::enabled_from_env(), {
        let config = Arc::clone(&config);
        move || config.read().map(|c| ping::referenced_targets(&c, ping::TARGETS_MAX)).unwrap_or_default()
    });
    note(probe, "ping", &ping);
    config.on_saved(weak_hook(probe, "ping", &ping, Ping::reconfigure));
    ping.start(&shutdown);
    // Now playing from Windows' media controls; a server bound with `bind_with_home` (a test) never reads this PC's session.
    let media_session = media_session::MediaSession::new(media_session::MediaSession::enabled_from_env());
    media_session.start(live_audio, &shutdown);
    // Device batteries: the ported batterymon core polls wireless peripherals. The task always runs; it polls while
    // the integrations' `peripherals.enabled` is on (read live, so a save takes effect without a restart) and
    // DEVICE_BATTERIES does not force the source off. A server bound with `bind_with_home` (a test) never polls this
    // PC's devices, like it never starts the audio backends.
    let devices = Devices::new(Devices::enabled_from_env(), live_audio, {
        let integrations = Arc::clone(&extras.integrations);
        move || integrations.get().peripherals.opts()
    });
    devices.start(&shutdown);
    // A saved peripherals section (the master switch included) is polled with at once.
    note(probe, "devices", &devices);
    extras.integrations.subscribe({
        let (devices, calls) = (Arc::downgrade(&devices), calls(probe, "devices (integrations)"));
        move |next, prev| {
            let Some(devices) = devices.upgrade() else { return };
            count(&calls);
            if next.peripherals != prev.peripherals {
                devices.reconfigure();
            }
        }
    });
    // Sensor history in studio.db: the keys the stored graphs and alert rules read, read again after every save. A file that
    // can't be opened leaves the server running without it.
    let db = db::Db::open(&cfg.data_dir).await.map(Arc::new);
    // Steam: the connected account's readings while a stored placement reads them (the config read again after every save, the
    // connection after every integrations change). A server that does not run its backends (a test) is given a Steam it cannot
    // reach, unless a debug build names a fake one (STEAM_BASE_URL), and never reads this PC's Steam client.
    let steam = steam::Steam::new(steam::Options {
        enabled: steam::Steam::enabled_from_env(),
        endpoints: steam::Endpoints::from_env(live_audio).map_err(StartError::Other)?,
        spacing: steam::SPACING,
        credentials: Box::new({
            let integrations = Arc::clone(&extras.integrations);
            move || steam::credentials_of(&integrations.get().steam)
        }),
        wanted: Box::new({
            let config = Arc::clone(&config);
            move || config.read().is_some_and(|c| steam::referenced(&c))
        }),
        detect: Box::new(if live_audio { steam::steamid::detect } else { steam::steamid::Detected::default }),
        db: db.clone(),
    });
    note(probe, "steam", &steam);
    config.on_saved(weak_hook(probe, "steam", &steam, |steam: &steam::Steam| steam.reconfigure()));
    extras.integrations.subscribe({
        let (steam, calls) = (Arc::downgrade(&steam), calls(probe, "steam (integrations)"));
        move |next, prev| {
            let Some(steam) = steam.upgrade() else { return };
            count(&calls);
            if next.steam != prev.steam {
                steam.reconfigure();
            }
        }
    });
    steam.start(&shutdown);
    let history = History::new(
        db.clone().map(history_store::Store::new),
        history::Options {
            read_config: Box::new({
                let config = Arc::clone(&config);
                move || config.read()
            }),
            canvas_of: Box::new({
                let canvases = Arc::clone(&canvases);
                move |id| canvases.get(id).and_then(|text| json::parse(&text))
            }),
            sources: vec![
                (
                    weather::NAMESPACE,
                    Box::new({
                        let weather = Arc::clone(&weather);
                        move || weather.readings()
                    }),
                ),
                (
                    devices::NAMESPACE,
                    Box::new({
                        let devices = Arc::clone(&devices);
                        move || devices.readings()
                    }),
                ),
                (
                    ping::NAMESPACE,
                    Box::new({
                        let ping = Arc::clone(&ping);
                        move || ping.readings()
                    }),
                ),
                (
                    steam::NAMESPACE,
                    Box::new({
                        let steam = Arc::clone(&steam);
                        move || steam.readings()
                    }),
                ),
            ],
            // A server that does not run its backends (a test) opens no Data API stream for history: a test's fake Data API
            // sees the alert engine's streams only. Its own namespaces are still recorded.
            connect: if live_audio {
                let shutdown = shutdown.clone();
                Arc::new(move |url: &str, on_event| alerts::sse_connect(url, on_event, shutdown.clone()))
            } else {
                Arc::new(|_: &str, _| alerts::StreamHandle::none())
            },
            now: Box::new(config::now_ms),
        },
    );
    note(probe, "history", &history);
    config.on_saved(weak_hook(probe, "history", &history, History::reconfigure));
    history.start(&shutdown);
    let library = LibraryStore::new(cfg.data_dir.join("library"));
    let actions = actions::Actions::new(cfg.data_dir.clone());
    // Widget QA's notes and images: the data folder's, or under `npm run dev` the repo's that the dev page writes (tools/start.mjs `--dev`)
    let (qa_notes_dev, qa_images_dev) =
        (env::non_empty(qa_notes::DEV_ENV).map(|f| env::resolve(&f)), env::non_empty(qa_images::DEV_ENV).map(|d| env::resolve(&d)));
    let qa_notes = qa_notes_dev.clone().map_or_else(|| qa_notes::QaNotes::new(&cfg.data_dir), qa_notes::QaNotes::at);
    let qa_channel = qa_channel::QaChannel::new(&cfg.data_dir);
    let qa_images = qa_images_dev.clone().map_or_else(|| qa_images::QaImages::new(&cfg.data_dir), qa_images::QaImages::at);
    let approvals = approvals::Approvals::new(
        cfg.agent_approvals.clone(),
        approvals::WAIT,
        cfg.data_dir.clone(),
        cfg.agent_key_file.clone().unwrap_or_else(key_file::key_file),
    );
    println!("Sidegrid on http://{}:{port} (config: {})", cfg.host, cfg.config_file().display());
    if cfg.debug {
        println!("[debug] DASHBOARD_DEBUG=1: logging requests and SSE clients; stats at /api/debug/stats");
        for (what, at) in [("notes", &qa_notes_dev), ("images", &qa_images_dev)] {
            if let Some(at) = at {
                println!("[debug] Widget QA {what}: {} (the dev page's)", at.display());
            }
        }
    }
    let app = App {
        cfg,
        guard,
        started: Instant::now(),
        debug,
        config,
        control,
        alerts,
        extras,
        port,
        audio,
        streamdeck,
        agents,
        assets,
        packs,
        widgets,
        packages,
        marketplace,
        connections,
        connectors,
        me: std::sync::OnceLock::new(),
        weather,
        ping,
        media_session,
        devices,
        steam,
        db,
        history,
        canvases,
        library,
        actions,
        approvals,
        qa_notes,
        qa_channel,
        qa_images,
        prefs,
        shutdown,
    };
    Ok(app)
}

impl Bound {
    pub fn port(&self) -> u16 {
        self.listener.local_addr().map_or(0, |a| a.port())
    }

    /// The agents' permission requests, read and answered in-process by the desktop app's prompt window (approvals.rs).
    pub fn approvals(&self) -> approvals::Approvals {
        self.app.approvals.clone()
    }

    /// Widget QA's Claude channel (qa_channel.rs): the desktop app sets its QA window as the channel's host, and a test sets how long
    /// a relayed call waits.
    pub fn qa_channel(&self) -> &qa_channel::QaChannel {
        &self.app.qa_channel
    }

    /// How far this server's stop has come, for a host that gives up waiting for it (native.rs).
    pub fn stopping(&self) -> Stopping {
        self.stopping.clone()
    }

    /// Answers until `shutdown` resolves, then ends the event streams and lets open requests finish.
    pub async fn serve(self, shutdown: impl Future<Output = ()> + Send + 'static) {
        let _ = self.serve_until_stopped(shutdown).await;
    }

    /// `serve`, saying whether everything was saved on the way out (`save_early` for a slow request): after the last request the alert engine takes no more
    /// events and writes the history its debounce still held (for at most `ALERTS_STOP_LIMIT`) while the sensor history
    /// closes studio.db, and the return waits (for at most `QUIESCE_LIMIT`) until every task of the server has ended and
    /// its parts are freed. An error names what was not saved.
    pub async fn serve_until_stopped(self, shutdown: impl Future<Output = ()> + Send + 'static) -> Result<(), String> {
        let router = axum::Router::new()
            .fallback(dispatch)
            .layer(CatchPanicLayer::custom(|_| {
                log::error!(target: "server", "a request handler panicked");
                http::text(500, "internal error")
            }))
            .with_state(Arc::clone(&self.app));
        let stop = Arc::new(self.stop);
        let asked = Arc::new(std::sync::OnceLock::new());
        let stopping = self.stopping;
        let signal = {
            let (stop, asked, stopping) = (Arc::clone(&stop), Arc::clone(&asked), stopping.clone());
            async move {
                shutdown.await;
                let _ = asked.set(std::time::Instant::now());
                stopping.begin(REQUESTS);
                let _ = stop.send(true);
            }
        };
        let service = router.into_make_service_with_connect_info::<SocketAddr>();
        tokio::select! {
            served = axum::serve(self.listener, service).with_graceful_shutdown(signal).into_future() => if let Err(e) = served {
                log::error!(target: "server", "server failed: {e}");
            },
            () = save_early(&self.app, stop.subscribe(), &stopping) => {}
        }
        stopping.end(REQUESTS);
        stopping.end(EARLY_SAVE);
        let drained = std::time::Instant::now();
        // At once and side by side: the alert history's last write (at most ALERTS_STOP_LIMIT), and the last readings
        // written, the WAL checkpointed and studio.db closed. A slow alerts write never eats into the close's share of a
        // desktop stop's 5 s (native.rs STOP_TIMEOUT), after which the server is dropped.
        let alerts = async {
            let written = stopping.during("alerts write", self.app.alerts.shutdown(ALERTS_STOP_LIMIT)).await;
            written.inspect_err(|_| stopping.failed("alerts write"))
        };
        let (alerts, ()) = tokio::join!(alerts, self.app.history.stop(&stopping));
        let written = std::time::Instant::now();
        // Last, once nothing produces any more: the generation is let go of, and freed once its tasks have ended.
        drop(self.app);
        stopping.during("tasks ending", quiesce(&stop)).await;
        // A server that failed was never asked to stop: there is no wait for its requests to tell.
        let requests = asked.get().map_or(std::time::Duration::ZERO, |at| drained.duration_since(*at));
        if let Some(line) = slow_stop(requests, written - drained, written.elapsed()) {
            log::warn!(target: "server", "{line} ({stopping})");
        }
        alerts
    }
}

/// Once a stop has waited `SAVE_EARLY` for open requests, writes the alerts and readings it holds, and closes nothing: a request that never
/// ends has the server dropped at the host's limit, before the last writes. Never resolves: the requests end the wait.
async fn save_early(app: &App, mut stop: watch::Receiver<bool>, stopping: &Stopping) {
    if stop.wait_for(|stop| *stop).await.is_ok() {
        tokio::time::sleep(SAVE_EARLY).await;
        let alerts = Arc::clone(&app.alerts);
        // A failed write is logged, and tried again by the last one.
        let alerts = tokio::task::spawn_blocking(move || alerts.save());
        let _ = stopping.during(EARLY_SAVE, async { tokio::join!(alerts, app.history.flush_all()) }).await;
    }
    std::future::pending().await
}

/// Resolves once the server of `stop` is gone. Its connections outlive a drop (native.rs): a request still on its way there must not write
/// into the folder the next server has.
async fn gone(mut stop: watch::Receiver<bool>) {
    while stop.changed().await.is_ok() {}
}

/// The peer address as Node prints it.
fn peer_of(addr: SocketAddr) -> String {
    addr.ip().to_string()
}

async fn dispatch(State(app): State<Arc<App>>, ConnectInfo(peer): ConnectInfo<SocketAddr>, request: Request) -> Response<Body> {
    let (parts, body) = request.into_parts();
    // Node refuses an HTTP/1.1 request without a Host before its handler runs.
    if parts.version == Version::HTTP_11 && !parts.headers.contains_key("host") {
        let mut response = Response::new(http::chunked(""));
        *response.status_mut() = axum::http::StatusCode::BAD_REQUEST;
        response.headers_mut().insert("Connection", HeaderValue::from_static("close"));
        return response;
    }
    let header = |name: &str| http::header(&parts.headers, name);
    if let Some(refusal) =
        app.guard.check(parts.method.as_str(), header("host").as_deref(), header("sec-fetch-site").as_deref(), header("origin").as_deref())
    {
        let mut response = http::text(refusal.status, refusal.message);
        response.headers_mut().insert("Connection", HeaderValue::from_static("close"));
        return response;
    }
    let url = parts.uri.to_string();
    let (path, search) = match url::Url::parse("http://localhost").and_then(|base| base.join(&url)) {
        Ok(u) => (u.path().to_string(), u.query().map_or(String::new(), |q| format!("?{q}"))),
        Err(_) => ("/".into(), String::new()),
    };
    let method = parts.method.clone();
    let req = Req { method: parts.method, headers: parts.headers, peer: peer_of(peer), url: url.clone(), path, search, body };
    let path = req.path.clone();
    let routed = tokio::select! {
        biased;
        () = gone(app.shutdown.clone()) => return http::closing(http::text(503, "the server has stopped")),
        routed = route(&app, req) => routed,
    };
    let response = match routed {
        Ok(response) => response,
        Err(e) => {
            log::error!(target: "server", "{method} {path} failed: {e}");
            http::text(500, "internal error")
        }
    };
    app.debug.log_request(method.as_str(), &url, response)
}

/// What a debug tool's page answers while debug mode is off.
fn debug_tools_off() -> Response<Body> {
    http::text(404, "Turn on debug mode in Settings > Diagnostics, restart the server, and reload to use this page.")
}

/// Whether the request is for Widget QA: `?qa` on any path (the client mounts it from the query alone), or its old address,
/// `/widget-qa` and `?widget-qa`, which the client redirects to `?qa`. A debug tool until it is polished for widget authors; the pack
/// render check's frame is never it.
fn is_qa(path: &str, search: &str) -> bool {
    path == "/widget-qa"
        || url::form_urlencoded::parse(search.trim_start_matches('?').as_bytes()).any(|(key, _)| key == "qa" || key == "widget-qa")
}

/// Whether the request is for the pack render check's page: `?pack-check` on any path (the client mounts it from the query alone).
fn is_pack_check(search: &str) -> bool {
    url::form_urlencoded::parse(search.trim_start_matches('?').as_bytes()).any(|(key, _)| key == "pack-check")
}

/// Whether the request is the one way a build without debug mode opens the render check's page: the
/// studio's hidden iframe for a user pack's render check (`?pack-check`), asked for by a page of this origin. A page opened any other
/// way, a kiosk's among them, gets the same refusal as a debug tool. A browser sends these headers only to localhost or https, and
/// the check fails closed elsewhere.
fn is_pack_check_frame(req: &Req) -> bool {
    is_pack_check(&req.search)
        && req.header("sec-fetch-dest").as_deref() == Some("iframe")
        && req.header("sec-fetch-site").as_deref() == Some("same-origin")
}

async fn route(app: &App, mut req: Req) -> Result<Response<Body>, String> {
    let io = |e: std::io::Error| e.to_string();
    match req.path.as_str() {
        "/api/health" => Ok(health(app, &req)),
        "/events/mux" => Ok(events_mux::handle(app, &req)),
        p if p.starts_with("/events/") => Ok(events_mux::stream_for(app, &req).unwrap_or_else(|| http::empty(404))),
        "/api/server/stats" => Ok(server_stats(app, &req)),
        "/api/debug/stats" => Ok(debug::handle_stats(app, &req)),
        "/api/config" => config::handle_config(app, req).await.map_err(io),
        "/api/config/settings" => config::handle_settings(app, req).await.map_err(io),
        "/api/studio-prefs" => studio_prefs(app, req).await.map_err(io),
        "/api/alerts/history" => Ok(alerts::handle_history(app, &req)),
        "/api/extras" => Ok(extras::handle_extras(app, &req)),
        "/api/audio" => Ok(audio::handle_state(app, &req)),
        "/api/audio/act" => audio::handle_act(app, req).await.map_err(io),
        "/api/obs/act" => obs_control::handle_act(app, req).await.map_err(io),
        "/api/media/act" => media::handle_act(app, req).await.map_err(io),
        "/api/media/art" => Ok(media::handle_art(app, &req)),
        p if is_family(p, "/api/actions") => actions::handle(app, req).await.map_err(io),
        "/api/streamdeck" => Ok(streamdeck::routes::handle_state(app, &req)),
        "/api/streamdeck/icon" => Ok(streamdeck::routes::handle_icon(app, &req)),
        "/api/streamdeck/act" => streamdeck::routes::handle_act(app, req).await.map_err(io),
        "/api/twitch/signin" => twitch::routes::handle_signin(app, req).await.map_err(io),
        "/api/twitch/signout" => twitch::routes::handle_signout(app, req).await.map_err(io),
        "/api/youtube/signin" => youtube::routes::handle_signin(app, req).await.map_err(io),
        "/api/youtube/signout" => youtube::routes::handle_signout(app, req).await.map_err(io),
        "/api/youtube/callback" => youtube::routes::handle_callback(app, req).await.map_err(io),
        "/api/chat" => Ok(twitch::routes::handle_chat(app, &req)),
        "/api/chat/send" => twitch::routes::handle_chat_send(app, req).await.map_err(io),
        "/api/integrations" => extras::handle_integrations(app, req).await.map_err(io),
        "/api/agents/event" | "/api/agents/statusline" => agents::handle(app, req).await.map_err(io),
        "/api/agents/permission" | "/api/agents/requests" | "/api/agents/requests/log" | "/api/agents/answer" => {
            approvals::handle(app, req).await.map_err(io)
        }
        "/api/qa/notes" => qa_notes::handle(app, req).await.map_err(io),
        "/api/qa/inbox" | "/api/qa/events" | "/api/qa/results" | "/api/qa/proposals" | "/api/qa/capture" => {
            qa_channel::handle(app, req).await.map_err(io)
        }
        p if is_family(p, "/api/qa/images") => qa_images::handle(app, req).await.map_err(io),
        "/mcp" => qa_mcp::handle(app, req).await.map_err(io),
        "/api/image-proxy" => proxy::handle(req).await,
        "/api/font-proxy" => font_proxy::handle(app, req).await,
        "/api/frame-check" => frame_check::handle(req).await,
        p if p == "/api/control" || p.starts_with("/api/control/") => Ok(control_store::handle(app, req).await),
        p if is_family(p, "/api/assets") => assets::handle(app, req).await.map_err(io),
        p if is_family(p, "/api/packs") => packs::handle(app, req).await.map_err(io),
        "/api/pack-scripts" => pack_scripts::handle_switch(app, req).await.map_err(io),
        p if is_family(p, "/api/widgets") => widgets::handle(app, req).await.map_err(io),
        p if is_family(p, "/api/packages") => packages::handle(app, req).await.map_err(io),
        p if is_family(p, "/api/marketplace") => marketplace::handle(app, req).await.map_err(io),
        p if is_family(p, "/api/connections") || is_family(p, "/api/sources") => connections::handle(app, req).await.map_err(io),
        "/api/widget-keys" => Ok(widgets::handle_keys(app, &req)),
        p if is_family(p, "/api/weather") => weather::handle(app, req).await.map_err(io),
        p if is_family(p, "/api/steam") => steam::routes::handle(app, req).await.map_err(io),
        p if is_family(p, "/api/devices") => devices::handle(app, req).await.map_err(io),
        p if is_family(p, "/api/history") => history::handle(app, req).await.map_err(io),
        p if is_family(p, "/api/library") => library::handle(app, req).await.map_err(io),
        p if is_family(p, "/api/canvases") => canvases::handle(app, req).await.map_err(io),
        p if is_family(p, "/api/infopanel/installed") => infopanel_local::handle(app, &req).map_err(io),
        p if p.starts_with("/api/") => Ok(http::empty(404)),
        // The debug tools, served in debug mode only: the InfoPanel lab (dist/lab/, a separate build) and Widget QA
        // (a page of the app, with ?qa on any path, or its old address /widget-qa or ?widget-qa: the client mounts it from the query alone). The pack
        // render check's page (?pack-check) is served as one, and to the studio's frame for it when packs are on.
        p if p == "/lab" || p.starts_with("/lab/") => {
            if !app.cfg.debug {
                return Ok(debug_tools_off());
            }
            if p == "/lab" {
                return Ok(Response::builder().status(302).header("Location", "/lab/").body(Body::empty()).unwrap_or_default());
            }
            if p.ends_with('/') {
                req.path.push_str("index.html");
            }
            static_files::serve(&app.cfg.dist, &req)
        }
        p if !app.cfg.debug
            && (is_qa(p, &req.search) || (is_pack_check(&req.search) && !(app.packs.enabled() && is_pack_check_frame(&req)))) =>
        {
            Ok(debug_tools_off())
        }
        _ => static_files::serve(&app.cfg.dist, &req),
    }
}

/// GET /api/health → what is running here; the desktop app uses it to recognise its own server.
fn health(app: &App, req: &Req) -> Response<Body> {
    if req.method != Method::GET {
        return http::empty(405);
    }
    // `qa`: whether Widget QA (`?qa`) is served, so the studio can offer it without probing the page (a 404 is console noise).
    http::json(200, &json!({ "app": APP_ID, "version": app.cfg.version, "configVersion": app.config.version(), "qa": app.cfg.debug }))
}

/// GET /api/server/stats → uptime and open SSE clients for the desktop app; this machine only.
fn server_stats(app: &App, req: &Req) -> Response<Body> {
    if req.method != Method::GET {
        return http::empty(405);
    }
    if !req.is_loopback() {
        return http::text(403, "server stats are served to this machine only");
    }
    let stats = json!({
        "uptimeSeconds": app.started.elapsed().as_secs_f64().round() as u64,
        "clients": app.debug.sse_clients_total(),
        "studios": app.debug.sse_clients("studio"),
    });
    http::json(200, &stats)
}

/// GET and PUT /api/studio-prefs: the studio's preferences that follow the user between the app window and a browser
/// studio. This machine only; a write takes the config write headers.
async fn studio_prefs(app: &App, mut req: Req) -> std::io::Result<Response<Body>> {
    if !req.is_loopback() {
        return Ok(http::text(403, "studio preferences are served to this machine only"));
    }
    if req.method == Method::GET {
        return Ok(http::json(200, &app.prefs.get()));
    }
    if req.method != Method::PUT {
        return Ok(http::empty(405));
    }
    if let Some(refusal) = config_write_refusal(req.header("content-type").as_deref(), req.header("x-dashboard-config").as_deref()) {
        return Ok(http::text(refusal.status, refusal.message));
    }
    let patch = match req.read_body(MAX_STUDIO_PREFS_BYTES).await {
        Ok(body) if body.is_empty() => Some(json!({})),
        Ok(body) => json::parse(&body),
        Err(http::BodyRefused) => return Ok(http::closing(http::text(400, "expected a JSON object"))),
    };
    let Some(patch) = patch else {
        return Ok(http::text(400, "expected a JSON object"));
    };
    Ok(match app.prefs.apply(&patch)? {
        Ok(prefs) => http::json(200, &prefs),
        Err(error) => http::text(400, error),
    })
}

#[cfg(test)]
mod tests {
    use super::slow_stop;
    use std::time::Duration;

    #[test]
    fn only_a_stop_over_a_second_says_where_its_time_went() {
        let ms = Duration::from_millis;
        assert_eq!(slow_stop(ms(300), ms(600), ms(100)), None);
        assert_eq!(
            slow_stop(ms(10), ms(1400), ms(5)).as_deref(),
            Some("the server took 1415 ms to stop: 10 ms for open requests, 1400 ms for the last writes, 5 ms for its tasks")
        );
    }
}
