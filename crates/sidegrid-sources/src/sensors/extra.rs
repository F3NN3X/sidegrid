//! One of the two programs by its own name, whichever is the main one: `sensors-rust-panel.*` and `sensors-infopanel.*`. Only while
//! somebody asks for a value of it. When it is the main one its answer is taken from there, and it isn't asked twice.
use super::generic::{self, Front};
use super::programs::{
    Client, Miss, Not, TOO_LARGE, chosen, client, empty, is_same, large, real, title_of,
    usual_first,
};
use super::reader::{Body, Found, note, parse};
use super::rust_panel::Api;
use super::{ANSWER_WITHIN, EXTRA, FAILURES, infopanel, pictures, units, wire};
use crate::host::{Context, Run, Source};
use crate::reading::{Described, Kind, Reading, State, Stop};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(2);
/// It is read for this long after the last one who asked.
const IDLE: Duration = Duration::from_secs(30);
/// While nobody asks, that is looked at so many times in the time between two answers.
const LOOKS: u32 = 4;
const RUST_PANEL: &str = "Rust Panel";
const NO_RUST_PANEL: &str = "Rust Panel isn't running on this PC, or its Data API is off.";
const NO_INFOPANEL: &str = "InfoPanel 2 isn't running.";

/// What the main one has now, for the source that has the same program by its name.
#[derive(Clone)]
pub(super) struct Main {
    place: String,
    api: Option<Api>,
    answer: Arc<wire::Answer>,
    /// When that was still so.
    at: Instant,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The power that was said last.
#[derive(Clone)]
pub struct Watts {
    pub at: Instant,
    /// Of the processors, and of the graphics cards that aren't in one.
    pub cpu: Option<f64>,
    pub gpu: Option<f64>,
    /// Every other sensor of power, by its id in `pc.sensors`.
    all: Vec<(String, f64)>,
}

impl Watts {
    pub fn of(&self, id: &str) -> Option<f64> {
        self.all.iter().find(|(one, _)| one == id).map(|(_, w)| *w)
    }
}

/// What the three sources know of each other.
#[derive(Default)]
pub struct Share {
    main: Mutex<Option<Main>>,
    /// The connection to InfoPanel 2 is read beside the main one, which then says nothing of it.
    has_infopanel: AtomicBool,
    watts: Mutex<Option<Watts>>,
}

impl Share {
    /// None while no sensor program is read.
    pub fn watts(&self) -> Option<Watts> {
        lock(&self.watts).clone()
    }

    /// Takes the power out of what is published.
    pub(crate) fn measured(&self, readings: &[Reading], at: Instant) {
        let of = |name: &str| readings.iter().find(|r| r.name == name).map(|r| &r.value);
        let rows = of("pc.sensors").and_then(Value::as_array);
        let one = |row: &Value| {
            let power = row["power"].as_f64().filter(|_| row["part"].is_null())?;
            Some((row["id"].as_str()?.to_string(), power))
        };
        let parts = of("power.parts").and_then(Value::as_array);
        let sum = |kind: &str| {
            let own = parts
                .into_iter()
                .flatten()
                .filter(|row| row["kind"] == kind);
            own.filter_map(|row| row["power"].as_f64())
                .reduce(|a, b| a + b)
        };
        *lock(&self.watts) = Some(Watts {
            at,
            cpu: sum("cpu"),
            gpu: sum("gpu"),
            all: rows.into_iter().flatten().filter_map(one).collect(),
        });
    }

    fn main(&self) -> MutexGuard<'_, Option<Main>> {
        lock(&self.main)
    }

    /// The main one said this.
    pub(super) fn told(&self, place: &str, api: Option<&Api>, answer: &Arc<wire::Answer>) {
        *self.main() = Some(Main {
            place: place.to_string(),
            api: api.cloned(),
            answer: Arc::clone(answer),
            at: Instant::now(),
        });
    }

    /// The same as before.
    pub(super) fn again(&self) {
        if let Some(main) = self.main().as_mut() {
            main.at = Instant::now();
        }
        if let Some(watts) = lock(&self.watts).as_mut() {
            watts.at = Instant::now();
        }
    }

    /// No program is the main one now.
    pub(super) fn none(&self) {
        *self.main() = None;
        *lock(&self.watts) = None;
    }

