//! `/api/network`: where the server listens, and moving it to another port, or to other devices, while it runs. A port that somebody else
//! has changes nothing, neither the server nor the settings. What becomes of the port before is in `rounds.rs`.
use super::answer::{Answer, Wrong, json};
use super::guard::Guard;
use super::{Shared, said};
use crate::listen::{self, CLOSING, Listeners, PORT, Spot, Way};
use crate::log;
use crate::pc::port;
use crate::run_file::{self, Run};
use crate::store::{Doc, Kind};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::{Value, json as value};
use sidegrid_formats::types::{NetworkSettings, WireMove};
use sidegrid_sources::Host;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::Duration;
use tokio::sync::{Mutex as Turn, MutexGuard as Taken, mpsc};

type App = State<Arc<Shared>>;

/// How long another program's connections are waited for at a port nobody has.
const SOON: Duration = Duration::from_secs(1);
const FIRST: i64 = 1024;
/// Browsers open no page at these (Chromium's `net/base/port_util.cc`), so nobody could see the studio or a display there.
const UNOPENED: [u16; 20] = [
    1719, 1720, 1723, 2049, 3659, 4045, 4190, 5060, 5061, 6000, 6566, 6665, 6666, 6667, 6668, 6669,
    6679, 6697, 10080, 65535,
];

/// Where it is now, and who is let in there.
pub struct Door {
    pub way: Way,
    pub guard: Guard,
    names: Vec<String>,
}

/// What the loop that takes the connections does next (`rounds.rs`).
pub enum Next {
    /// Goes on with these. The port before is only left a while later.
    To(Way, Listeners),
    /// Goes on at a port that isn't left yet.
    Back,
    /// The same port for others than before: the first has to be left before the second can be taken.
    Again { to: Way, from: Spot },
}

pub struct Here {
    door: RwLock<Arc<Door>>,
    /// The ports before that are still the server's: whoever comes there is only told where it is now.
    before: Mutex<Vec<Way>>,
    /// What Windows calls this PC.
    pub pc: String,
    /// Whoever has it moves, or gives a port up, one after the other.
    turn: Turn<()>,
    tell: mpsc::UnboundedSender<Next>,
    next: Mutex<Option<mpsc::UnboundedReceiver<Next>>>,
}

impl Here {
    pub fn new(way: Way, network: Option<&NetworkSettings>) -> Self {
        let pc = std::env::var("COMPUTERNAME").unwrap_or_default();
        let (tell, next) = mpsc::unbounded_channel();
        let names = listen::names_in(network);
        Self {
            door: RwLock::new(door(way, names, &pc)),
            before: Mutex::default(),
            pc,
            turn: Turn::default(),
            tell,
            next: Mutex::new(Some(next)),
        }
    }

    pub fn door(&self) -> Arc<Door> {
        Arc::clone(&self.door.read().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn port(&self) -> u16 {
        self.door().way.spot.port
    }

    pub async fn turn(&self) -> Taken<'_, ()> {
        self.turn.lock().await
    }

    fn put(&self, way: Way, names: Vec<String>) {
        let new = door(way, names, &self.pc);
        *self.door.write().unwrap_or_else(PoisonError::into_inner) = new;
    }

    fn before(&self) -> MutexGuard<'_, Vec<Way>> {
        self.before.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// It is given up, or it is where the server is again.
    pub fn forget(&self, port: u16) {
        self.before().retain(|way| way.spot.port != port);
    }

    /// For the one loop there is.
    pub fn next(&self) -> Option<mpsc::UnboundedReceiver<Next>> {
        let mut next = self.next.lock().unwrap_or_else(PoisonError::into_inner);
        next.take()
    }
}

fn door(way: Way, names: Vec<String>, pc: &str) -> Arc<Door> {
    let guard = Guard::new(way.spot.others, &names, pc);
    Arc::new(Door { way, guard, names })
}

/// Says in the settings where it is. What is usual isn't written.
fn write(settings: &mut Value, spot: Spot) {
    let Some(settings) = settings.as_object_mut() else {
        return;
    };
    let network = settings.entry("network").or_insert_with(|| value!({}));
    if let Some(network) = network.as_object_mut() {
        network.insert("port".into(), spot.port.into());
        network.insert("others".into(), spot.others.into());
        network.retain(|key, value| match key.as_str() {
            "port" => *value != PORT,
            "others" => *value != false,
            _ => true,
        });
    }
    if settings["network"] == value!({}) {
        settings.remove("network");
    }
}

impl Shared {
    pub(super) fn network(&self) -> Option<NetworkSettings> {
        serde_json::from_value(self.values.setting("network")?).ok()
    }

