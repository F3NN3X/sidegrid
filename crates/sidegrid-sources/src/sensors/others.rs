//! Rust Panel on other PCs, beside whatever gives the sensors of this one: `sensors-pc.<PC>.<source>.<id>`. Each PC is a connection that
//! the user saved, and goes by its id, so another title changes no name. The PCs know nothing of each other: one that is off holds up
//! nobody, and its key goes to it alone.
//!
//! Each is asked once when it is saved or Sidegrid starts, and after that only while somebody asks for one of its values. One that didn't
//! answer is asked once a minute until it does, so that its connection says how it is now.
use super::generic::{self, Front};
use super::heart;
use super::private::is_private;
use super::programs::{Client, Miss, Not, client, readings_within};
use super::reader::{Body, parse};
use super::rust_panel::{self, Api, KEY};
use super::wire::{Answer, Sensor};
use super::{ANSWER_WITHIN, FAILURES, Share, pictures};
use crate::connection::Connection;
use crate::host::{Context, Run, Source};
use crate::reading::{Described, Kind, NOT_RUNNING, State, Stop};
use futures_util::future::join_all;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// What their connections belong to.
pub const ID: &str = "sensors-pc";
/// So many PCs at most.
pub const MOST: usize = 4;
/// So many readings of each at most. All of them together leave room for this PC's.
const READINGS: usize = 2000;
const EVERY: Duration = Duration::from_secs(2);
/// It is read for this long after the last one who asked.
const IDLE: Duration = Duration::from_secs(30);
/// One that doesn't answer is asked less often: so many times the time between two answers.
const SELDOM: u32 = 5;
/// One that wasn't there is looked for again this often while nobody asks, so that what is said of it isn't old.
const AGAIN: Duration = Duration::from_secs(60);
/// While nobody asks, that is looked at so many times in the time between two answers.
const LOOKS: u32 = 4;
/// The largest answer that is read: the list of a full PC is about a quarter of a megabyte.
const LARGEST: usize = 2 * 1024 * 1024;
const LONGEST_TEXT: usize = 500;
const LONGEST_NAME: usize = 200;
const LONGEST_UNIT: usize = 12;

const OFF: &str = "No response. Turn on the other PC and start Rust Panel with its Data API on.";
const NONSENSE: &str = "No sensor data at this address. Check the address of Rust Panel.";
const SHUT: &str = "Access denied. Allow this PC in Rust Panel's Data API settings.";
const EMPTY: &str = "Rust Panel connected without readings. Check that sensors are enabled there.";

const SAVE: &str = "Rust Panel answers there. Save to use the code.";
/// Of a key that was thrown away here.
pub const LEFT: &str = "Sidegrid deleted its key. To end access on the other PC too, press Take back in Rust Panel there.";
/// The same while the main source has a key of that PC too. It can be this very one.
pub const STILL: &str = "Sidegrid deleted its key here. The sensor source under Data sources still has a key for that PC. To end that access too, press Take back in Rust Panel there.";

/// What another PC says, held to what a card can show, and how many more there are.
fn tamed(answer: &Answer) -> (Vec<Sensor>, usize) {
    let short = |text: &str, most: usize| -> String {
        let text = text.chars().filter(|c| !c.is_control());
        text.take(most).collect()
    };
    let is_open = |one: &&Sensor| !is_private(one) && !heart::is_rate(&one.key);
    let open: Vec<_> = answer.sensors.iter().filter(is_open).collect();
    let more = open.len().saturating_sub(READINGS) + answer.cut;
    let all = open.into_iter().take(READINGS).map(|one| Sensor {
        key: one.key.clone(),
        name: short(&one.name, LONGEST_NAME),
        number: one.number,
        text: one.text.as_deref().map(|text| short(text, LONGEST_TEXT)),
        unit: short(&one.unit, LONGEST_UNIT),
    });
    (all.collect(), more)
}

