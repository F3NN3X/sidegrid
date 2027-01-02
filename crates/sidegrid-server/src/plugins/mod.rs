//! The plugins that are installed, while they are read: a script in a helper process of its own for each connection, and the values it
//! makes. Which ones run is worked out again whenever a package or a connection is another one.
//!
//! What runs is the text that was held against what the user said yes to, and nothing that is read later. A package that can't be used
//! runs nothing. A connection that is another one, or whose package is, gets a new script, and the old one is over before that begins.
mod command;
mod device;
mod door;
mod earlier;
mod fit;
mod keys;
mod limit;
mod live;
mod one;
mod packages;
mod passed;
mod pictures;
mod run;
mod sending;
mod session;
mod waits;
mod worker;

pub use packages::container;
pub use passed::Of;
pub use pictures::{LARGEST_CLIP, Media, SILENT};

use crate::log;
use crate::store::Store;
use crate::values::Values;
use crate::values::about::{command_of, named};
use crate::values::commands::NotDone;
use door::Door;
use limit::Limit;
use one::{One, Same, lock, notes_of};
use packages::Packages;
use run::Runs;
use serde_json::{Map, Value};
use sidegrid_formats::installed::Brought;
use sidegrid_scripts::Helper;
use sidegrid_sources::Connection;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, TryLockError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tokio::runtime::{Builder, Handle, Runtime};
use tokio::sync::watch;
use worker::Worker;

/// The program a script runs in, beside this one. This one loads what the helper may not have.
const HELPER: &str = if cfg!(windows) {
    "sidegrid-script-helper.exe"
} else {
    "sidegrid-script-helper"
};
/// When a package is held by another program it is looked at again after this.
const AGAIN: Duration = Duration::from_secs(2);
/// How often it is looked at whether a container is gone.
const CLEARS: Duration = Duration::from_millis(20);
/// How long the helpers have to end when the server does.
const ENDING: Duration = Duration::from_secs(1);

struct Running {
    one: Arc<One>,
    thread: JoinHandle<()>,
}

/// The connections to read, by their id.
type Wanted = BTreeMap<String, (Same, Arc<Brought>)>;

pub struct Plugins {
    store: Arc<Store>,
    values: Arc<Values>,
    net: Handle,
    /// Taken when it stops.
    runtime: Mutex<Option<Runtime>>,
    /// Held by whoever starts or ends something.
    running: Mutex<BTreeMap<String, Running>>,
    packages: Mutex<Packages>,
    /// By the id of the connection: it stays when that is saved again.
    limits: Mutex<BTreeMap<String, Arc<Limit>>>,
    /// Held while the container of a package is taken away.
    containers: Arc<Mutex<()>>,
    looks: watch::Sender<u64>,
    stopped: watch::Sender<bool>,
}

fn program() -> PathBuf {
    let set = std::env::var_os("SIDEGRID_SCRIPT_HELPER").filter(|_| cfg!(debug_assertions));
    let own = || std::env::current_exe().unwrap_or_default();
    set.map_or_else(|| own().with_file_name(HELPER), PathBuf::from)
}

fn package_of(belongs: &str) -> &str {
    belongs.split('/').next().unwrap_or_default()
}

impl Plugins {
    /// Begins to look for the plugins there are, beside whoever starts the server.
    pub fn start(store: Arc<Store>, values: Arc<Values>) -> std::io::Result<Arc<Self>> {
        let runtime = Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("plugins")
            .enable_all()
            .build()?;
        let plugins = Arc::new(Self {
            store,
            values,
            net: runtime.handle().clone(),
            runtime: Mutex::new(Some(runtime)),
            running: Mutex::default(),
            packages: Mutex::default(),
            limits: Mutex::default(),
            containers: Arc::default(),
            looks: watch::Sender::default(),
            stopped: watch::Sender::default(),
        });
        let own = Arc::clone(&plugins);
        std::thread::Builder::new()
            .name("plugins".into())
            .spawn(move || own.keep_looking())?;
        Ok(plugins)
    }

    fn keep_looking(&self) {
        let mut changes = self.values.saved.changes.subscribe();
        let mut looks = self.looks.subscribe();
        let mut stopped = self.stopped.subscribe();
        loop {
            changes.mark_unchanged();
            looks.mark_unchanged();
            let is_held = self.look();
            self.values.plugins_are_known();
            let again = async {
                match is_held {
                    true => tokio::time::sleep(AGAIN).await,
                    false => std::future::pending().await,
                }
            };
            let goes_on = self.net.block_on(async {
                tokio::select! {
                    _ = stopped.wait_for(|stopped| *stopped) => false,
                    _ = changes.changed() => true,
                    _ = looks.changed() => true,
                    () = again => true,
                }
            });
            if !goes_on {
                return;
            }
        }
    }