    /// What the main one has heard of this place, when that is no older than this.
    pub(super) fn fresh_at(&self, place: &str, most: Duration) -> Option<(Arc<wire::Answer>, Api)> {
        let main = self.main().clone()?;
        let is_it = is_same(&main.place, place) && main.at.elapsed() < most;
        is_it.then_some((main.answer, main.api?))
    }

    pub(super) fn has_infopanel(&self) -> bool {
        self.has_infopanel.load(Ordering::SeqCst)
    }
}

/// A sensor program under its own name.
pub struct Extra {
    /// Never the main one: that is [`super::SensorApi`].
    who: Front<'static>,
    share: Arc<Share>,
    every: Duration,
    idle: Duration,
    /// For tests: where Rust Panel is.
    at: Option<String>,
    /// For tests: where InfoPanel 2 is.
    infopanel: infopanel::StandIns,
}

/// What it said now.
enum Now {
    Told(Arc<wire::Answer>, Option<Api>),
    /// Nothing, and that can be over with the next one.
    Silent,
    Not(Stop),
}

/// What is kept from one answer to the next.
#[derive(Default)]
struct Kept {
    found: Option<Found>,
    /// It was there when it was looked for last.
    is_well: bool,
    /// What was read last, and what it said.
    body: Option<(Body, Arc<wire::Answer>)>,
    /// When the main one had what was taken from it.
    main_at: Option<Instant>,
    misses: u32,
    /// The answer that `every` is made of.
    answer: Option<Arc<wire::Answer>>,
    every: Option<generic::Everything>,
    kinds: HashMap<String, Kind>,
    described: Vec<Described>,
    pictures: pictures::Pictures,
    /// The names that were published last.
    names: Vec<String>,
    said: Option<State>,
}

impl Extra {
    pub fn rust_panel(share: Arc<Share>) -> Self {
        Self::of(Front::RustPanel, share)
    }

    pub fn infopanel(share: Arc<Share>) -> Self {
        Self::of(Front::InfoPanel, share)
    }

    fn of(who: Front<'static>, share: Arc<Share>) -> Self {
        Self {
            who,
            share,
            every: EVERY,
            idle: IDLE,
            at: None,
            infopanel: None,
        }
    }

    /// For tests: asked this often, and for this long after the last one who wanted it.
    pub fn with_limits(self, every: Duration, idle: Duration) -> Self {
        Self {
            every,
            idle,
            ..self
        }
    }

    /// For tests: Rust Panel is here.
    pub fn at(self, address: &str) -> Self {
        let at = Some(address.to_string());
        Self { at, ..self }
    }

    /// For tests, as [`super::SensorApi::with_infopanel`].
    pub fn with_infopanel(self, ports: Arc<Mutex<Vec<(u16, u32)>>>) -> Self {
        let infopanel = Some(ports);
        Self { infopanel, ..self }
    }

    /// Where it is, as the main one has it.
    fn place(&self) -> Option<String> {
        match self.who {
            Front::InfoPanel => Some(infopanel::PLACE.to_string()),
            Front::RustPanel | Front::Main | Front::Pc(_) => self.at.clone().or_else(usual_first),
        }
    }

    /// Whether the main one reads it, or is told to.
    fn is_mains(&self, context: &Context) -> bool {
        match chosen(context) {
            Some(address) => match real(&address) {
                Some(address) => self.is_at(&address),
                None => self.place().is_none(),
            },
            // While the main one reads nothing, somebody else has to.
            None => self
                .share
                .main()
                .as_ref()
                .is_some_and(|main| self.is_at(&main.place)),
        }
    }

    fn is_at(&self, address: &str) -> bool {
        self.place().is_some_and(|own| is_same(&own, address))
    }

    fn not_there(&self) -> Stop {
        match self.who {
            Front::RustPanel | Front::Main | Front::Pc(_) => Stop::new("not-found", NO_RUST_PANEL),
            Front::InfoPanel => Stop::new("not-running", NO_INFOPANEL),
        }
    }
}

impl Source for Extra {
    fn id(&self) -> &'static str {
        match self.who {
            Front::RustPanel | Front::Main | Front::Pc(_) => "sensors-rust-panel",
            Front::InfoPanel => "sensors-infopanel",
        }
    }

    fn declares(&self) -> &'static [&'static str] {
        match self.who {
            Front::RustPanel | Front::Main | Front::Pc(_) => &["sensors-rust-panel"],
            Front::InfoPanel => &["sensors-infopanel"],
        }
    }

    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(self.read(context))
    }
}

