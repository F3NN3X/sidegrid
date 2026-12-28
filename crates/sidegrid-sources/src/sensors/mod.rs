//! The sensor API of Rust Panel, which the owner's test builds of InfoPanel 1.4 have too (InfoPanel 2 has another, see below): one list of every reading of this PC, asked for once a second.
//!
//! InfoPanel 2 is read in its place when it is connected ([`infopanel`]), and fills the same.
//!
//! It fills `pc`, `game` and `batteries`, and every reading, by the source and name it has there, as `sensors.<source>.<id>`.
mod batteries;
mod frames;
mod game;
mod generic;
mod heart;
pub mod infopanel;
mod pc;
mod pictures;
mod programs;
pub mod rust_panel;
mod units;
mod wire;

use crate::connection::Secret;
use crate::host::{Context, Run, Source};
use crate::reading::{Described, State, Stop};
use pc::Picks;
use programs::{
    Client, Miss, Not, candidates, chosen, client, empty, is_usual_there, place, readings, reads,
};
pub use programs::{Program, Refusal, attempt, programs};
use rust_panel::Api;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// A reading is too old after this many seconds.
const ANSWER_WITHIN: Duration = Duration::from_secs(2);
/// This many answers in a row that fail, and the source says that it has stopped.
const FAILURES: u32 = 3;

pub struct SensorApi {
    every: Duration,
    within: Duration,
    kept: tokio::sync::Mutex<Kept>,
    infopanel: infopanel::StandIns,
}

/// The program that is read.
enum Found {
    /// One with the sensor API.
    Api(Api),
    InfoPanel(Box<infopanel::Reader>),
}

impl Found {
    fn place(&self) -> &str {
        match self {
            Self::Api(api) => &api.base,
            Self::InfoPanel(_) => infopanel::PLACE,
        }
    }

    async fn next(&mut self, client: &Client) -> Result<Body, Miss> {
        Ok(match self {
            Self::Api(api) => Body::Api(Arc::new(
                readings(client, &api.base, api.key.as_ref()).await?,
            )),
            Self::InfoPanel(reader) => Body::InfoPanel(reader.next(client).await?),
        })
    }
}

/// What it answered.
#[derive(Clone, PartialEq)]
enum Body {
    Api(Arc<Vec<u8>>),
    InfoPanel(Arc<infopanel::Told>),
}

/// While InfoPanel 2 is read and nothing was chosen, the others are looked for each time after this many answers: they come first.
/// The other way round too, while the one that is read has no readings at all.
const LOOKS: u32 = 10;

/// What is said of a connection that nobody reads.
const EXTRA: &str = "Not read now: the sensors come from another program.";

/// What is remembered from one answer to the next, also when the app that gives them is started again.
#[derive(Default)]
struct Kept {
    pc: pc::Memory,
    game: game::Game,
}

impl Default for SensorApi {
    fn default() -> Self {
        Self::every(Duration::from_secs(1))
    }
}

impl SensorApi {
    /// Asked this often, and given this long to answer.
    pub fn with_limits(every: Duration, within: Duration) -> Self {
        Self {
            every,
            within,
            kept: tokio::sync::Mutex::default(),
            infopanel: None,
        }
    }

    /// For tests: InfoPanel 2 listens on one of these ports, as this process, and they can become others.
    pub fn with_infopanel(mut self, ports: Arc<std::sync::Mutex<Vec<(u16, u32)>>>) -> Self {
        self.infopanel = Some(ports);
        self
    }

    pub fn every(every: Duration) -> Self {
        Self::with_limits(every, ANSWER_WITHIN)
    }
}

impl Source for SensorApi {
    fn id(&self) -> &'static str {
        "sensor-api"
    }

    fn declares(&self) -> &'static [&'static str] {
        // People know it by the last one.
        &["infopanel", "pc", "game", "batteries", "heart", "sensors"]
    }

    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(self.read(context))
    }
}