    /// Looks at the packages, and has the right connections be read. Whether another program held one, so it has to look again.
    fn look(&self) -> bool {
        let is_held = self.look_at_packages();
        let mut running = lock(&self.running);
        if *self.stopped.borrow() {
            return false;
        }
        let wanted = self.wanted();
        let mut before = self.end_others(&mut running, &wanted);
        for (id, (same, brought)) in wanted {
            if !running.contains_key(&id)
                && let Some(own) = self.begin(same, brought, before.remove(&id))
            {
                running.insert(id, own);
            }
        }
        is_held
    }

    fn wanted(&self) -> Wanted {
        let (kinds, paused) = {
            let packages = lock(&self.packages);
            (packages.brought.clone(), packages.paused.clone())
        };
        let all = self.values.saved.of_plugins().into_iter();
        let one = |(belongs, connection): (String, Connection)| {
            let package = package_of(&belongs);
            let brought = kinds.get(package).filter(|_| !paused.contains(package))?;
            let same = Same {
                folder: brought.folder.clone(),
                belongs,
                connection,
            };
            Some((same.connection.id.clone(), (same, Arc::clone(brought))))
        };
        all.filter_map(one).collect()
    }

    /// Ends what isn't to be read any more, or not like that. Gives the threads that a new one has to wait for.
    fn end_others(
        &self,
        running: &mut BTreeMap<String, Running>,
        wanted: &Wanted,
    ) -> BTreeMap<String, JoinHandle<()>> {
        let new = |id: &String| wanted.get(id).map(|(same, _)| same);
        let is_other =
            |(id, own): (&String, &Running)| own.one.is_over() || new(id) != Some(&own.one.same);
        let old = running.iter().filter(|own| is_other(*own));
        let old: Vec<String> = old.map(|(id, _)| id.clone()).collect();
        let mut threads = BTreeMap::new();
        for id in old {
            let Some(own) = running.remove(&id) else {
                continue;
            };
            own.one.end(true);
            // What is known of the same server stays until the new script has read it.
            let was = &own.one.same;
            let stays = new(&id).is_some_and(|same| {
                (&same.folder, &same.belongs) == (&was.folder, &was.belongs)
                    && same.connection.address == was.connection.address
            });
            if !stays {
                self.values.go(&own.one.source);
            }
            threads.insert(id, own.thread);
        }
        threads
    }

    fn limit(&self, id: &str, kind: &Value) -> Option<Arc<Limit>> {
        let new = Limit::read(&kind["rate"])?;
        let mut limits = lock(&self.limits);
        if let Some(own) = limits.get(id).filter(|own| own.is(&new)) {
            return Some(Arc::clone(own));
        }
        let new = Arc::new(new);
        limits.insert(id.to_string(), Arc::clone(&new));
        Some(new)
    }

    /// `limited`: whose room in the service's limit it takes.
    fn one(&self, same: Same, brought: Arc<Brought>, limited: &str) -> Result<One, String> {
        let kind = same.belongs.split('/').nth(1).unwrap_or_default();
        let all = brought.plugin["connections"].as_array();
        let kind = all.and_then(|all| all.iter().find(|own| own["id"] == kind));
        let kind = kind.ok_or("What it belongs to isn't here.")?.clone();
        let live = &brought.plugin["live"];
        let limit = self.limit(limited, &kind);
        let door = Door::new((&kind, live), &same.connection, limit)?;
        let to = (Arc::clone(&self.values), Arc::clone(&self.store));
        Ok(One::new(same, brought, kind, door, to))
    }

    fn helper(&self, package: &str) -> Helper {
        let name = container(self.store.root(), package);
        Helper::new(name, program(), [""; 0])
    }

    /// `before`: the thread of the script whose place this one takes.
    fn begin(
        &self,
        same: Same,
        brought: Arc<Brought>,
        before: Option<JoinHandle<()>>,
    ) -> Option<Running> {
        let (id, title) = (same.connection.id.clone(), same.connection.title.clone());
        let not = |why: String| log::say(&format!("{title} isn't read: {why}"));
        let one = self.one(same, brought, &id).map_err(not).ok()?;
        let one = Arc::new(one);
        self.values.come(&one.source, &title);
        let (worker, helper) = (Worker::new(Arc::clone(&one)), self.helper(&one.package));
        let (containers, net) = (Arc::clone(&self.containers), self.net.clone());
        let thread = std::thread::Builder::new().name(format!("plugin {id}"));
        let thread = thread.spawn(move || {
            if let Some(before) = before {
                let _ = before.join();
            }
            // One that is being taken away is gone first. Whoever takes it away waits for this thread when it is over, so it never waits then.
            while matches!(containers.try_lock(), Err(TryLockError::WouldBlock)) {
                if worker.is_over() {
                    return;
                }
                std::thread::sleep(CLEARS);
            }
            worker.run(helper, net);
        });
        let thread = thread.map_err(|why| not(why.to_string())).ok()?;
        Some(Running { one, thread })
    }

