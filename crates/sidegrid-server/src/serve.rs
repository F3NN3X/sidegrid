//! One run of the server: from the data folder to the last request.
use crate::agents::Agents;
use crate::app::App;
use crate::arrange::Arranging;
use crate::connections::{LAST_TOKEN, Saved};
use crate::displays::Displays;
use crate::folder::{self, Taken};
use crate::history::{History, Writer};
use crate::http::answer::Wrong;
use crate::http::scenes::{self, Scenes};
use crate::http::{self, Here, Panels, Shared, Tickets, limits::Bodies};
use crate::listen::{Listeners, Way, listen, nowhere};
use crate::logic::{Logic, Parts};
use crate::market::{self, Shop};
use crate::outside::Outside;
use crate::packages::Packages;
use crate::pc::{process::Process, rust_panel::RustPanel, session, shown_pipe::Pipes};
use crate::plugins::Plugins;
use crate::programs::Programs;
use crate::run_file::{self, Run};
use crate::secure::Secure;
use crate::shown::{self, Shown};
use crate::stop::Stop;
use crate::store::{LOOKS_EVERY, Store};
use crate::values::Values;
use crate::values::run::{self, Sources};
use crate::wallpaper::Wallpaper;
use crate::{clock, log};
use sidegrid_formats::installed;
use sidegrid_formats::signed::MARKET;
use sidegrid_formats::types::{NetworkSettings, WireDataState};
use sidegrid_sources::asking::Pace;
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};
use tokio::time::{MissedTickBehavior, timeout};

/// How long open requests may take once the server is to stop.
const LAST_REQUESTS: Duration = Duration::from_secs(3);
/// How often the ages of the values are looked at.
const AGES: Duration = Duration::from_millis(500);
/// After so many of those looks it is looked whether the settings are others, and which names nobody needs.
const SETTINGS_LOOK: u32 = 4;
const NAMES_LOOK: u32 = 120;
const DAY: Duration = Duration::from_secs(86_400);
/// How long another program may hold the settings before the last good ones do.
const SETTINGS_PATIENCE: Duration = Duration::from_secs(10);
const SETTINGS_AGAIN: Duration = Duration::from_secs(2);
const RESTORE_AGAIN: Duration = Duration::from_secs(5);
/// How often it is looked whether it is time for a backup. After a night asleep it is that soon.
const BACKUP_LOOK: Duration = Duration::from_secs(30);
/// How often it is looked whether the connections are others than the server wrote.
const CONNECTIONS_LOOK: Duration = Duration::from_secs(2);
const SECURE_LOOK: Duration = Duration::from_secs(30);
const SETTINGS_IN_USE: &str =
    "Another program holds the settings, so the last ones that were read are used.";
const NETWORK_LATER: &str = "The network settings were changed while another program held them. They count when Sidegrid starts again.";

/// How a start can end, as the exit code says it.
pub const CANNOT: u8 = 2;
pub const RUNNING: u8 = 3;
pub const PORT_TAKEN: u8 = 4;

/// The app that started the server.
pub struct By {
    pub pid: u32,
    /// Started again when it is gone. Without it the server stops then.
    pub program: Option<PathBuf>,
}

/// Why there is no server: the exit code, and a sentence for the user.
pub struct Failed(pub u8, pub String);

pub fn cannot(why: impl Into<String>) -> Failed {
    Failed(CANNOT, why.into())
}