/// What a name was when it was first met is kept, but not of all names that a PC ever made up.
fn forget(kinds: &mut HashMap<String, Kind>, now: &[Described]) {
    if kinds.len() > 2 * READINGS {
        let names: HashSet<&str> = now.iter().map(|one| one.name.as_str()).collect();
        kinds.retain(|name, _| names.contains(name.as_str()));
    }
}

fn api(connection: &Connection) -> Option<Api> {
    Some(Api {
        base: connection.address.as_ref()?.expose().to_string(),
        key: connection.secrets.get(KEY).cloned(),
    })
}

/// Why it can't be read, without its address: every display could hear that.
fn stop(miss: &Miss, has_key: bool) -> Stop {
    if matches!(miss, Miss::Pair) {
        return rust_panel::refused(has_key);
    }
    match Not::from(miss) {
        Not::Nobody => Stop::new(NOT_RUNNING, OFF),
        Not::Nonsense => Stop::new("unreadable", NONSENSE),
        Not::Shut => Stop::new("not-allowed", SHUT),
    }
}

/// Asks once with what was typed. `has_code`: one was typed too. It is good once, so it is only used when this is saved.
pub async fn attempt(connection: &Connection, has_code: bool) -> Result<String, String> {
    let client = super::programs::patient()?.straight();
    let api = api(connection).ok_or(NONSENSE)?;
    let has_key = connection.secrets.contains_key(KEY);
    let body = match readings_within(LARGEST, &client, &api).await {
        Ok(body) => Body::Api(Arc::new(body)),
        Err(Miss::Pair) if has_code => return Ok(SAVE.into()),
        Err(miss) => return Err(stop(&miss, has_key).say),
    };
    let answer = parse(&body).await.map_err(|_| NONSENSE)?;
    if answer.sensors.is_empty() {
        return Err(EMPTY.into());
    }
    Ok("Connection successful.".into())
}

pub struct OtherPcs {
    share: Arc<Share>,
    every: Duration,
    idle: Duration,
    /// What the values of each are called, by its id.
    described: Mutex<BTreeMap<String, Vec<Described>>>,
}

/// What is kept of one PC from one answer to the next.
#[derive(Default)]
struct Kept {
    body: Option<Body>,
    /// The answer that `every` is made of.
    answer: Option<Arc<Answer>>,
    sensors: Vec<Sensor>,
    /// How many more it has.
    more: usize,
    every: Option<generic::Everything>,
    kinds: HashMap<String, Kind>,
    pictures: pictures::Pictures,
    misses: u32,
    said: Option<State>,
}

impl OtherPcs {
    pub fn new(share: Arc<Share>) -> Self {
        Self {
            share,
            every: EVERY,
            idle: IDLE,
            described: Mutex::default(),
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

    /// Those that are read. A file that somebody wrote can have more of them, or an id that is no part of a name.
    fn saved(context: &Context) -> Vec<Connection> {
        let is_part = |id: &str| {
            let is_plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
            !id.is_empty() && id.chars().all(is_plain)
        };
        let mut all = context.connections();
        all.retain(|one| is_part(&one.id));
        all.truncate(MOST);
        all
    }

    /// Says what the values of all of them are called. None: of this one there are none now.
    fn describe(&self, context: &Context, id: &str, values: Option<Vec<Described>>) {
        let mut all = self
            .described
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let is_other = all.get(id) != values.as_ref();
        match values {
            Some(values) => _ = all.insert(id.to_string(), values),
            None => _ = all.remove(id),
        }
        if is_other {
            context.describe(all.values().flatten().cloned().collect());
        }
    }
}

impl Source for OtherPcs {
    fn id(&self) -> &'static str {
        ID
    }

    fn declares(&self) -> &'static [&'static str] {
        &[ID]
    }

    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(self.read(context))
    }
}

