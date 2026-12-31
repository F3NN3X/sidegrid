//! The sensor API of Rust Panel, which the owner's test builds of InfoPanel 1.4 have too (InfoPanel 2 has another, see below): one list of every reading of this PC, asked for once a second.
//!
//! InfoPanel 2 is read in its place when it is connected ([`infopanel`]), and fills the same.
//!
//! It fills `pc`, `game` and `batteries`, and every reading, by the source and name it has there, as `sensors.<source>.<id>`.
mod batteries;
mod extra;
mod frames;
mod game;
mod generic;
mod heart;
pub mod infopanel;
pub mod others;
mod pc;
mod pictures;
mod private;
mod programs;
mod reader;
pub mod rust_panel;
mod units;
mod wire;

use crate::host::{Context, Run, Source};
use crate::reading::{Described, State, Stop};
pub use extra::{Extra, Share};
pub use others::OtherPcs;
use pc::Picks;
use programs::{Client, Miss, Not, TOO_LARGE, chosen, client, empty, is_usual_there, place, reads};
pub use programs::{Program, Refusal, attempt, programs};
use reader::{Body, Found, find, key_at, note, parse};
use rust_panel::Api;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A reading is too old after this many seconds.
const ANSWER_WITHIN: Duration = Duration::from_secs(2);
/// This many answers in a row that fail, and the source says that it has stopped.
const FAILURES: u32 = 3;

pub struct SensorApi {
    every: Duration,
    within: Duration,
    kept: tokio::sync::Mutex<Kept>,
    infopanel: infopanel::StandIns,
    share: Arc<Share>,
    stay: Option<Duration>,
}

/// While InfoPanel 2 is read and nothing was chosen, the others are looked for at once and each time after this many answers: they come first.
/// The other way round too, while the one that is read has no readings at all.
const LOOKS: u32 = 10;
/// So many looks for a program pass over a port that nothing takes at once: at a start somebody waits for the values, and the programs start
/// then too. Later looks give each port its time, for one that is slow to take a connection, and so that it isn't looked more often all day.
const QUICK: u32 = 10;

/// What is said of a connection that nobody reads.
const EXTRA: &str = "Inactive. Another app supplies sensor data.";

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
            share: Arc::default(),
            stay: None,
        }
    }

    /// What it reads is there for the sources with one program each too.
    pub fn sharing(mut self, share: &Arc<Share>) -> Self {
        self.share = Arc::clone(share);
        self
    }

    /// For tests: InfoPanel 2 listens on one of these ports, as this process, and they can become others.
    pub fn with_infopanel(mut self, ports: Arc<std::sync::Mutex<Vec<(u16, u32)>>>) -> Self {
        self.infopanel = Some(ports);
        self
    }

    /// For tests: a picture stays for this long after the last who asked for it.
    pub fn with_stay(self, stay: Duration) -> Self {
        Self {
            stay: Some(stay),
            ..self
        }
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
        // How often it was looked in vain.
        let mut looks = 0;
        // Another address in the settings counts at once.
        while !context.stopping() {
            let ended = self.read_one(context, &client, &mut looks).await;
            reads(None);
            self.share.none();
            // The program that is read next has pictures of its own.
            pictures::leave_all(context, generic::Front::Main);
            ended?;
        }
        Ok(())
    }

    /// Reads the program that is found first, until another one is chosen.
    async fn read_one(
        &self,
        context: &Context,
        client: &Client,
        looks: &mut u32,
    ) -> Result<(), Stop> {
        let asked = chosen(context);
        let Some((mut found, mut body)) = self.found(context, client, looks).await else {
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
        pictures.stay = self.stay;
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
                // It answered, however slow it was to: it isn't passed over now.
                *looks = QUICK;
                context.state(State::Waiting);
                return Ok(());
            }
            let is_time = answers == 1 || answers % LOOKS == 0;
            if own.is_some() && asked.is_none() && first.is_none() && is_time {
                first = Some(tokio::spawn(is_usual_there(client.clone())));
            }
            if pictures.came(context).await || pictures.is_due() {
                last = None;
            }
            if last.as_ref() == Some(&body) {
                // The same answer twice (the API keeps one for a moment) says nothing new, only that it is still so.
                context.fresh();
                self.share.again();
                if std::mem::take(&mut waiting)
                    && let Some(said) = &said
                {
                    context.state(said.clone());
                }
            } else {
                match parse(&body).await {
                    Ok(answer) => {
                        self.share.told(found.place(), api.as_ref(), &answer);
                        let every = generic::all(generic::Front::Main, &answer.sensors, &mut kinds);
                        generic::forget(&mut kinds, &every.described, 2 * wire::MOST);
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
                            pictures.put(
                                generic::Front::Main,
                                &answer.sensors,
                                &mut readings,
                                context,
                                client,
                                api,
                            );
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
                            unix: jiff::Timestamp::now().as_millisecond(),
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
                        self.share.measured(&readings, started);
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
                    // Read beside this one, it says itself how it is doing.
                    let is_new = connected != extra && !self.share.has_infopanel();
                    if let Some(connection) = connected.as_ref().filter(|_| is_new) {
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
                        let is_sure = matches!(why, Miss::Pair | Miss::Large);
                        if is_sure || (misses >= FAILURES && own.is_some()) {
                            return Ok(());
                        }
                        if misses >= FAILURES {
                            return Err(match Not::from(&why) {
                                Not::Nobody => Stop::new(
                                    "gone",
                                    format!(
                                        "Sensor app stopped responding. Check that it's running. Details: {why}."
                                    ),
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

    /// Looks until something answers with readings, so that they are back within seconds of the app that has them.
    /// None when the source is told to stop.
    async fn found(
        &self,
        context: &Context,
        client: &Client,
        looks: &mut u32,
    ) -> Option<(Found, Body)> {
        let mut said = None;
        loop {
            match find(context, client, &self.infopanel, *looks < QUICK).await {
                Ok(found) => {
                    *looks = 0;
                    return Some(found);
                }
                Err(Stop { code, say }) => {
                    *looks = looks.saturating_add(1);
                    if code == TOO_LARGE {
                        context.log_once(TOO_LARGE, &say);
                    }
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

fn text_setting(context: &Context, path: &str) -> Option<String> {
    context
        .setting(path)
        .and_then(|v| v.as_str().map(str::to_string))
        .filter(|s| !s.is_empty())
}