/// Runs until it is asked to stop.
pub fn run(by: Option<By>) -> Result<(), Failed> {
    // Before anything else: the number may be another process's in a moment.
    let app_process = by.as_ref().and_then(|b| Process::open(b.pid));
    let root = folder::find().map_err(cannot)?;
    let _held = folder::hold(&root).map_err(|taken| match taken {
        Taken::Running => Failed(
            RUNNING,
            format!("a server already runs on {}", root.display()),
        ),
        Taken::Cannot(why) => cannot(why),
    })?;
    log::open(&root, "server");
    // The monitors can be dark for whoever sits there, so this comes before all else.
    let arranging = Arc::new(Arranging::new(root.clone()));
    arranging.follow_mark();
    let store = Arc::new(Store::open(&root, env!("CARGO_PKG_VERSION")));
    let (settings, in_use) = store.settings(SETTINGS_PATIENCE);
    if in_use {
        store.note("settings", Some(SETTINGS_IN_USE));
        log::say(SETTINGS_IN_USE);
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|e| cannot(format!("the server cannot start: {e}")))?;
    let (listeners, spot) = runtime.block_on(listen(settings.network.as_ref()))?;
    let way = Way::new(spot).map_err(cannot)?;
    let run = Run {
        port: spot.port,
        pid: std::process::id(),
        token: way.token.to_string(),
    };
    let written = run_file::write(&root, &run);
    if let Err(e) = &written
        && store.state() == WireDataState::Ok
    {
        return Err(cannot(format!("cannot write state/run.json: {e}")));
    }

    let stop = Stop::default();
    let app = App::new(stop.clone(), by.as_ref().and_then(|b| b.program.clone()));
    if by.is_some() {
        app.follow_first(app_process);
    }
    let tokens = Arc::new(OnceLock::new());
    let stopped = stop_with_session(&stop, Arc::clone(&tokens));
    settle(&store);
    let packages = Packages::open(Arc::clone(&store));
    keep_restoring(&store, &packages);
    if in_use {
        let (store, network) = (Arc::clone(&store), settings.network.clone());
        std::thread::spawn(move || until_settings_are_free(&store, network.as_ref()));
    }
    let history = Arc::new(History::open(Arc::clone(&store)));
    let writer = Writer::start(Arc::clone(&history));
    let sources = run::chosen();
    let values = Values::new(Arc::clone(&store), Arc::clone(&history), &sources);
    values.saved.runs_in(runtime.handle().clone());
    let saved = Arc::clone(&values.saved);
    let _ = tokens.set(Arc::clone(&saved));
    let plugins = Plugins::start(Arc::clone(&store), Arc::clone(&values))
        .map_err(|e| cannot(format!("the plugins cannot start: {e}")))?;
    let _ = packages.saved.set(Arc::clone(&values.saved));
    packages.disconnect();
    let _ = packages.plugins.set(Arc::clone(&plugins));
    let displays = Displays::new(Arc::clone(&store), Arc::clone(&values), spot.port);
    let sources = Sources::start(sources, &values)
        .map_err(|e| cannot(format!("the sources cannot start: {e}")))?;
    let agents = Agents::open(Arc::clone(&store), Arc::clone(&values));
    // Beside the last requests, not after them.
    let (last, waits) = (stop.clone(), runtime.handle().clone());
    let last_of_plugins = Arc::clone(&plugins);
    let sources = std::thread::spawn(move || {
        waits.block_on(last.wait());
        let began = Instant::now();
        last_of_plugins.stop();
        sources.stop();
        began
    });
    let outside = Outside::new(Arc::clone(&store));
    let market = Shop::open(
        Arc::clone(&store),
        Arc::clone(&saved),
        run::is_chosen(market::NAME),
    );
    let programs = Arc::new(Programs::new(Arc::clone(&store)));
    let wallpaper = Arc::new(Wallpaper::new(Arc::clone(&store)));
    let monitors = Arc::clone(&arranging);
    let here = Here::new(way, settings.network.as_ref());
    let secure = Secure::open(Arc::clone(&store), here.pc.clone());
    let shared = Arc::new(Shared {
        store,
        here,
        secure: Arc::new(secure),
        started: clock::iso(clock::now()),
        app,
        stop,
        bodies: Bodies::default(),
        values,
        history,
        displays: Arc::new(displays),
        before: Arc::default(),
        logic: Arc::new(Logic::default()),
        market,
        packages,
        plugins,
        agents: Arc::new(agents),
        programs,
        scenes: Arc::default(),
        wallpaper,
        arranging,
        themes: Arc::default(),
        outside,
        tickets: Tickets::default(),
        panels: Panels::new(sidegrid_touch::chosen()),
        rust_panel: RustPanel::find(),
        shown: Arc::new(Shown::new(Pipes::find())),
    });
    shared.scenes.remember(&shared.store);
    shared.scenes.look(&shared.store, &shared.values);
    say_ready(&run, written.is_ok());
    let served = runtime.block_on(until_stopped(listeners, shared));
    runtime.block_on(monitors.finish());
    let began = sources.join().unwrap_or_else(|_| Instant::now());
    // A new token that is on its way is worth more than a fast end: the old one may work no more.
    runtime.block_on(saved.settled(began, LAST_REQUESTS));
    saved.look();
    writer.stop();
    runtime.shutdown_timeout(LAST_REQUESTS);
    run_file::remove(&root);
    log::say("stopped");
    drop(stopped);
    served.map_err(nowhere)
}

