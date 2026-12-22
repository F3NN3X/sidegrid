//! The sensor API of Rust Panel and InfoPanel 2: one list of every reading of this PC, asked for once a second.
//!
//! It fills `pc`, `game` and `batteries`, and every reading, by the source and name it has there, as `sensors.<source>.<id>`.
mod batteries;
mod frames;
mod game;
mod generic;
mod pc;
mod programs;
mod units;
mod wire;

use crate::host::{Context, Run, Source};
use crate::reading::{Described, State, Stop};
use pc::Picks;
use programs::{Not, candidates, chosen, client, empty, place, readings, reads};
pub use programs::{Program, attempt, programs};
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
}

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
        &["pc", "game", "batteries", "sensors"]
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
    async fn read_one(&self, context: &Context, client: &reqwest::Client) -> Result<(), Stop> {
        let asked = chosen(context);
        let is_other = || chosen(context) != asked;
        let Some((base, mut body)) = self.found(context, client).await else {
            return Ok(());
        };
        reads(Some(&base));
        // The last answer that could be read.
        let mut last: Option<Arc<Vec<u8>>> = None;
        // None before the first one, which is always described: what is known by then is of the program that was read before.
        let mut described: Option<Vec<Described>> = None;
        let mut kinds = HashMap::new();
        // Nobody else holds it: the source runs once at a time.
        let mut kept = self.kept.lock().await;
        // The last state, so that it is only said again when it changes, or after waiting.
        let mut said: Option<State> = None;
        let mut waiting = false;
        let mut failed = 0;
        loop {
            let started = Instant::now();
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
                        context.publish(readings);
                        let now = if answer.sensors.is_empty() {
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
                match readings(client, &base).await {
                    Ok(body) => break Arc::new(body),
                    Err(why) => {
                        misses += 1;
                        // What it said may be too old by then, so the same answer is published again.
                        last = None;
                        context.state(State::Waiting);
                        waiting = true;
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

    /// Looks until something answers with readings, so that they are back within seconds of the app that has them.
    /// None when the source is told to stop.
    async fn found(
        &self,
        context: &Context,
        client: &reqwest::Client,
    ) -> Option<(String, Arc<Vec<u8>>)> {
        let mut said = None;
        loop {
            match find(context, client).await {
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

/// What is worth saying beside "ok": units that are not known or did not fit, and readings that were left out.
fn note(unknown: &units::Unknown, unfit: &units::Said, answer: &wire::Answer) -> Option<String> {
    let mut parts = Vec::new();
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
async fn parse(body: &Arc<Vec<u8>>) -> Result<wire::Answer, String> {
    if body.len() <= wire::PARSED_APART {
        return wire::parse(body);
    }
    let body = body.clone();
    tokio::task::spawn_blocking(move || wire::parse(&body))
        .await
        .map_err(|e| e.to_string())?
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

/// The first address that answers with readings: the one in the settings, or else those that the programs use.
async fn find(context: &Context, client: &reqwest::Client) -> Result<(String, Arc<Vec<u8>>), Stop> {
    let chosen = chosen(context);
    let mut found = Not::Nobody;
    for base in candidates(chosen.as_ref()) {
        let not = match readings(client, &base).await {
            Ok(body) => {
                let body = Arc::new(body);
                if parse(&body).await.is_ok() {
                    return Ok((base, body));
                }
                Not::Nonsense
            }
            Err(miss) => Not::from(&miss),
        };
        found = found.max(not);
    }
    if found == Not::Nobody && chosen.is_none() {
        let say = "Neither Rust Panel nor InfoPanel answers on this PC. Start one of them, with its Data API on, or give the address of another PC.";
        return Err(Stop::new("not-found", say));
    }
    Err(found.stop(place(chosen.as_ref())))
}