impl SensorApi {
    async fn read(&self, context: &Context) -> Result<(), Stop> {
        let client = client(self.within).map_err(|why| Stop::new("client", why))?;
        // Another address in the settings counts at once.
        while !context.stopping() {
            let ended = self.read_one(context, &client).await;
            reads(None);
            ended?;
        }
        Ok(())
    }

    /// Reads the program that is found first, until another one is chosen.
    async fn read_one(&self, context: &Context, client: &Client) -> Result<(), Stop> {
        let asked = chosen(context);
        let Some((mut found, mut body)) = self.found(context, client).await else {
            return Ok(());
        };
        let own = match &found {
            Found::Api(_) => None,
            Found::InfoPanel(reader) => Some(reader.connection.clone()),
        };
        let api = match &found {
            Found::Api(api) => Some(api.clone()),
            Found::InfoPanel(_) => None,
        };
        // Another program is chosen, or what was saved for the one that is read is another connection now.
        let is_other = || {
            let key = |api: &Api| key_at(asked.as_deref(), context) != api.key;
            chosen(context) != asked
                || (own.is_some() && infopanel::connection(context) != own)
                || api.as_ref().is_some_and(key)
        };
        let mut pictures = pictures::Pictures::default();
        reads(Some(found.place()));
        // The connection to InfoPanel 2 that is known not to be read, and the one that didn't help while there are no readings.
        let mut extra = None;
        let mut tried = infopanel::connection(context);
        let mut is_empty = false;
        // The last answer that could be read.
        let mut last: Option<Body> = None;
        // None before the first one, which is always described: what is known by then is of the program that was read before.
        let mut described: Option<Vec<Described>> = None;
        let mut kinds = HashMap::new();
        // Nobody else holds it: the source runs once at a time.
        let mut kept = self.kept.lock().await;
        // The last state, so that it is only said again when it changes, or after waiting.
        let mut said: Option<State> = None;
        let mut waiting = false;
        let mut failed = 0;
        let mut answers = 0;
        // Nobody waits for it: where nothing listens, that can take seconds.
        let mut first: Option<tokio::task::JoinHandle<bool>> = None;
        loop {
            let started = Instant::now();
            answers += 1;
            if first.as_ref().is_some_and(|look| look.is_finished())
                && let Some(look) = first.take()
                && look.await.unwrap_or(false)
            {
                context.state(State::Waiting);
                return Ok(());
            }
            if own.is_some() && asked.is_none() && first.is_none() && answers % LOOKS == 0 {
                first = Some(tokio::spawn(is_usual_there(client.clone())));
            }
            if pictures.came(context).await || pictures.is_due() {
                last = None;
            }
            if last.as_ref() == Some(&body) {
                // The same answer twice (the API keeps one for a moment) says nothing new, only that it is still so.
                context.fresh();
                if std::mem::take(&mut waiting)
                    && let Some(said) = &said
                {
                    context.state(said.clone());
                }
            } else {
                match parse(&body).await {
                    Ok(answer) => {
                        let every = generic::all(&answer.sensors, &mut kinds);
                        if described.as_ref() != Some(&every.described) {
                            context.describe(every.described.clone());
                            described = Some(every.described);
                        }
                        let unfit = units::Said::default();
                        let picks = Picks {
                            cpu: text_setting(context, "pc.cpu"),
                            gpu: text_setting(context, "pc.gpu"),
                            adapter: text_setting(context, "pc.adapter"),
                        };
                        let mut readings = every.readings;
                        if let Some(api) = &api {
                            pictures.put(&answer.sensors, &mut readings, context, client, api);
                        }
                        readings.extend(pc::readings(
                            &answer.sensors,
                            &picks,
                            game::power_limit(&answer.sensors),
                            &mut kept.pc,
                            started,
                            &unfit,
                        ));
                        let now = game::Now {
                            at: started,
                            unix: unix_millis(),
                        };
                        let wants = |name: &str| context.wanted(name);
                        readings.extend(game::readings(
                            &answer,
                            &mut kept.game,
                            now,
                            wants,
                            &unfit,
                        ));
                        readings.push(batteries::readings(&answer.sensors, &unfit));
                        readings.extend(heart::readings(&answer.sensors));
                        context.publish(readings);
                        is_empty = answer.sensors.is_empty();
                        let now = if is_empty {
                            // Displays hear it too, and what the program calls itself isn't for them.
                            State::Stopped {
                                code: "empty".into(),
                                say: empty(None),
                            }
                        } else {
                            State::Ok {
                                note: note(&every.unknown, &unfit, &answer),
                            }
                        };
                        if std::mem::take(&mut waiting) || said.as_ref() != Some(&now) {
                            context.state(now.clone());
                            // Its connection says it too: what it can't read is no error.
                            if let (Some(own), State::Ok { .. }) = (&own, &now) {
                                infopanel::say(context, own, now.clone());
                            }
                            said = Some(now);
                        }
                        failed = 0;
                        last = Some(body);
                    }
                    Err(why) => {
                        context.log(&format!("an answer that cannot be read: {why}"));
                        failed += 1;
                        last = None;
                    }
                }
            }
            if own.is_none() {
                let connected = infopanel::connection(context);
                if is_empty && asked.is_none() {
                    let is_time = connected != tried || answers % LOOKS == 0;
                    if connected.is_some() && is_time {
                        return Ok(());
                    }
                    (tried, extra) = (connected, None);
                } else {
                    if let Some(connection) = connected.as_ref().filter(|_| connected != extra) {
                        let note = Some(EXTRA.into());
                        infopanel::say(context, connection, State::Ok { note });
                    }
                    extra = connected;
                }
            }
            if failed >= FAILURES {
                return Err(Not::Nonsense.stop(place(asked.as_ref())));
            }
            if !context
                .pause(self.every.saturating_sub(started.elapsed()))
                .await
            {
                return Ok(());
            }
            if is_other() {
                context.state(State::Waiting);
                return Ok(());
            }
            let mut misses = 0;
            body = loop {
                match found.next(client).await {
                    Ok(body) => break body,
                    Err(why) => {
                        misses += 1;
                        // What it said may be too old by then, so the same answer is published again.
                        last = None;
                        context.state(State::Waiting);
                        waiting = true;
                        // It is looked for again, and what is wrong is said there: it can have another port by now.
                        let is_refused = matches!(why, Miss::Pair);
                        if is_refused || (misses >= FAILURES && own.is_some()) {
                            return Ok(());
                        }
                        if misses >= FAILURES {
                            return Err(match Not::from(&why) {
                                Not::Nobody => Stop::new(
                                    "gone",
                                    format!("The sensor program does not answer any more: {why}."),
                                ),
                                not => not.stop(place(asked.as_ref())),
                            });
                        }
                        if !context.pause(self.every).await || is_other() {
                            return Ok(());
                        }
                    }
                }
            };
        }
    }