impl OtherPcs {
    async fn read(&self, context: &Context) -> Result<(), Stop> {
        // No proxy hears a key, nor what a PC says.
        let client = client(ANSWER_WITHIN).map_err(|why| Stop::new("client", why))?;
        let client = client.straight();
        let mut changes = context.changes();
        loop {
            changes.borrow_and_update();
            let saved = Self::saved(context);
            // One that is gone takes what it said with it.
            let gone: Vec<_> = {
                let all = self
                    .described
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                let ids = all
                    .keys()
                    .filter(|id| !saved.iter().any(|one| one.id == **id));
                ids.cloned().collect()
            };
            for id in gone {
                pictures::leave_all(context, Front::Pc(&id));
                self.describe(context, &id, None);
            }
            // One that is off is no trouble of the others: each says it at its own connection.
            context.state(match saved.is_empty() {
                true => State::Waiting,
                false => State::Ok { note: None },
            });
            let all = join_all(saved.iter().map(|one| self.follow(context, &client, one)));
            let other = async {
                loop {
                    if changes.changed().await.is_err() {
                        std::future::pending::<()>().await;
                    }
                    if Self::saved(context) != saved {
                        return;
                    }
                }
            };
            tokio::select! {
                // None is there to be followed, or it is told to stop.
                _ = async { all.await; context.stopped().await } => return Ok(()),
                () = other => {}
            }
        }
    }

    /// Reads one of them until it is told to stop.
    async fn follow(&self, context: &Context, client: &Client, one: &Connection) {
        let below = format!("{ID}.{}.*", one.id);
        let mut kept = Kept::default();
        // Of the time before something else was saved: nobody else knows of them any more.
        pictures::leave_all(context, Front::Pc(&one.id));
        let mut asked: Option<Instant> = None;
        // When it was asked last.
        let mut last: Option<Instant> = None;
        loop {
            let started = Instant::now();
            let is_there = matches!(kept.said, Some(State::Ok { .. }));
            if context.wanted(&below) {
                asked = Some(started);
            } else if !is_there {
                // Whether it is there is said once before anybody asks, and then only seldom.
                asked = last
                    .is_none_or(|last| last.elapsed() >= AGAIN)
                    .then_some(started);
            }
            let wait = if asked.is_some_and(|at| at.elapsed() < self.idle) {
                last = Some(started);
                self.once(context, client, one, &mut kept).await;
                let times = if kept.misses >= FAILURES { SELDOM } else { 1 };
                (self.every * times).saturating_sub(started.elapsed())
            } else {
                if asked.take().is_some() || kept.every.is_some() {
                    let said = kept.said.take();
                    kept = Kept {
                        said,
                        kinds: std::mem::take(&mut kept.kinds),
                        ..Kept::default()
                    };
                    pictures::leave_all(context, Front::Pc(&one.id));
                    self.describe(context, &one.id, None);
                }
                self.every / LOOKS
            };
            if !context.pause(wait).await {
                return;
            }
        }
    }

    async fn once(&self, context: &Context, client: &Client, one: &Connection, kept: &mut Kept) {
        let state = match self.ask(client, one, kept).await {
            Ok(None) => return,
            Ok(Some((answer, api))) => {
                kept.misses = 0;
                self.publish(context, client, one, kept, &answer, &api)
                    .await
            }
            Err(why) => {
                kept.misses += 1;
                // One that was there gets a few tries before that is said.
                if kept.misses < FAILURES && matches!(kept.said, Some(State::Ok { .. })) {
                    return;
                }
                kept.body = None;
                why.into_state()
            }
        };
        if kept.said.as_ref() != Some(&state) {
            context.connection(&one.id, state.clone());
            kept.said = Some(state);
        }
    }

    /// What it says now, or what the main source has just heard of the same place. None: nothing yet.
    async fn ask(
        &self,
        client: &Client,
        one: &Connection,
        kept: &mut Kept,
    ) -> Result<Option<(Arc<Answer>, Api)>, Stop> {
        let nonsense = || Stop::new("unreadable", NONSENSE);
        let api = api(one).ok_or_else(nonsense)?;
        if let Some((answer, of_main)) = self.share.fresh_at(&api.base, self.every) {
            kept.body = None;
            return Ok(Some((answer, of_main)));
        }
        let has_key = api.key.is_some();
        let body = readings_within(LARGEST, client, &api).await;
        let body = Body::Api(Arc::new(body.map_err(|miss| stop(&miss, has_key))?));
        if kept.body.as_ref() == Some(&body)
            && let Some(answer) = &kept.answer
        {
            return Ok(Some((Arc::clone(answer), api)));
        }
        let answer = parse(&body).await.map_err(|_| nonsense())?;
        kept.body = Some(body);
        Ok(Some((answer, api)))
    }

