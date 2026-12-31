//! Forecasts by saved place. The first place also supplies the short weather names.
mod forecast;
mod met_norway;
mod open_meteo;

use crate::net::{Answer, Reach, Validators};
use crate::wake::Wakes;
use crate::{Connection, Context, Net, Reading, Run, Source, State, Stop};
use forecast::{Forecast, Place, Sun, named};
use jiff::{Timestamp, tz::TimeZone};
use met_norway::Today;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    sync::Mutex,
    time::Duration,
};
use tokio::time::Instant;
use url::Url;

pub struct Weather;
// Keep a failed place for the same three hours as source.json, even when another succeeds.
const KEEP: Duration = Duration::from_secs(10_800);
const POLL: Duration = Duration::from_secs(900);
const LARGEST: usize = 512 * 1024;
/// What a service's `Expires` may stretch the wait to.
const EXPIRES: Duration = Duration::from_secs(7200);

/// The first try to get the sun of a date that wasn't in the forecast before comes after so many seconds. The date is another one at the
/// same moment on every PC of a zone, and they are not to ask all at once.
const SPREAD: std::ops::RangeInclusive<u64> = 60..=3600;
/// The sun is asked for today and tomorrow. So today's is there already when the day begins.
const SUNS: usize = 2;

/// What an answer says for the hour of `now`. `today` is what is known of the hours of today.
fn read(bytes: &[u8], p: &Place, now: i64, here: &TimeZone, today: &mut Today) -> Option<Forecast> {
    let v = serde_json::from_slice(bytes).ok()?;
    if p.met {
        met_norway::forecast(&v, p, now, here, today)
    } else {
        open_meteo::forecast(&v, p, now, here)
    }
}

/// Any of [`SPREAD`].
fn spread() -> Duration {
    let mut bytes = [0; 8];
    let any = getrandom::fill(&mut bytes).map_or(0, |()| u64::from_ne_bytes(bytes));
    Duration::from_secs(SPREAD.start() + any % (SPREAD.end() - SPREAD.start() + 1))
}

fn slot(search: bool) -> bool {
    static CALLS: Mutex<VecDeque<Instant>> = Mutex::new(VecDeque::new());
    static SEARCHES: Mutex<VecDeque<Instant>> = Mutex::new(VecDeque::new());
    fn take(queue: &Mutex<VecDeque<Instant>>, window: u64, max: usize) -> bool {
        let mut q = queue
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while q.front().is_some_and(|at| at.elapsed().as_secs() >= window) {
            q.pop_front();
        }
        if q.len() >= max {
            return false;
        }
        q.push_back(Instant::now());
        true
    }
    (!search || take(&SEARCHES, 60, 20)) && take(&CALLS, 3600, 300)
}

/// Search results include the IANA zone needed to group MET Norway's UTC hours by local day.
pub async fn find_places(name: &str, language: &str) -> Result<Vec<Value>, String> {
    let mut url = Url::parse("https://geocoding-api.open-meteo.com/v1/search").unwrap();
    if !(2..=120).contains(&name.trim().chars().count()) {
        return Ok(vec![]);
    }
    url.query_pairs_mut()
        .append_pair("name", name.trim())
        .append_pair("language", language)
        .append_pair("count", "20");
    if !slot(true) {
        return Err("Too many weather requests. Try again later.".into());
    }
    let Answer::New(got) = Net::shared()?
        .get_now(&url, Reach::Public, "application/json", None, 65536)
        .await
        .map_err(|e| e.plain())?
    else {
        return Ok(vec![]);
    };
    let v: Value = serde_json::from_slice(&got.body)
        .map_err(|_| "Can't read location results. Search again.")?;
    Ok(v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .take(20)
        .filter_map(|r| {
            Some(json!({
                "name": r["name"].as_str()?, "country": r["country"], "region": r["admin1"],
                "latitude": r["latitude"].as_f64()?, "longitude": r["longitude"].as_f64()?,
                "timezone": r["timezone"]
            }))
        })
        .collect())
}

struct Cached {
    connection: Connection,
    next: Instant,
    known: Option<Validators>,
    /// The last answer as the service gave it: worked out again each hour, and after a 304.
    body: Option<Vec<u8>>,
    values: Value,
    /// The hour (since 1970) that `values` were worked out for.
    hour: i64,
    confirmed: Option<Instant>,
    failed: bool,
    /// Why, when it failed.
    why: String,
    /// The dates the forecast has, there and in days since 1970.
    days: Vec<i64>,
    /// The sun of a date, from a service that says it in an answer of its own. It never changes, so each date is asked for once.
    suns: BTreeMap<i64, Sun>,
    /// The dates whose sun is not asked for before then, and whether that is because it failed. Each waits by itself.
    sun_waits: BTreeMap<i64, (Instant, bool)>,
    /// The hours of today, from a service whose answers have only what is left of the day.
    today: Today,
    /// Somebody saved it, and waits to see whether it works.
    by_person: bool,
}