    /// The names the user gave this PC count at once. To be called now and then.
    pub fn look_at_names(&self) {
        let names = listen::names_in(self.network().as_ref());
        // Whoever moves puts its own there.
        let Ok(_turn) = self.here.turn.try_lock() else {
            return;
        };
        let door = self.here.door();
        if door.names != names {
            self.here.put(door.way.clone(), names);
        }
    }

    fn told(&self) -> Value {
        let now = self.here.door().way.spot;
        // Whoever started it can have given it a port, and then the settings' usual one isn't waiting for anything.
        let usual = listen::given_port().map_or(PORT, |_| now.port);
        let next = Spot::of(self.network().as_ref(), usual);
        let (pc, usual) = (&self.here.pc, PORT);
        let mut told = value!({ "port": now.port, "others": now.others, "pc": pc, "usual": usual });
        if self.is_secure_offered() {
            told["secure"] = true.into();
        }
        if next != now {
            told["next"] = value!({ "port": next.port, "others": next.others });
        }
        told
    }

    /// Has the settings say where the server is, and everybody who reads them.
    async fn settle(self: &Arc<Self>, spot: Spot) -> Result<(), Wrong> {
        let settings = Doc::new(Kind::Settings, None)?;
        let saved = Arc::clone(self)
            .files(move |store| store.amend(&settings, &|settings| write(settings, spot)));
        saved.await?;
        // It is saved, whether the displays have heard of it or not.
        let _ = self.tell().await;
        Ok(())
    }

    fn write_run(&self, way: &Way) -> std::io::Result<()> {
        let run = Run {
            port: way.spot.port,
            pid: std::process::id(),
            token: way.token.to_string(),
        };
        run_file::write(self.store.root(), &run)
    }

    /// Has the settings and `run.json` say where it is from now on, or neither of them.
    async fn write_down(self: &Arc<Self>, way: &Way, from: Spot) -> Result<(), Wrong> {
        self.settle(way.spot).await?;
        if let Err(e) = self.write_run(way) {
            log::say(&format!("cannot write state/run.json: {e}"));
            // Nobody would find it there.
            self.settle(from).await?;
            return Err(Wrong::failed());
        }
        Ok(())
    }

    async fn go(self: &Arc<Self>, to: Spot) -> Result<(), Wrong> {
        let _turn = self.here.turn().await;
        let door = self.here.door();
        let from = door.way.spot;
        let stays = |why: String| {
            let say = format!("It stays at port {}: {why}", from.port);
            Wrong::new(StatusCode::CONFLICT, "taken", say)
        };
        let taken = |why| {
            stays(format!(
                "{why}. Close that program, or choose another port."
            ))
        };
        if to == from {
            // The settings can still say something else.
            return self.settle(to).await;
        }
        // The port before can be somebody else's soon, so what is good there is good nowhere else.
        let new = || Way::new(to).map_err(|_| Wrong::failed());
        let names = door.names.clone();
        if to.port == from.port {
            if port::is_shared(to.port) {
                let why = format!("another program has port {} too", to.port);
                return Err(taken(why));
            }
            let way = new()?;
            self.write_down(&way, from).await?;
            self.here.put(way.clone(), names);
            let _ = self.here.tell.send(Next::Again { to: way, from });
            return Ok(());
        }
        let before = |way: &&Way| way.spot.port == to.port;
        let before = self.here.before().iter().find(before).cloned();
        let (way, next) = match before {
            // Nobody else had it meanwhile.
            Some(way) if way.spot == to => (way, Next::Back),
            Some(_) => {
                let why = "it is just leaving that one. Try it again in some seconds.";
                return Err(stays(why.into()));
            }
            None => {
                let listeners = listen::take(to, SOON).await.map_err(taken)?;
                let way = new()?;
                (way.clone(), Next::To(way, listeners))
            }
        };
        self.write_down(&way, from).await?;
        self.here.forget(to.port);
        self.here.before().push(door.way.clone());
        self.here.put(way, names);
        self.displays.go_to(to.port);
        let _ = self.here.tell.send(next);
        self.values.connections.moved.send_replace(Some(to.port));
        log::say(&format!("moved to port {}", to.port));
        Ok(())
    }

    /// Takes the port again after it was left. Why not, when it can't be had at all.
    pub(super) async fn again(
        self: &Arc<Self>,
        to: Way,
        from: Spot,
    ) -> Result<(Way, Listeners), String> {
        let take = async |spot| listen::take(spot, CLOSING).await;
        let (was_lost, taken) = retaken(&to, from, take).await;
        if was_lost {
            // Whoever had it can have heard what the displays sent there.
            self.leave(to.spot.port).await;
        }
        let (way, listeners) = taken?;
        self.here.put(way.clone(), self.here.door().names.clone());
        if was_lost && let Err(e) = self.write_run(&way) {
            log::say(&format!("cannot write state/run.json: {e}"));
        }
        if way.spot != to.spot {
            log::say("it is as it was before");
            let _ = self.settle(way.spot).await;
        }
        Ok((way, listeners))
    }