/// Makes the backup between two versions while everything can be read. It has begun when this comes back, so no change comes first.
fn settle(store: &Arc<Store>) {
    let (ready, wait) = mpsc::channel();
    let store = Arc::clone(store);
    std::thread::spawn(move || {
        store.settle(|| {
            let _ = ready.send(());
        });
    });
    let _ = wait.recv();
}

/// A restore that came to a stop halfway goes on when the other program has let go, also one that is asked for later. So does a package
/// that is changed.
fn keep_restoring(store: &Arc<Store>, packages: &Arc<Packages>) {
    let (store, packages) = (Arc::clone(store), Arc::clone(packages));
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(RESTORE_AGAIN);
            store.go_on();
            packages.go_on();
        }
    });
}

/// Reads the settings again once the other program has let go of them.
fn until_settings_are_free(store: &Store, used: Option<&NetworkSettings>) {
    let found = loop {
        std::thread::sleep(SETTINGS_AGAIN);
        if let (found, false) = store.settings(Duration::ZERO) {
            break found;
        }
    };
    let text = |n: Option<&NetworkSettings>| serde_json::to_string(&n).unwrap_or_default();
    let differs = text(found.network.as_ref()) != text(used);
    log::say("the settings can be read again");
    store.note("settings", differs.then_some(NETWORK_LATER));
}

/// Windows ends the process as soon as its window has heard of the end, so that waits until what comes back here is dropped. It waits
/// longer than for the last requests only for a token that is on its way.
fn stop_with_session(stop: &Stop, tokens: Arc<OnceLock<Arc<Saved>>>) -> mpsc::Sender<()> {
    let (stopped, wait) = mpsc::channel();
    let (stop, wait) = (stop.clone(), Mutex::new(wait));
    session::watch(move || {
        stop.begin();
        if let Ok(wait) = wait.lock() {
            let is_late = wait.recv_timeout(LAST_REQUESTS) == Err(RecvTimeoutError::Timeout);
            if is_late && tokens.get().is_some_and(|saved| saved.is_busy()) {
                let _ = wait.recv_timeout(LAST_TOKEN - LAST_REQUESTS);
            }
        }
    });
    stopped
}

/// Why, when it stops because it has no port any more.
async fn until_stopped(listeners: Listeners, shared: Arc<Shared>) -> Result<(), String> {
    let stop = shared.stop.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            stop.begin();
        }
    });
    tokio::spawn(clear_daily(Arc::clone(&shared)));
    tokio::spawn(look_at_ages(Arc::clone(&shared)));
    tokio::spawn(look_at_backups(Arc::clone(&shared)));
    tokio::spawn(look_at_secure(Arc::clone(&shared)));
    tokio::spawn(look_at_connections(Arc::clone(&shared)));
    tokio::spawn(look_at_files(Arc::clone(&shared)));
    tokio::spawn(Scenes::follow(Arc::clone(&shared)));
    tokio::spawn(scenes::by_themselves(Arc::clone(&shared)));
    tokio::spawn(Arc::clone(&shared.arranging).go_on());
    tokio::spawn(tell_of_market(Arc::clone(&shared)));
    tokio::spawn(shown::ours::serve(Arc::clone(&shared)));
    if run::is_chosen(market::NAME) {
        tokio::spawn(look_at_market(Arc::clone(&shared)));
    }
    // Before the first request, so a display that is there finds itself.
    let parts = Parts {
        store: Arc::clone(&shared.store),
        values: Arc::clone(&shared.values),
        displays: Arc::clone(&shared.displays),
    };
    let logic = Arc::clone(&shared.logic).begin(parts, shared.stop.clone());
    let logic = logic.await;
    let served = http::serve(listeners, shared, LAST_REQUESTS).await;
    // It still writes what the alerts said.
    let _ = timeout(LAST_REQUESTS, logic).await;
    served
}

/// The line the app waits for. Nobody may be reading it. In a folder that can't be written to, or on a full disk, there is no run.json, and only whoever
/// started the server gets the token.
fn say_ready(run: &Run, written: bool) {
    let mut line = serde_json::json!({ "port": run.port, "pid": run.pid });
    if !written {
        line["token"] = run.token.clone().into();
    }
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
    log::say(&format!("listening on port {}", run.port));
}

/// What is past its time goes at the start, and then once a day.
async fn clear_daily(shared: Arc<Shared>) {
    let mut days = tokio::time::interval(DAY);
    days.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        days.tick().await;
        let shared = Arc::clone(&shared);
        let _ = tokio::task::spawn_blocking(move || shared.store.clear()).await;
    }
}