const NO_PLACE: &str = "Search for the place again, and choose it from the list.";
const BUSY: &str = "Weather request limit reached. Retrying later.";
const UNREADABLE: &str = "Invalid weather response. Try again later.";

/// Asks once for a place that isn't saved.
pub(crate) async fn attempt(connection: &Connection) -> Result<(), String> {
    let net = Net::shared()?;
    let mut place = Cached::new(connection);
    place.by_person = true;
    let done = place.refresh(&net).await;
    done.map(|_| ()).map_err(|_| place.why)
}

/// When to ask again after an answer: the service's `Expires` counts for two hours at most.
fn ask_again(good_for: Option<Duration>) -> Duration {
    POLL.max(good_for.unwrap_or_default().min(EXPIRES))
}

impl Cached {
    fn new(connection: &Connection) -> Self {
        Self {
            connection: connection.clone(),
            next: Instant::now(),
            known: None,
            body: None,
            values: Value::Null,
            hour: 0,
            confirmed: None,
            failed: false,
            why: String::new(),
            days: vec![],
            suns: BTreeMap::new(),
            sun_waits: BTreeMap::new(),
            today: Today::new(),
            by_person: false,
        }
    }

    /// Saved again: it is asked right away. While it is the same place, what is known of it stays.
    fn saved_again(self, connection: &Connection) -> Self {
        let url = |c: &Connection| Place::from(c).map(|p| p.url());
        let is_same = url(&self.connection) == url(connection);
        let new = Self {
            by_person: true,
            ..Self::new(connection)
        };
        if !is_same {
            return new;
        }
        Self {
            known: self.known,
            body: self.body,
            values: self.values,
            confirmed: self.confirmed,
            days: self.days,
            suns: self.suns,
            today: self.today,
            ..new
        }
    }

    /// Keeps why it failed, and gives how long until it is tried again.
    fn no(&mut self, why: impl Into<String>, wait: Duration) -> Duration {
        self.why = why.into();
        wait
    }

    /// Asks the service. How long until it is time to ask again, or until to try again after a failure.
    async fn refresh(&mut self, net: &Net) -> Result<Duration, Duration> {
        let Some(p) = Place::from(&self.connection) else {
            return Err(self.no(NO_PLACE, POLL));
        };
        let url = p.url();
        // While its service is waited for nothing is sent, so that uses up none of the requests.
        let is_sent = self.by_person || net.waiting(&url).is_none();
        if is_sent && !slot(false) {
            return Err(self.no(BUSY, POLL));
        }
        let now = Timestamp::now().as_second();
        let (reach, accept, known) = (Reach::Public, "application/json", self.known.as_ref());
        let answer = if self.by_person {
            net.get_now(&url, reach, accept, known, LARGEST).await
        } else {
            net.get(&url, reach, accept, known, LARGEST).await
        };
        // After a failure the net says when it will ask again: not before its own wait is over.
        let answer =
            answer.map_err(|fail| self.no(fail.plain(), net.waiting(&url).unwrap_or(POLL)))?;
        let good_for = match answer {
            Answer::New(got) => {
                if read(&got.body, &p, now, &TimeZone::system(), &mut Today::new()).is_none() {
                    return Err(self.no(UNREADABLE, POLL));
                }
                self.body = Some(got.body);
                self.known = Some(got.validators);
                got.good_for
            }
            Answer::Same { good_for } => good_for,
        };
        self.confirmed = Some(Instant::now());
        self.work(now);
        Ok(ask_again(good_for))
    }

    /// The dates whose sun is not known, from a service that has to be asked for it, and when each may be asked for.
    fn suns_missing(&self) -> impl Iterator<Item = (i64, Instant)> {
        let place = Place::from(&self.connection).filter(|p| p.met && !self.failed);
        let days = self
            .days
            .iter()
            .take(if place.is_some() { SUNS } else { 0 });
        let missing = days.filter(|on| !self.suns.contains_key(on));
        missing.map(|on| {
            let wait = self.sun_waits.get(on);
            (*on, wait.map_or_else(Instant::now, |wait| wait.0))
        })
    }

    /// The first of them that may be asked for now.
    fn sun_due(&self) -> Option<i64> {
        let mut all = self.suns_missing();
        all.find(|(_, at)| *at <= Instant::now()).map(|(on, _)| on)
    }