    /// Something of the packages is another one.
    pub fn look_soon(&self) {
        lock(&self.packages).none.clear();
        self.looks.send_modify(|n| *n += 1);
    }

    /// Ends all of a package before its folder is changed, and begins nothing of it until [`Plugins::go_on`]. `keeps` its notes.
    pub fn pause(&self, package: &str, keeps: bool) {
        lock(&self.packages).paused.insert(package.to_string());
        let running = lock(&self.running);
        for own in running.values().filter(|own| own.one.package == package) {
            own.one.end(keeps);
        }
    }

    pub fn go_on(&self, package: &str) {
        lock(&self.packages).paused.remove(package);
        self.look_soon();
    }

    /// A connection was taken away: its notes go with it, and that it handed over older readings.
    pub fn forget(&self, belongs: &str, id: &str) {
        if let Some(own) = lock(&self.running).get(id) {
            own.one.end(false);
        }
        lock(&self.limits).remove(id);
        let package = package_of(belongs);
        for file in [notes_of(package, id), earlier::done_of(package, id)] {
            let _ = self.store.remove_own_file(&file);
        }
    }

    /// Asks once with a connection that isn't saved, and gives what a device calls itself. When it doesn't work: why, and the certificate
    /// that nobody accepted. It can take a minute, so not to be called from a task.
    pub fn attempt(
        &self,
        belongs: &str,
        connection: Connection,
        saved: Option<&str>,
    ) -> Result<Option<String>, (String, Option<String>)> {
        let package = package_of(belongs);
        let gone = || ("What it belongs to isn't here.".to_string(), None);
        let brought = lock(&self.packages).brought.get(package).cloned();
        let brought = brought.ok_or_else(gone)?;
        let same = Same {
            folder: brought.folder.clone(),
            belongs: belongs.to_string(),
            connection,
        };
        let one = self.one(same, brought, saved.unwrap_or(belongs));
        let one = one.map_err(|why| (why, None))?;
        let kind = one.kind["id"].as_str().unwrap_or_default();
        let device = one.door.device.as_ref();
        let name = device.map(|device| self.net.block_on(device.name()));
        let name = name.transpose().map_err(|no| (no.plain(), None))?;
        let mut last = Map::new();
        let mut runs = Runs::new(&one, self.helper(package), self.net.clone());
        for ask in worker::tried(&one.brought.plugin, kind) {
            let done = runs.ask(&ask, &last, &BTreeMap::new()).map_err(|wrong| {
                if let Some(why) = &wrong.log {
                    one.log(&format!("{ask}: {why}"));
                }
                (wrong.say, wrong.shows)
            });
            last.insert(ask, done?.1);
        }
        Ok(name.flatten())
    }

    fn running(&self, source: &str) -> Option<Arc<One>> {
        let running = lock(&self.running);
        let mut all = running.values().map(|own| &own.one);
        let one = all.find(|one| one.source == source && !one.is_over());
        one.map(Arc::clone)
    }

    /// How a command is declared by the package that is installed, also when its connection doesn't run.
    pub fn declared(&self, command: &str) -> Option<Value> {
        let name = named(command)?;
        if let Some(one) = self.running(name.source) {
            return command::listed(&one, name.path).cloned();
        }
        let brought = lock(&self.packages).brought.get(name.package).cloned()?;
        command_of(&brought.plugin, name.path).cloned()
    }

    /// Does what a plugin lists as a command, and waits for its server to say yes or no.
    pub async fn command(
        &self,
        command: &str,
        with: Map<String, Value>,
        confirmed: bool,
    ) -> Result<(), NotDone> {
        let name = named(command).ok_or(NotDone::Unknown)?;
        let one = self.running(name.source).ok_or(NotDone::Stopped)?;
        command::send(&one, (name.path, command), with, confirmed).await
    }

    /// Ends all of them, with their notes written. A helper that has ended takes its folder along, so they get a moment for that. One
    /// that takes longer ends with the server.
    pub fn stop(&self) {
        self.stopped.send_replace(true);
        let all = std::mem::take(&mut *lock(&self.running));
        for own in all.values() {
            own.one.end(true);
        }
        let began = Instant::now();
        while began.elapsed() < ENDING && all.values().any(|own| !own.thread.is_finished()) {
            std::thread::sleep(Duration::from_millis(5));
        }
        if let Some(runtime) = lock(&self.runtime).take() {
            runtime.shutdown_background();
        }
    }
}