    /// The first that has readings: the one in the settings, or else those that the programs use, and then InfoPanel 2. One that answers
    /// and has none is taken when nobody has any.
    async fn find(&self, context: &Context, client: &Client) -> Result<(Found, Body), Stop> {
        let chosen = chosen(context);
        let is_infopanel = chosen.as_deref() == Some(infopanel::PLACE);
        let mut found = Not::Nobody;
        let mut empty = None;
        let bases = candidates(chosen.as_ref()).into_iter();
        for base in bases.filter(|_| !is_infopanel) {
            let key = key_at(chosen.as_deref(), context);
            let not = match readings(client, &base, key.as_ref()).await {
                Ok(body) => {
                    let body = Body::Api(Arc::new(body));
                    match parse(&body).await {
                        Ok(answer) if !answer.sensors.is_empty() => {
                            return Ok((Found::Api(Api { base, key }), body));
                        }
                        Ok(_) => {
                            empty.get_or_insert((Found::Api(Api { base, key }), body));
                            continue;
                        }
                        Err(_) => Not::Nonsense,
                    }
                }
                Err(Miss::Pair) if chosen.is_some() => {
                    return Err(rust_panel::refused(key.is_some()));
                }
                Err(miss) => Not::from(&miss),
            };
            found = found.max(not);
        }
        let connection = infopanel::connection(context);
        if is_infopanel || (chosen.is_none() && connection.is_some()) {
            let opened = infopanel::Reader::open(client, connection.clone(), &self.infopanel).await;
            let state = match &opened {
                Ok(_) => State::Ok { note: None },
                Err(Stop { code, say }) => State::Stopped {
                    code: code.to_string(),
                    say: say.clone(),
                },
            };
            if let Some(connection) = &connection {
                infopanel::say(context, connection, state);
            }
            return match opened {
                Ok((reader, told)) => {
                    Ok((Found::InfoPanel(Box::new(reader)), Body::InfoPanel(told)))
                }
                Err(why) => empty.ok_or(why),
            };
        }
        if let Some(empty) = empty {
            return Ok(empty);
        }
        if found == Not::Nobody && chosen.is_none() {
            let say = "Rust Panel doesn't answer on this PC, and InfoPanel 2 isn't connected. Start Rust Panel, with its Data API on, connect InfoPanel 2, or give the address of another PC.";
            return Err(Stop::new("not-found", say));
        }
        Err(found.stop(place(chosen.as_ref())))
    }