    /// Asks for the sun of one date. Whatever comes of it, the forecast stays.
    async fn ask_sun(&mut self, net: &Net) {
        let Some((p, on)) = Place::from(&self.connection).zip(self.sun_due()) else {
            return;
        };
        let Some(url) =
            met_norway::sun_url(&p, on).filter(|url| net.waiting(url).is_some() || slot(false))
        else {
            self.sun_waits.insert(on, (Instant::now() + POLL, false));
            return;
        };
        let answer = net
            .get(&url, Reach::Public, "application/json", None, LARGEST)
            .await;
        let sun = match &answer {
            Ok(Answer::New(got)) => met_norway::sun(&got.body),
            _ => None,
        };
        if let Some(sun) = sun {
            self.suns.insert(on, sun);
            self.sun_waits.remove(&on);
            self.work(Timestamp::now().as_second());
        } else {
            let wait = net.waiting(&url).unwrap_or(POLL);
            self.sun_waits.insert(on, (Instant::now() + wait, true));
        }
    }

    /// What is worth a file: what would be asked for again after a restart, or that no answer has any more.
    fn told(&self) -> Option<(String, Value)> {
        let url = Place::from(&self.connection).filter(|p| p.met)?.url();
        let told = json!({"suns": self.suns, "today": self.today});
        Some((url.into(), told))
    }

    /// Takes over what was kept of this place.
    fn remember(&mut self, all: &Value) {
        let Some(url) = Place::from(&self.connection).map(|p| p.url()) else {
            return;
        };
        let kept = &all[url.as_str()];
        for (on, sun) in kept["suns"].as_object().into_iter().flatten() {
            if let Some((on, sun)) = on.parse().ok().zip(Sun::read(sun)) {
                self.suns.entry(on).or_insert(sun);
            }
        }
        for (at, said) in Today::deserialize(&kept["today"]).unwrap_or_default() {
            self.today.entry(at).or_insert(said);
        }
    }

    fn state(&self) -> State {
        if self.failed {
            State::Stopped {
                code: "weather.fetch".into(),
                say: self.why.clone(),
            }
        } else {
            State::Ok {
                note: self
                    .suns_missing()
                    .any(|(on, _)| self.sun_waits.get(&on).is_some_and(|w| w.1))
                    .then(|| "Sunrise and sunset times unavailable. Try again later.".into()),
            }
        }
    }

    /// Works the values out from the last answer for the hour of `unix`.
    fn work(&mut self, unix: i64) {
        self.hour = unix.div_euclid(3600);
        let (Some(body), Some(p)) = (&self.body, Place::from(&self.connection)) else {
            return;
        };
        let name = self
            .connection
            .text("place")
            .or(self.connection.text("name"))
            .unwrap_or(&self.connection.title);
        let known =
            read(body, &p, unix, &TimeZone::system(), &mut self.today).and_then(|mut all| {
                let days: Vec<_> = all.days.iter().map(|day| day.on).collect();
                let before = std::mem::replace(&mut self.days, days);
                let today = self.days.first().copied().unwrap_or_default();
                self.suns.retain(|on, _| *on >= today);
                self.sun_waits.retain(|on, _| *on >= today);
                // Today's is not waited for: at the start of a day it is known, and after a long sleep nobody else asks.
                if let Some(tomorrow) = self.days.get(1)
                    && !before.is_empty()
                    && !before.iter().take(SUNS).any(|on| on == tomorrow)
                {
                    let wait = (Instant::now() + spread(), false);
                    self.sun_waits.entry(*tomorrow).or_insert(wait);
                }
                for day in &mut all.days {
                    if let Some(sun) = self.suns.get(&day.on) {
                        day.sun = *sun;
                    }
                }
                all.values(name)
            });
        self.values = known.unwrap_or_default();
    }
}

/// What is known of these places. One that is new or was saved again is asked for by a person, but for those there are at the start.
fn cache_of(
    connections: &[Connection],
    mut old: HashMap<String, Cached>,
    is_start: bool,
) -> HashMap<String, Cached> {
    let one = |c: &Connection| {
        let item = match old.remove(&c.id) {
            Some(item) if item.connection == *c => item,
            Some(item) => item.saved_again(c),
            None => Cached {
                by_person: !is_start,
                ..Cached::new(c)
            },
        };
        (c.id.clone(), item)
    };
    connections.iter().map(one).collect()
}

/// What the places publish: each as `weather.<id>.*`, the first also as `weather.*`. A place that was not confirmed within
/// [`KEEP`] publishes nothing. The second is when the first of them goes.
fn gather(
    connections: &[Connection],
    cache: &HashMap<String, Cached>,
    now: Instant,
) -> (BTreeMap<String, Value>, Option<Instant>) {
    let mut readings = BTreeMap::new();
    let mut expiry: Option<Instant> = None;
    for (index, c) in connections.iter().enumerate() {
        let Some(item) = cache.get(&c.id) else {
            continue;
        };
        let Some(until) = item.confirmed.map(|at| at + KEEP).filter(|u| *u > now) else {
            continue;
        };
        expiry = Some(expiry.map_or(until, |e| e.min(until)));
        readings.extend(named(&c.id, index == 0, &item.values));
    }
    (readings, expiry)
}