/// Makes the backups on a schedule. The first look isn't at the start itself, when the displays come back.
async fn look_at_backups(shared: Arc<Shared>) {
    let first = tokio::time::Instant::now() + BACKUP_LOOK;
    let mut looks = tokio::time::interval_at(first, BACKUP_LOOK);
    looks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        looks.tick().await;
        let shared = Arc::clone(&shared);
        let look = move || {
            shared
                .store
                .keep_schedule(clock::now(), |why| Wrong::from(why).into_say())
        };
        let _ = tokio::task::spawn_blocking(look).await;
    }
}

/// This PC can have another address at any time, and its certificate has to say which.
async fn look_at_secure(shared: Arc<Shared>) {
    let mut looks = tokio::time::interval(SECURE_LOOK);
    looks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        looks.tick().await;
        let shared = Arc::clone(&shared);
        let _ = tokio::task::spawn_blocking(move || shared.look_at_secure()).await;
    }
}

/// Apart from the ages: Windows opens the secrets, and nothing else waits for that.
async fn look_at_connections(shared: Arc<Shared>) {
    let mut looks = tokio::time::interval(CONNECTIONS_LOOK);
    looks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        looks.tick().await;
        let shared = Arc::clone(&shared);
        let _ = tokio::task::spawn_blocking(move || shared.values.saved.look()).await;
    }
}

/// For the studio, when it is open: which files somebody else changed.
async fn look_at_files(shared: Arc<Shared>) {
    let mut looks = tokio::time::interval(LOOKS_EVERY);
    looks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        looks.tick().await;
        // Whoever read it found it so, a display too.
        if installed::is_market_damaged(shared.store.root()) {
            log::say(&format!(
                "{MARKET} can't be read: what was known of it since the start goes on"
            ));
        }
        if shared.store.is_heard() {
            let shared = Arc::clone(&shared);
            let _ = tokio::task::spawn_blocking(move || shared.store.look_for_changes()).await;
        }
    }
}

/// What Themely took back is off, and what it updated is there, also when nobody has the studio open.
async fn tell_of_market(shared: Arc<Shared>) {
    // Without a network too: this goes by what was heard before the start.
    shared.market.judge().await;
    loop {
        shared.market.has_changed().await;
        shared.packages.look_soon();
        let _ = shared.tell().await;
    }
}

/// Looks for newer packages now and then, while one of Themely's is installed. Nobody waits for it, least of all the start.
async fn look_at_market(shared: Arc<Shared>) {
    let (first, every) = market::waits();
    let soon = || tokio::time::Instant::now() + first;
    // None: there is nothing to look for, so Themely isn't asked.
    let mut next = shared.market.has_theirs().await.then(soon);
    loop {
        tokio::select! {
            () = tokio::time::sleep_until(next.unwrap_or_else(soon)), if next.is_some() => {}
            () = shared.packages.has_changed() => {
                let has = shared.market.has_theirs().await;
                next = has.then(|| next.unwrap_or_else(soon));
                continue;
            }
            // Somebody looked at the Marketplace meanwhile, and there is more to ask than could be asked then.
            () = shared.market.has_more_to_ask(), if next.is_some() => {
                next = next.map(|next| next.min(tokio::time::Instant::now() + market::AGAIN));
                continue;
            }
        }
        // The last one can have gone in a way that nobody said.
        if !shared.market.has_theirs().await {
            next = None;
            continue;
        }
        let Some(looking) = shared.market.begins_to_look() else {
            // Somebody has pressed for it just now.
            next = Some(tokio::time::Instant::now() + market::AGAIN);
            continue;
        };
        let (market, packages) = (&shared.market, &shared.packages);
        let is_done = market.update(packages, Pace::Waits, &shared.stop, looking);
        let wait = match is_done.await {
            true => every,
            false => market::AGAIN,
        };
        next = Some(tokio::time::Instant::now() + wait);
    }
}

async fn look_at_ages(shared: Arc<Shared>) {
    let mut ages = tokio::time::interval(AGES);
    let mut looks = 0u32;
    // After a night asleep, one look is enough.
    ages.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        ages.tick().await;
        shared.values.age();
        looks += 1;
        if looks.is_multiple_of(SETTINGS_LOOK) {
            let shared = Arc::clone(&shared);
            let look = move || {
                shared.values.read_settings();
                // Somebody can have switched off by hand that other PCs edit.
                shared.displays.end_others();
                shared.look_at_names();
            };
            let _ = tokio::task::spawn_blocking(look).await;
        }
        if looks.is_multiple_of(NAMES_LOOK) {
            shared.values.let_go();
        }
    }
}