impl Extra {
    async fn read(&self, context: &Context) -> Result<(), Stop> {
        let client = client(ANSWER_WITHIN).map_err(|why| Stop::new("client", why))?;
        let below = format!("{}.*", self.id());
        let mut kept = Kept::default();
        let mut asked: Option<Instant> = None;
        self.share_infopanel(false);
        loop {
            let started = Instant::now();
            if context.wanted(&below) {
                asked = Some(started);
            }
            let is_asked = asked.is_some_and(|at| at.elapsed() < self.idle);
            // What it had isn't there to be chosen once it isn't connected.
            let is_cut_off =
                self.who == Front::InfoPanel && infopanel::connection(context).is_none();
            if is_cut_off && !kept.described.is_empty() {
                kept.described.clear();
                context.describe(Vec::new());
            }
            let wait = if is_asked {
                self.once(context, &client, &mut kept).await;
                self.every.saturating_sub(started.elapsed())
            } else {
                if asked.take().is_some() {
                    self.rest(context, &mut kept);
                }
                self.every / LOOKS
            };
            if !context.pause(wait).await {
                self.share_infopanel(false);
                return Ok(());
            }
        }
    }

    fn share_infopanel(&self, is_read: bool) {
        if self.who == Front::InfoPanel {
            self.share.has_infopanel.store(is_read, Ordering::SeqCst);
        }
    }

    /// Nobody asks any more, so there is nothing to choose of it either.
    fn rest(&self, context: &Context, kept: &mut Kept) {
        let connection = infopanel::connection(context).filter(|_| self.who == Front::InfoPanel);
        let has_other = self
            .share
            .main()
            .as_ref()
            .is_some_and(|main| !self.is_at(&main.place));
        // What is wrong with it still is.
        if let Some(connection) = connection.filter(|_| kept.is_well && has_other) {
            let note = Some(EXTRA.into());
            infopanel::say(context, &connection, State::Ok { note });
        }
        self.share_infopanel(false);
        if !kept.described.is_empty() {
            context.describe(Vec::new());
        }
        pictures::leave_all(context, self.who);
        *kept = Kept {
            pictures: kept.pictures.rested(),
            kinds: std::mem::take(&mut kept.kinds),
            ..Kept::default()
        };
        context.state(State::Waiting);
    }

    async fn once(&self, context: &Context, client: &Client, kept: &mut Kept) {
        let is_mains = self.is_mains(context);
        self.share_infopanel(!is_mains);
        let now = if is_mains {
            (kept.found, kept.body) = (None, None);
            self.of_main(kept)
        } else {
            self.own(context, client, kept).await
        };
        let state = match now {
            Now::Told(answer, api) => {
                kept.misses = 0;
                self.publish(context, client, kept, &answer, api.as_ref())
                    .await
            }
            Now::Silent => {
                // What it had can be too old by then, so it is published again.
                kept.names.clear();
                kept.misses += 1;
                if kept.misses < FAILURES {
                    return;
                }
                kept.found = None;
                self.not_there().into_state()
            }
            Now::Not(why) => {
                kept.names.clear();
                if why.code == TOO_LARGE {
                    context.log_once(TOO_LARGE, &why.say);
                }
                why.into_state()
            }
        };
        if kept.said.as_ref() != Some(&state) {
            context.state(state.clone());
            kept.said = Some(state);
        }
    }

    /// What the main one has of it, when that is new or still so.
    fn of_main(&self, kept: &mut Kept) -> Now {
        let main = self.share.main().clone();
        // It can look for another one by itself.
        let main = main.filter(|main| self.is_at(&main.place));
        match main.filter(|main| kept.main_at != Some(main.at)) {
            Some(main) => {
                kept.main_at = Some(main.at);
                Now::Told(main.answer, main.api)
            }
            None => Now::Silent,
        }
    }