    /// Only what is asked for, and how it is doing.
    async fn publish(
        &self,
        context: &Context,
        client: &Client,
        one: &Connection,
        kept: &mut Kept,
        answer: &Arc<Answer>,
        api: &Api,
    ) -> State {
        let front = Front::Pc(&one.id);
        let last = kept.answer.as_ref();
        if !last.is_some_and(|last| Arc::ptr_eq(last, answer)) || kept.every.is_none() {
            (kept.sensors, kept.more) = tamed(answer);
            let every = generic::all(front, &kept.sensors, &mut kept.kinds);
            forget(&mut kept.kinds, &every.described);
            self.describe(context, &one.id, Some(every.described.clone()));
            kept.every = Some(every);
            kept.answer = Some(Arc::clone(answer));
        }
        let every = kept.every.as_ref().into_iter();
        let mut readings: Vec<_> = every
            .flat_map(|every| &every.readings)
            .filter(|reading| context.wanted(&reading.name))
            .cloned()
            .collect();
        kept.pictures.came(context).await;
        kept.pictures
            .put(front, &kept.sensors, &mut readings, context, client, api);
        // Each time, also when it is the same: what is as current as it was is said of a whole source, and these are several.
        if !readings.is_empty() {
            context.publish(readings);
        }
        if answer.sensors.is_empty() {
            return Stop::new("empty", EMPTY).into_state();
        }
        let more = kept.more;
        let note = (more > 0)
            .then(|| format!("Using the first {READINGS} readings of this PC. {more} omitted."));
        State::Ok { note }
    }
}

#[cfg(test)]
mod tests {
    use super::super::generic::name_of;
    use super::*;

    fn text(key: &str, text: &str) -> Sensor {
        Sensor {
            key: key.into(),
            name: "Some".into(),
            number: None,
            text: Some(text.into()),
            unit: String::new(),
        }
    }

    #[test]
    fn names_that_are_gone_arent_kept_for_ever() {
        let mut kinds = HashMap::new();
        for round in 0..5 {
            let all: Vec<_> = (0..READINGS)
                .map(|n| text(&format!("libre.r{round}x{n}"), "a"))
                .collect();
            let every = generic::all(Front::Pc("a"), &all, &mut kinds);
            forget(&mut kinds, &every.described);
            assert!(kinds.len() <= 2 * READINGS);
            assert!(
                every
                    .described
                    .iter()
                    .all(|one| kinds.contains_key(&one.name))
            );
        }
    }

    #[test]
    fn what_another_pc_says_is_held_to_what_a_card_can_show() {
        let mut odd = text(&"plugins.x".repeat(400), &"a\u{0}\n".repeat(9000));
        odd.name = "\u{7}n".repeat(5000);
        odd.unit = "unit\u{0}".repeat(3000);
        let mut answer = Answer {
            sensors: vec![odd],
            ..Answer::default()
        };
        for n in 0..5000 {
            answer.sensors.push(text(&format!("libre.x{n}"), "a"));
        }
        // What isn't shown at all isn't counted as left out.
        answer.sensors.push(text("libre.user_name", "somebody"));
        let (all, more) = tamed(&answer);
        assert_eq!((all.len(), more), (READINGS, 3001));
        let odd = &all[0];
        let says = odd.text.as_deref().unwrap_or_default();
        assert!(says.len() == LONGEST_TEXT && !says.contains(char::is_control));
        assert!(odd.name.len() == LONGEST_NAME && odd.unit.len() == LONGEST_UNIT);
        let name = name_of(Front::Pc("gaming"), &odd.key);
        assert!(
            name.len() <= 200 && name.starts_with("sensors-pc.gaming."),
            "{name}"
        );
    }
}
