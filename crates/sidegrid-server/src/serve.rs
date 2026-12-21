//! One run of the server: from the data folder to the last request.
use crate::app::App;
use crate::folder::{self, Taken};
use crate::history::{History, Writer};
use crate::http::{self, Shared, guard::Guard, limits::Bodies};
use crate::pc::{port, process::Process, session};
use crate::run_file::{self, Run};
use crate::stop::Stop;
use crate::store::Store;
use crate::values::Values;
use crate::values::run::{self, Sources};
use crate::{clock, log};
use sidegrid_formats::types::{NetworkSettings, WireDataState};
use std::io::Write;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};
use tokio::net::{TcpListener, TcpSocket};
use tokio::time::MissedTickBehavior;

/// The preview app's port. The installed 1.x has 3922.
pub const PORT: u16 = 3932;
/// How long open requests may take once the server is to stop.
const LAST_REQUESTS: Duration = Duration::from_secs(3);
/// How often the ages of the values are looked at.
const AGES: Duration = Duration::from_millis(500);
/// After so many of those looks it is looked whether the settings are others, and which names nobody needs.
const SETTINGS_LOOK: u32 = 4;
const NAMES_LOOK: u32 = 120;
const DAY: Duration = Duration::from_secs(86_400);
/// How long the connections of a server that was here before can keep the port.
const CLOSING: Duration = Duration::from_secs(5);
/// How long another program may hold the settings before the last good ones do.
const SETTINGS_PATIENCE: Duration = Duration::from_secs(10);
const SETTINGS_AGAIN: Duration = Duration::from_secs(2);
const RESTORE_AGAIN: Duration = Duration::from_secs(5);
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

fn cannot(why: impl Into<String>) -> Failed {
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
    let (listener, guard) = runtime.block_on(listen(settings.network.as_ref()))?;
    let address = listener
        .local_addr()
        .map_err(|e| cannot(format!("the port has no address: {e}")))?;
    let run = Run {
        port: address.port(),
        pid: std::process::id(),
        token: run_file::token().map_err(cannot)?,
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
    let stopped = stop_with_session(&stop);
    settle(&store);
    keep_restoring(&store);
    if in_use {
        let (store, network) = (Arc::clone(&store), settings.network);
        std::thread::spawn(move || until_settings_are_free(&store, network.as_ref()));
    }
    let history = Arc::new(History::open(Arc::clone(&store)));
    let writer = Writer::start(Arc::clone(&history));
    let sources = run::chosen();
    let values = Values::new(Arc::clone(&store), Arc::clone(&history), &sources);
    let sources = Sources::start(sources, &values)
        .map_err(|e| cannot(format!("the sources cannot start: {e}")))?;
    // Beside the last requests, not after them.
    let (last, waits) = (stop.clone(), runtime.handle().clone());
    let sources = std::thread::spawn(move || {
        waits.block_on(last.wait());
        sources.stop();
    });
    let shared = Arc::new(Shared {
        store,
        guard,
        token: run.token.clone(),
        started: clock::iso(clock::now()),
        app,
        stop,
        bodies: Bodies::default(),
        values,
        history,
    });
    say_ready(&run, written.is_ok());
    runtime.block_on(until_stopped(listener, shared));
    let _ = sources.join();
    writer.stop();
    runtime.shutdown_timeout(LAST_REQUESTS);
    run_file::remove(&root);
    log::say("stopped");
    drop(stopped);
    Ok(())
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

/// A restore that came to a stop halfway goes on when the other program has let go, also one that is asked for later.
fn keep_restoring(store: &Arc<Store>) {
    let store = Arc::clone(store);
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(RESTORE_AGAIN);
            store.go_on();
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

/// Windows ends the process as soon as its window has heard of the end, so that waits until what comes back here is dropped.
fn stop_with_session(stop: &Stop) -> mpsc::Sender<()> {
    let (stopped, wait) = mpsc::channel();
    let (stop, wait) = (stop.clone(), Mutex::new(wait));
    session::watch(move || {
        stop.begin();
        if let Ok(wait) = wait.lock() {
            let _ = wait.recv_timeout(LAST_REQUESTS);
        }
    });
    stopped
}

async fn until_stopped(listener: TcpListener, shared: Arc<Shared>) {
    let stop = shared.stop.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            stop.begin();
        }
    });
    tokio::spawn(clear_daily(Arc::clone(&shared)));
    tokio::spawn(look_at_ages(Arc::clone(&shared)));
    http::serve(listener, shared, LAST_REQUESTS).await;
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
            let _ = tokio::task::spawn_blocking(move || shared.values.read_settings()).await;
        }
        if looks.is_multiple_of(NAMES_LOOK) {
            shared.values.let_go();
        }
    }
}

async fn listen(network: Option<&NetworkSettings>) -> Result<(TcpListener, Guard), Failed> {
    let others = network.and_then(|n| n.others).unwrap_or(false);
    let names: Vec<String> = network
        .map(|n| n.names.iter().map(|name| name.to_string()).collect())
        .unwrap_or_default();
    let port = match std::env::var("SIDEGRID_PORT") {
        Ok(port) => port
            .parse()
            .map_err(|_| cannot(format!("SIDEGRID_PORT is no port: {port}")))?,
        Err(_) => network
            .and_then(|n| n.port)
            .and_then(|p| u16::try_from(p).ok())
            .unwrap_or(PORT),
    };
    let host = if others {
        Ipv4Addr::UNSPECIFIED
    } else {
        Ipv4Addr::LOCALHOST
    };
    let address = SocketAddr::from((host, port));
    let began = Instant::now();
    let listener = loop {
        let e = match bind(address) {
            Ok(listener) => break listener,
            Err(e) => e,
        };
        let owner = port::owner(port);
        if owner.is_none() && port != 0 && began.elapsed() < CLOSING {
            // Nobody listens there: what is left are connections of the last server, and Windows is still closing them.
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        }
        let taken = match (port::program_on(port), owner) {
            (Some(program), _) => format!("port {port} is in use by {program}"),
            (None, Some(_)) => format!("port {port} is in use by another program"),
            (None, None) => format!("Windows doesn't give out port {port}: {e}"),
        };
        let what = "Close that program, or choose another port in Settings, Network.";
        return Err(Failed(PORT_TAKEN, format!("{taken}. {what}")));
    };
    let pc = std::env::var("COMPUTERNAME").unwrap_or_default();
    Ok((listener, Guard::new(others, &names, &pc)))
}

fn bind(address: SocketAddr) -> std::io::Result<TcpListener> {
    let socket = TcpSocket::new_v4()?;
    port::keep_to_ourselves(&socket)?;
    socket.bind(address)?;
    socket.listen(1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plain socket of another program, before the server and after it.
    #[tokio::test]
    async fn a_port_is_the_servers_alone() {
        let at = |port| SocketAddr::from(([127, 0, 0, 2], port));
        let theirs = std::net::TcpListener::bind(at(0)).expect("a port");
        let port = theirs.local_addr().expect("its address").port();
        assert!(bind(at(port)).is_err(), "it was there first");
        assert!(bind(SocketAddr::from((Ipv4Addr::UNSPECIFIED, port))).is_err());
        assert_eq!(port::owner(port), Some(std::process::id()));
        drop(theirs);

        let _ours = bind(at(port)).expect("free again");
        assert!(std::net::TcpListener::bind(at(port)).is_err());
        assert!(bind(at(port)).is_err());
    }
}