/// Why a request was broken off.
enum Broken {
    Changed,
    Stopped,
}

/// Does this to its end, unless the source stops or the places themselves change. Another change doesn't break it off.
async fn unless_changed<T>(
    ctx: &Context,
    places: &[Connection],
    work: impl Future<Output = T>,
) -> Result<T, Broken> {
    tokio::pin!(work);
    loop {
        tokio::select! {
            done = &mut work => return Ok(done),
            () = ctx.changed() => {
                if ctx.connections() != places {
                    return Err(Broken::Changed);
                }
            }
            () = ctx.stopped() => return Err(Broken::Stopped),
        }
    }
}

impl Source for Weather {
    fn id(&self) -> &'static str {
        "weather"
    }
    fn declares(&self) -> &'static [&'static str] {
        &["weather"]
    }
    fn run<'a>(&'a self, ctx: &'a Context) -> Run<'a> {
        Box::pin(async move {
            let net = Net::shared().map_err(|e| Stop::new("network", e))?;
            let mut cache = HashMap::<String, Cached>::new();
            let mut last = BTreeMap::<String, Value>::new();
            let mut is_start = true;
            let mut wakes = Wakes::default();
            // What is in the file. None until it could be read, and nothing is written over it before.
            let mut kept: Option<Value> = None;
            'places: loop {
                let connections = ctx.connections();
                cache = cache_of(&connections, cache, is_start);
                is_start = false;
                if kept.is_none()
                    && let Ok(read) = ctx.kept().await
                {
                    let read = read.unwrap_or_else(|| json!({}));
                    cache.values_mut().for_each(|item| item.remember(&read));
                    kept = Some(read);
                }
                let mut due = Instant::now() + KEEP;
                let mut failed = false;
                let mut renewed = false;
                let unix = Timestamp::now().as_second();
                // The values are worked out again at each full hour.
                due = due
                    .min(Instant::now() + Duration::from_secs(3600 - unix.rem_euclid(3600) as u64));
                for c in &connections {
                    let Some(item) = cache.get_mut(&c.id) else {
                        continue;
                    };
                    if item.next <= Instant::now() {
                        let refresh = item.refresh(&net);
                        let result = match unless_changed(ctx, &connections, refresh).await {
                            Ok(result) => result,
                            Err(Broken::Changed) => continue 'places,
                            Err(Broken::Stopped) => return Ok(()),
                        };
                        item.by_person = false;
                        item.failed = result.is_err();
                        renewed |= result.is_ok();
                        item.next = Instant::now() + result.unwrap_or_else(|wait| wait);
                        ctx.connection(&c.id, item.state());
                    }
                    // Also after a failed request: the old answer must not show hours that are past.
                    if item.hour != unix.div_euclid(3600) {
                        item.work(unix);
                    }
                    failed |= item.failed;
                    due = due.min(item.next);
                    due = item.suns_missing().fold(due, |due, (_, at)| due.min(at));
                }
                let (readings, expiry) = gather(&connections, &cache, Instant::now());
                due = due.min(expiry.unwrap_or(due));
                if renewed || readings != last {
                    let mut batch: Vec<_> = last
                        .keys()
                        .filter(|k| !readings.contains_key(*k))
                        .map(Reading::empty)
                        .collect();
                    batch.extend(readings.iter().map(|(k, v)| Reading::new(k, v.clone())));
                    ctx.publish(batch);
                    last = readings;
                }
                ctx.state(State::Ok {
                    note: failed.then(|| "Some places could not be updated.".into()),
                });
                // The forecast is out by now, and the sun follows one date at a time: it holds nothing up.
                let is_due =
                    |c: &&Connection| cache.get(&c.id).is_some_and(|i| i.sun_due().is_some());
                let next = connections.iter().find(is_due);
                if let Some((c, item)) = next.and_then(|c| Some((c, cache.get_mut(&c.id)?))) {
                    match unless_changed(ctx, &connections, item.ask_sun(&net)).await {
                        Ok(()) => ctx.connection(&c.id, item.state()),
                        Err(Broken::Changed) => {}
                        Err(Broken::Stopped) => return Ok(()),
                    }
                    continue;
                }
                let told = Value::Object(cache.values().filter_map(Cached::told).collect());
                if kept.as_ref().is_some_and(|kept| *kept != told) && ctx.keep(told.clone()).await {
                    kept = Some(told);
                }
                tokio::select! {
                    () = ctx.changed() => {},
                    () = tokio::time::sleep_until(due) => {},
                    () = wakes.next() => {
                        let now = Instant::now();
                        let failed = cache.values_mut().filter(|item| item.failed);
                        failed.for_each(|item| item.next = now);
                    }
                    () = ctx.stopped() => return Ok(())
                }
            }
        })
    }
}

#[cfg(test)]
mod tests;
