//! The sensor API of Rust Panel and InfoPanel 2: one list of every reading of this PC, asked for once a second.
//!
//! It fills `pc`, `game` and `batteries`, and every reading, by the source and name it has there, as `sensors.<source>.<id>`.
mod batteries;
mod frames;
mod game;
mod generic;
mod pc;
mod units;
mod wire;

use crate::host::{Context, Run, Source};
use crate::reading::{Described, State, Stop};
use pc::Picks;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Where Rust Panel and InfoPanel 2 listen, in the order they are asked.
const ADDRESSES: [&str; 2] = ["http://127.0.0.1:39210", "http://127.0.0.1:3921"];
/// A reading is too old after this many seconds.
const ANSWER_WITHIN: Duration = Duration::from_secs(2);
/// This many answers in a row that fail, and the source says that it has stopped.
const FAILURES: u32 = 3;
/// The crypto of rustls is chosen once for the process.
static PROVIDER: std::sync::Once = std::sync::Once::new();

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
        // ring has no post-quantum key exchange, which rustls says by deprecating it; it is what builds without a C compiler.
        #[allow(deprecated)]
        PROVIDER.call_once(|| {
            let _ = rustls::crypto::ring::default_provider().install_default();
        });
        let client = reqwest::Client::builder()
            .timeout(self.within)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| Stop::new("client", e.to_string()))?;
        let Some((base, mut body)) = self.found(context, &client).await else {
            return Ok(());
        };
        // The last answer that could be read.
        let mut last: Option<Arc<Vec<u8>>> = None;
        let mut described = Vec::<Described>::new();
        let mut kinds = HashMap::new();
        // Nobody else holds it: the source runs once at a time.
        let mut kept = self.kept.lock().await;
        // What the state said last beside "ok", so that it is only said again when it changes, or after waiting.
        let mut said: Option<Option<String>> = None;
        let mut waiting = false;
        let mut failed = 0;
        loop {
            let started = Instant::now();
            if last.as_ref() == Some(&body) {
                // The same answer twice (the API keeps one for a moment) says nothing new, only that it is still so.
                context.fresh();
                if std::mem::take(&mut waiting) {
                    context.state(State::Ok {
                        note: said.clone().flatten(),
                    });
                }
            } else {
                match parse(&body).await {
                    Ok(answer) => {
                        let every = generic::all(&answer.sensors, &mut kinds);
                        if every.described != described {
                            context.describe(every.described.clone());
                            described = every.described;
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
                        let now = note(&every.unknown, &unfit, &answer);
                        if std::mem::take(&mut waiting) || said.as_ref() != Some(&now) {
                            context.state(State::Ok { note: now.clone() });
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
                return Err(Stop::new(
                    "unreadable",
                    "The sensor API answers with something else than readings.",
                ));
            }
            if !context
                .pause(self.every.saturating_sub(started.elapsed()))
                .await
            {
                return Ok(());
            }
            let mut misses = 0;
            body = loop {
                match get(&client, &base).await {
                    Ok(body) => break Arc::new(body),
                    Err(why) => {
                        misses += 1;
                        // What it said may be too old by then, so the same answer is published again.
                        last = None;
                        context.state(State::Waiting);
                        waiting = true;
                        if misses >= FAILURES {
                            return Err(Stop::new(
                                "gone",
                                format!("The sensor API at {base} does not answer: {why}."),
                            ));
                        }
                        if !context.pause(self.every).await {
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

/// The first address that answers with readings: the one in the settings, or else the two that the apps use.
async fn find(context: &Context, client: &reqwest::Client) -> Result<(String, Arc<Vec<u8>>), Stop> {
    let chosen = context
        .setting("network.data.address")
        .and_then(|v| v.as_str().map(|a| a.trim_end_matches('/').to_string()));
    let candidates: Vec<String> = match chosen {
        Some(address) => vec![address],
        None => ADDRESSES.iter().map(ToString::to_string).collect(),
    };
    for base in &candidates {
        if let Ok(body) = get(client, base).await {
            let body = Arc::new(body);
            if parse(&body).await.is_ok() {
                return Ok((base.clone(), body));
            }
        }
    }
    let at = candidates
        .iter()
        .map(|a| a.trim_start_matches("http://"))
        .collect::<Vec<_>>()
        .join(" or ");
    Err(Stop::new(
        "not-found",
        format!(
            "Nothing answers with readings at {at}. Start Rust Panel or InfoPanel, or give the address in Settings."
        ),
    ))
}

/// One answer, never more than `wire::LARGEST` of it: not by what it says it has, and not by what comes.
async fn get(client: &reqwest::Client, base: &str) -> Result<Vec<u8>, String> {
    let mut response = client
        .get(format!("{base}/api/sensors"))
        .send()
        .await
        .map_err(|e| e.without_url().to_string())?;
    if !response.status().is_success() {
        return Err(format!("it says {}", response.status()));
    }
    if response
        .content_length()
        .is_some_and(|n| n > wire::LARGEST as u64)
    {
        return Err("the answer is too large".into());
    }
    let mut body = Vec::new();
    while let Some(part) = response
        .chunk()
        .await
        .map_err(|e| e.without_url().to_string())?
    {
        if body.len() + part.len() > wire::LARGEST {
            return Err("the answer is too large".into());
        }
        body.extend_from_slice(&part);
    }
    Ok(body)
}