    /// This port is or was somebody else's: what is still sent there is good for nothing. Whether a display was still there.
    pub(super) async fn void(self: &Arc<Self>, port: u16) -> bool {
        let own = Arc::clone(&self.displays);
        let left = tokio::task::spawn_blocking(move || own.leave(port)).await;
        left.unwrap_or(false)
    }

    /// The same, and those who are there are told.
    pub(super) async fn leave(self: &Arc<Self>, port: u16) {
        if self.void(port).await {
            let _ = self.tell().await;
        }
    }
}

/// Has `take` take the port again, or else as it was before, where that may be (`listen::again`). Whether another program had it meanwhile:
/// that one heard what the windows sent, and they can have the new token by then. So there is yet another one after it.
async fn retaken<T>(
    to: &Way,
    from: Spot,
    take: impl AsyncFn(Spot) -> Result<T, String>,
) -> (bool, Result<(Way, T), String>) {
    let was_lost = AtomicBool::new(false);
    let take = async |spot| {
        let taken = take(spot).await;
        taken.inspect_err(|why| {
            was_lost.store(true, Ordering::Relaxed);
            log::say(&format!("it can't listen again: {why}"));
        })
    };
    let taken = listen::again(to.spot, from, take).await;
    let was_lost = was_lost.load(Ordering::Relaxed);
    let taken = taken.and_then(|(taken, spot)| {
        let token = Arc::clone(&to.token);
        let same = Way { spot, token };
        let way = if was_lost { Way::new(spot)? } else { same };
        Ok((way, taken))
    });
    (was_lost, taken)
}

pub async fn read(State(shared): App) -> Answer {
    Ok(json(StatusCode::OK, &shared.told()))
}

/// A number as a port the server can have, or why it can't.
pub fn usable_port(port: i64) -> Result<u16, String> {
    let found = u16::try_from(port).ok().filter(|_| port >= FIRST);
    let port = found.ok_or_else(|| format!("A port is a number from {FIRST} to 65534."))?;
    if UNOPENED.contains(&port) {
        return Err(format!(
            "Browsers block port {port}. Choose a different port."
        ));
    }
    Ok(port)
}

pub async fn change(State(shared): App, body: Bytes) -> Answer {
    let WireMove { port, others } = said(&body)?;
    let no = |say: String| Wrong::new(StatusCode::UNPROCESSABLE_ENTITY, "port", say);
    let port = usable_port(port).map_err(no)?;
    // On its own, so it is done whole, also when whoever asked is gone.
    let own = Arc::clone(&shared);
    let done = tokio::spawn(async move { own.go(Spot { port, others }).await });
    done.await.map_err(|_| Wrong::failed())??;
    Ok(json(StatusCode::OK, &shared.told()))
}

#[test]
fn the_settings_say_only_what_isnt_usual() {
    let after = |mut settings: Value, port, others| {
        write(&mut settings, Spot { port, others });
        settings
    };
    let bare = value!({ "format": 1 });
    assert_eq!(after(bare.clone(), PORT, false), bare);
    let both = value!({ "format": 1, "network": { "port": 5000, "others": true } });
    assert_eq!(after(bare.clone(), 5000, true), both);
    assert_eq!(after(both, PORT, false), bare);
    let named = value!({ "format": 1, "network": { "names": ["desk.lan"], "port": 5000 } });
    let kept = value!({ "format": 1, "network": { "names": ["desk.lan"] } });
    assert_eq!(after(named, PORT, false), kept);
}

/// Nothing listens here: who has the port is only made up.
#[tokio::test(start_paused = true)]
async fn a_token_that_another_program_can_have_heard_is_good_for_nothing() {
    let spot = |others| Spot { port: 5000, others };
    for others in [true, false] {
        let to = Way::new(spot(others)).expect("a token");
        let free = async |_| Ok(());
        let (was_lost, taken) = retaken(&to, spot(!others), free).await;
        let (way, ()) = taken.expect("free");
        assert!(!was_lost && way.token == to.token, "the windows have it");

        let is_theirs = AtomicBool::new(true);
        let once = async |_| {
            let is_theirs = is_theirs.swap(false, Ordering::Relaxed);
            if is_theirs {
                Err("taken".into())
            } else {
                Ok(())
            }
        };
        let (was_lost, taken) = retaken(&to, spot(!others), once).await;
        let (way, ()) = taken.expect("free by then");
        assert!(was_lost && way.token != to.token, "others: {others}");
    }
}