    /// Looks until something answers with readings, so that they are back within seconds of the app that has them.
    /// None when the source is told to stop.
    async fn found(&self, context: &Context, client: &Client) -> Option<(Found, Body)> {
        let mut said = None;
        loop {
            match self.find(context, client).await {
                Ok(found) => return Some(found),
                Err(Stop { code, say }) => {
                    if said.as_ref() != Some(&say) {
                        context.state(State::Stopped {
                            code: code.to_string(),
                            say: say.clone(),
                        });
                        said = Some(say);
                    }
                }
            }
            if !context.pause(self.every * 2).await {
                return None;
            }
        }
    }
}

/// The key for the address that was chosen. One that is found by itself is on this PC and needs none.
fn key_at(chosen: Option<&str>, context: &Context) -> Option<Secret> {
    rust_panel::key_for(chosen?, &context.connections_of(rust_panel::ID))
}

/// What is worth saying beside "ok": units that are not known or did not fit, and readings that were left out.
fn note(unknown: &units::Unknown, unfit: &units::Said, answer: &wire::Answer) -> Option<String> {
    let mut parts: Vec<String> = answer.notes.iter().map(|note| note.to_string()).collect();
    if !unknown.is_empty() {
        parts.push(format!(
            "Units that are not known: {}.",
            unknown.list().join(", ")
        ));
    }
    let unfit = unfit.list();
    if !unfit.is_empty() {
        parts.push(format!(
            "Units that do not fit their value: {}.",
            unfit.join(", ")
        ));
    }
    if answer.cut > 0 {
        parts.push(format!(
            "Only the first {} readings are used, {} more are left out.",
            wire::MOST,
            answer.cut
        ));
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// A large answer is read on a thread of its own, so that no other source waits for it.
async fn parse(body: &Body) -> Result<Arc<wire::Answer>, String> {
    let body = match body {
        Body::Api(body) => body.clone(),
        Body::InfoPanel(told) => return Ok(told.answer.clone()),
    };
    if body.len() <= wire::PARSED_APART {
        return wire::parse(&body).map(Arc::new);
    }
    let parsed = tokio::task::spawn_blocking(move || wire::parse(&body)).await;
    parsed.map_err(|e| e.to_string())?.map(Arc::new)
}

fn unix_millis() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_millis() as i64)
}

fn text_setting(context: &Context, path: &str) -> Option<String> {
    context
        .setting(path)
        .and_then(|v| v.as_str().map(str::to_string))
        .filter(|s| !s.is_empty())
}