    async fn own(&self, context: &Context, client: &Client, kept: &mut Kept) -> Now {
        let is_other = matches!(&kept.found, Some(Found::InfoPanel(reader))
            if infopanel::connection(context).as_ref() != Some(&reader.connection));
        if is_other {
            kept.found = None;
        }
        let body = match &mut kept.found {
            Some(found) => match found.next(client).await {
                Ok(body) => body,
                Err(Miss::Large) => {
                    // It is there. Whoever looks for it anew says that of its connection too.
                    kept.found = None;
                    return Now::Not(match self.who {
                        Front::InfoPanel => large("InfoPanel 2", wire::LARGEST),
                        _ => large(RUST_PANEL, wire::LARGEST),
                    });
                }
                Err(_) => return Now::Silent,
            },
            None => match self.open(context, client).await {
                Ok((found, body)) => {
                    kept.is_well = true;
                    kept.found = Some(found);
                    body
                }
                Err(why) => {
                    kept.is_well = false;
                    return Now::Not(why);
                }
            },
        };
        let api = match &kept.found {
            Some(Found::Api(api)) => Some(api.clone()),
            _ => None,
        };
        if let Some((_, answer)) = kept.body.as_ref().filter(|(last, _)| *last == body) {
            return Now::Told(Arc::clone(answer), api);
        }
        match parse(&body).await {
            Ok(answer) => {
                kept.body = Some((body, Arc::clone(&answer)));
                Now::Told(answer, api)
            }
            Err(_) => Now::Silent,
        }
    }

    /// Looks for it, and says of InfoPanel's connection how it went.
    async fn open(&self, context: &Context, client: &Client) -> Result<(Found, Body), Stop> {
        if self.who == Front::InfoPanel {
            let connection = infopanel::connection(context);
            let opened = infopanel::Reader::open(client, connection.clone(), &self.infopanel).await;
            if let Some(connection) = &connection {
                let state = match &opened {
                    Ok(_) => State::Ok { note: None },
                    Err(why) => why.clone().into_state(),
                };
                infopanel::say(context, connection, state);
            }
            let (reader, told) = opened?;
            return Ok((Found::InfoPanel(Box::new(reader)), Body::InfoPanel(told)));
        }
        let base = self.place().ok_or_else(|| self.not_there())?;
        // A test build of InfoPanel can be there too, and has the same readings by the same names.
        let title = title_of(client, &base).await;
        if title.is_some_and(|title| !title.starts_with(RUST_PANEL)) {
            return Err(self.not_there());
        }
        let mut found = Found::Api(Api { base, key: None });
        match found.next(client).await {
            Ok(body) => Ok((found, body)),
            Err(Miss::Gone(_)) => Err(self.not_there()),
            Err(miss) => Err(Not::from(&miss).stop("on this PC")),
        }
    }

    /// Only what is asked for, and how it is doing.
    async fn publish(
        &self,
        context: &Context,
        client: &Client,
        kept: &mut Kept,
        answer: &Arc<wire::Answer>,
        api: Option<&Api>,
    ) -> State {
        let is_same = kept
            .answer
            .as_ref()
            .is_some_and(|last| Arc::ptr_eq(last, answer));
        if !is_same {
            let every = generic::all(self.who, &answer.sensors, &mut kept.kinds);
            generic::forget(&mut kept.kinds, &every.described, 2 * wire::MOST);
            if kept.described != every.described {
                context.describe(every.described.clone());
                kept.described.clone_from(&every.described);
            }
            kept.every = Some(every);
            kept.answer = Some(Arc::clone(answer));
        }
        let every = kept.every.as_ref();
        let wanted = every.into_iter().flat_map(|every| &every.readings);
        let mut readings: Vec<_> = wanted
            .filter(|reading| context.wanted(&reading.name))
            .cloned()
            .collect();
        let names: Vec<_> = readings.iter().map(|one| one.name.clone()).collect();
        let has_pictures = kept.pictures.came(context).await || kept.pictures.is_due();
        if is_same && !has_pictures && names == kept.names && kept.said.is_some() {
            context.fresh();
        } else {
            if let Some(api) = api {
                kept.pictures.stay = Some(self.idle);
                kept.pictures.put(
                    self.who,
                    &answer.sensors,
                    &mut readings,
                    context,
                    client,
                    api,
                );
            }
            context.publish(readings);
            kept.names = names;
        }
        if answer.sensors.is_empty() {
            let who = match self.who {
                Front::RustPanel | Front::Main | Front::Pc(_) => RUST_PANEL,
                Front::InfoPanel => "InfoPanel 2",
            };
            return Stop::new("empty", empty(Some(who.into()))).into_state();
        }
        let unknown = kept.every.as_ref().map(|every| &every.unknown);
        State::Ok {
            note: unknown.and_then(|unknown| note(unknown, &units::Said::default(), answer)),
        }
    }
}
