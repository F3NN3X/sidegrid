//! Forecasts by saved place. The first place also supplies the short weather names.
use crate::net::{Answer, Reach, Validators};
use crate::{Connection, Context, Net, Reading, Run, Source, State, Stop};
use jiff::{Timestamp, tz::TimeZone};
use serde::Serialize;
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

/// The words for a WMO weather code (Open-Meteo's `weather_code`), in the words the widgets' icons read.
fn condition_of(code: i64) -> &'static str {
    match code {
        0 => "Clear",
        1 => "Mainly clear",
        2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51 | 53 | 55 => "Drizzle",
        56 | 57 => "Freezing drizzle",
        61 => "Light rain",
        63 => "Rain",
        65 => "Heavy rain",
        66 | 67 => "Freezing rain",
        // not Open-Meteo's own: the code MET Norway's sleet maps to (WMO 68 and 69 are rain and snow mixed)
        68 | 69 => "Sleet",
        71 => "Light snow",
        73 => "Snow",
        75 => "Heavy snow",
        77 => "Snow grains",
        80 | 81 => "Rain showers",
        82 => "Heavy rain showers",
        85 | 86 => "Snow showers",
        95 => "Thunderstorm",
        96 | 99 => "Thunderstorm with hail",
        _ => "Unknown",
    }
}
fn symbol(code: &str) -> Option<i64> {
    let base = code.split('_').next().unwrap_or("");
    let (light, heavy, showers) = (
        base.starts_with("light"),
        base.starts_with("heavy"),
        base.contains("showers"),
    );
    let wmo = if base.contains("thunder") {
        95
    } else if base.contains("sleet") {
        68
    } else if base.contains("snow") {
        match (showers, light, heavy) {
            (true, ..) => 85,
            (_, true, _) => 71,
            (_, _, true) => 75,
            _ => 73,
        }
    } else if base.contains("rain") {
        match (showers, light, heavy) {
            (true, _, true) => 82,
            (true, ..) => 80,
            (_, true, _) => 61,
            (_, _, true) => 65,
            _ => 63,
        }
    } else {
        match base {
            "clearsky" => 0,
            "fair" => 1,
            "partlycloudy" => 2,
            "cloudy" => 3,
            "fog" => 45,
            _ => return None,
        }
    };
    Some(wmo)
}

/// Whether the sun is up (its centre above -0.833 degrees: the horizon with refraction) at `lat`, `lon` at `unix` seconds. NOAA's
/// low-precision solar position, good to a minute or two, which an hourly forecast does not notice.
fn is_day(lat: f64, lon: f64, unix: i64) -> bool {
    let d = unix as f64 / 86_400.0 + 2_440_587.5 - 2_451_545.0;
    let g = (357.529 + 0.985_600_28 * d).to_radians();
    let longitude =
        (280.459 + 0.985_647_36 * d + 1.915 * g.sin() + 0.02 * (2.0 * g).sin()).to_radians();
    let tilt = (23.439 - 0.000_000_36 * d).to_radians();
    let declination = (tilt.sin() * longitude.sin()).asin();
    let ascension = (tilt.cos() * longitude.sin()).atan2(longitude.cos());
    let hour_angle = ((280.460_618_37 + 360.985_647_366_29 * d + lon).to_radians()) - ascension;
    let (phi, h) = (lat.to_radians(), hour_angle);
    let altitude = (phi.sin() * declination.sin() + phi.cos() * declination.cos() * h.cos()).asin();
    altitude.to_degrees() > -0.833
}

fn kind(code: i64, day: bool) -> Option<&'static str> {
    Some(match code {
        0 | 1 if !day => "clear-night",
        0 | 1 => "clear",
        2 if !day => "partly-night",
        2 => "partly",
        3 => "cloud",
        45 | 48 => "fog",
        51..=57 => "drizzle",
        61..=67 | 80..=82 => "rain",
        68 | 69 => "sleet",
        71..=77 | 85 | 86 => "snow",
        95..=99 => "storm",
        _ => return None,
    })
}

struct Place {
    lat: f64,
    lon: f64,
    met: bool,
    zone: Option<TimeZone>,
}
impl Place {
    fn from(c: &Connection) -> Option<Self> {
        let lat = c.number("latitude")?;
        let lon = c.number("longitude")?;
        if lat.abs() > 90. || lon.abs() > 180. {
            return None;
        }
        let met = match c.text("service").or(c.text("provider")).unwrap_or("met") {
            "met" => true,
            "open-meteo" => false,
            _ => return None,
        };
        Some(Self {
            lat,
            lon,
            met,
            zone: c.text("timezone").and_then(|name| TimeZone::get(name).ok()),
        })
    }
    fn url(&self) -> Url {
        if self.met {
            let mut url =
                Url::parse("https://api.met.no/weatherapi/locationforecast/2.0/complete").unwrap();
            url.query_pairs_mut()
                .append_pair("lat", &format!("{:.4}", self.lat))
                .append_pair("lon", &format!("{:.4}", self.lon));
            url
        } else {
            let mut url = Url::parse("https://api.open-meteo.com/v1/forecast").unwrap();
            url.query_pairs_mut()
                .append_pair("latitude", &self.lat.to_string())
                .append_pair("longitude", &self.lon.to_string())
                .append_pair(
                    "current",
                    concat!(
                        "temperature_2m,apparent_temperature,relative_humidity_2m,",
                        "weather_code,wind_speed_10m,wind_gusts_10m,pressure_msl,is_day"
                    ),
                )
                .append_pair(
                    "hourly",
                    concat!(
                        "temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,",
                        "wind_speed_10m,wind_gusts_10m,pressure_msl,precipitation_probability,is_day"
                    ),
                )
                .append_pair(
                    "daily",
                    "temperature_2m_max,temperature_2m_min,weather_code,precipitation_sum",
                )
                .append_pair("forecast_hours", "48")
                .append_pair("forecast_days", "7")
                .append_pair("timezone", "auto")
                .append_pair("wind_speed_unit", "ms")
                .append_pair("timeformat", "unixtime");
            url
        }
    }
}

#[derive(Serialize)]
struct Now {
    temp: Option<f64>,
    kind: Option<&'static str>,
    text: Option<&'static str>,
    feels: Option<f64>,
    wind: Option<f64>,
    gust: Option<f64>,
    humidity: Option<f64>,
    pressure: Option<f64>,
}

#[derive(Serialize)]
struct Hour {
    time: i64,
    temp: Option<f64>,
    kind: Option<&'static str>,
    chance: Option<f64>,
}

#[derive(Serialize)]
struct Day {
    date: i64,
    low: Option<f64>,
    high: Option<f64>,
    kind: Option<&'static str>,
    rain: Option<f64>,
}

/// What a place publishes, apart from its name.
#[derive(Serialize)]
struct Forecast {
    #[serde(flatten)]
    now: Now,
    hours: Vec<Hour>,
    days: Vec<Day>,
    low: Option<f64>,
    high: Option<f64>,
    rain: Option<f64>,
    temps: Vec<Option<f64>>,
}

impl Forecast {
    fn new(now: Now, hours: Vec<Hour>, days: Vec<Day>) -> Self {
        Self {
            now,
            low: days.iter().filter_map(|d| d.low).reduce(f64::min),
            high: days.iter().filter_map(|d| d.high).reduce(f64::max),
            rain: days.first().and_then(|d| d.rain),
            temps: hours.iter().take(24).map(|h| h.temp).collect(),
            hours,
            days,
        }
    }
}

/// Noon of a calendar date (days since 1970) in `zone`, as milliseconds: a day's name is the same wherever its place is.
fn noon(days: i64, zone: &TimeZone) -> i64 {
    let at_noon = Timestamp::from_second(days.saturating_mul(86_400))
        .ok()
        .and_then(|t| {
            t.to_zoned(TimeZone::UTC)
                .date()
                .at(12, 0, 0, 0)
                .to_zoned(zone.clone())
                .ok()
        });
    at_noon.map_or(days.saturating_mul(86_400_000) + 43_200_000, |z| {
        z.timestamp().as_millisecond()
    })
}

/// Seconds east of UTC at a place: its own zone's, else the sun's: one hour for each 15 degrees.
fn offset_of(p: &Place, at: Timestamp) -> i64 {
    p.zone.as_ref().map_or_else(
        || (p.lon / 15.).round() as i64 * 3600,
        |z| i64::from(z.to_offset(at).seconds()),
    )
}

/// Open-Meteo's number: a field of `current`, or row `row` of a field of `hourly`.
fn number_at(block: &Value, name: &str, row: Option<usize>) -> Option<f64> {
    match row {
        Some(i) => block[name][i].as_f64(),
        None => block[name].as_f64(),
    }
}

fn open(v: &Value, p: &Place, now: i64, here: &TimeZone) -> Option<Forecast> {
    let hourly = &v["hourly"];
    let mut rows = vec![];
    for (i, time) in hourly["time"].as_array()?.iter().enumerate() {
        // The hour that holds now is the first.
        if let Some(at) = time.as_i64().filter(|at| at + 3600 > now) {
            rows.push((i, at));
        }
    }
    rows.truncate(48);
    let day_at = |i: usize, at: i64| {
        hourly["is_day"][i]
            .as_i64()
            .map_or_else(|| is_day(p.lat, p.lon, at), |n| n != 0)
    };
    let hours = rows
        .iter()
        .map(|&(i, at)| Hour {
            time: at.saturating_mul(1000),
            temp: hourly["temperature_2m"][i].as_f64(),
            kind: hourly["weather_code"][i]
                .as_i64()
                .and_then(|n| kind(n, day_at(i, at))),
            chance: hourly["precipitation_probability"][i].as_f64(),
        })
        .collect();
    // The `current` block is a reading of the moment it was fetched; an hour later the hour that holds now speaks for it.
    let current = &v["current"];
    let fresh = current["time"].as_i64().is_none_or(|at| now - at < 3600);
    let (block, row) = if fresh {
        (current, None)
    } else {
        (hourly, rows.first().map(|r| r.0))
    };
    let code = number_at(block, "weather_code", row).map(|n| n as i64);
    let day = match (row, rows.first()) {
        (Some(i), Some(&(_, at))) => day_at(i, at),
        _ => number_at(block, "is_day", row).is_none_or(|n| n != 0.),
    };
    let reading = Now {
        temp: number_at(block, "temperature_2m", row),
        kind: code.and_then(|n| kind(n, day)),
        text: code.map(condition_of),
        feels: number_at(block, "apparent_temperature", row),
        wind: number_at(block, "wind_speed_10m", row),
        gust: number_at(block, "wind_gusts_10m", row),
        humidity: number_at(block, "relative_humidity_2m", row),
        pressure: number_at(block, "pressure_msl", row),
    };
    // `timezone=auto` gives local midnights; half a day on top keeps the date right where the offset changed that day.
    let offset = v["utc_offset_seconds"]
        .as_i64()
        .unwrap_or_else(|| offset_of(p, Timestamp::from_second(now).unwrap_or_default()));
    let today = (now + offset).div_euclid(86_400);
    let daily = &v["daily"];
    let mut days = vec![];
    for (i, time) in daily["time"].as_array()?.iter().enumerate() {
        let date = time
            .as_i64()
            .map(|at| (at + offset + 43_200).div_euclid(86_400));
        let Some(date) = date.filter(|date| *date >= today) else {
            continue;
        };
        days.push(Day {
            date: noon(date, here),
            low: daily["temperature_2m_min"][i].as_f64(),
            high: daily["temperature_2m_max"][i].as_f64(),
            kind: daily["weather_code"][i]
                .as_i64()
                .and_then(|n| kind(n, true)),
            rain: daily["precipitation_sum"][i].as_f64(),
        });
    }
    days.truncate(7);
    Some(Forecast::new(reading, hours, days))
}

/// One local day of MET Norway's hours, as they come.
struct Span {
    low: Option<f64>,
    high: Option<f64>,
    rain: Option<f64>,
    kind: Option<&'static str>,
    noon_distance: i64,
}

fn met(v: &Value, p: &Place, now: i64, here: &TimeZone) -> Option<Forecast> {
    let series = v.pointer("/properties/timeseries")?.as_array()?;
    let mut days = BTreeMap::<i64, Span>::new();
    let mut hours = vec![];
    let mut current = None;
    let mut rain_until = 0;
    for row in series {
        let ts = row["time"].as_str()?.parse::<Timestamp>().ok()?;
        let at = ts.as_second();
        if at + 3600 <= now {
            continue;
        }
        let data = &row["data"];
        let details = &data["instant"]["details"];
        let temp = details["air_temperature"].as_f64();
        let one = !data["next_1_hours"].is_null();
        let period = &data[if one { "next_1_hours" } else { "next_6_hours" }];
        let symbol_code = period["summary"]["symbol_code"]
            .as_str()
            .unwrap_or_default();
        let day = match symbol_code.split_once('_').map(|(_, part)| part) {
            Some("night" | "polartwilight") => false,
            Some("day") => true,
            _ => is_day(p.lat, p.lon, at),
        };
        let code = symbol(symbol_code);
        let word = code.and_then(|n| kind(n, day));
        current.get_or_insert_with(|| Now {
            temp,
            kind: word,
            text: code.map(condition_of),
            feels: None,
            wind: details["wind_speed"].as_f64(),
            gust: details["wind_speed_of_gust"].as_f64(),
            humidity: details["relative_humidity"].as_f64(),
            pressure: details["air_pressure_at_sea_level"].as_f64(),
        });
        if hours.len() < 48 && at < now + 48 * 3600 {
            hours.push(Hour {
                time: at * 1000,
                temp,
                kind: word,
                chance: period["details"]["probability_of_precipitation"].as_f64(),
            });
        }
        let local = at + offset_of(p, ts);
        let span = days.entry(local.div_euclid(86_400)).or_insert(Span {
            low: None,
            high: None,
            rain: None,
            kind: None,
            noon_distance: i64::MAX,
        });
        if let Some(t) = temp {
            span.low = Some(span.low.map_or(t, |low| low.min(t)));
            span.high = Some(span.high.map_or(t, |high| high.max(t)));
        }
        let distance = (local.rem_euclid(86_400) - 43_200).abs();
        if distance < span.noon_distance && code.is_some() {
            span.kind = code.and_then(|n| kind(n, true));
            span.noon_distance = distance;
        }
        if at >= rain_until
            && let Some(mm) = period["details"]["precipitation_amount"].as_f64()
        {
            *span.rain.get_or_insert(0.) += mm;
            rain_until = at + if one { 3600 } else { 21_600 };
        }
    }
    let days = days
        .into_iter()
        .take(7)
        .map(|(date, span)| Day {
            date: noon(date, here),
            kind: span.kind,
            low: span.low,
            high: span.high,
            rain: span.rain,
        })
        .collect();
    Some(Forecast::new(current?, hours, days))
}

/// What an answer says for the hour of `now`: the whole place, as it is published.
fn forecast(bytes: &[u8], p: &Place, now: i64, here: &TimeZone) -> Option<Value> {
    let v = serde_json::from_slice(bytes).ok()?;
    let forecast = if p.met {
        met(&v, p, now, here)?
    } else {
        open(&v, p, now, here)?
    };
    serde_json::to_value(forecast).ok()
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
    let v: Value = serde_json::from_slice(&got.body).map_err(|_| "Unreadable place list.")?;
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
    /// Somebody saved it, and waits to see whether it works.
    by_person: bool,
}

const NO_PLACE: &str = "Search for the place again, and choose it from the list.";
const BUSY: &str = "Too much was asked of the weather services. It goes on by itself later.";
const UNREADABLE: &str = "The weather service answers with something that can't be read.";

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
        if !slot(false) {
            return Err(self.no(BUSY, POLL));
        }
        let url = p.url();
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
                if forecast(&got.body, &p, now, &TimeZone::system()).is_none() {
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

    fn state(&self) -> State {
        if self.failed {
            State::Stopped {
                code: "weather.fetch".into(),
                say: self.why.clone(),
            }
        } else {
            State::Ok { note: None }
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
        self.values = forecast(body, &p, unix, &TimeZone::system()).map_or(Value::Null, |mut v| {
            v["place"] = json!(name);
            v
        });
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
        for (field, value) in item.values.as_object().into_iter().flatten() {
            readings.insert(format!("weather.{}.{field}", c.id), value.clone());
            if index == 0 {
                readings.insert(format!("weather.{field}"), value.clone());
            }
        }
    }
    (readings, expiry)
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
            'places: loop {
                let connections = ctx.connections();
                cache = cache_of(&connections, cache, is_start);
                is_start = false;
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
                        let result = {
                            let refresh = item.refresh(&net);
                            tokio::pin!(refresh);
                            loop {
                                tokio::select! {
                                    result = &mut refresh => break result,
                                    // Only a change of the places themselves breaks a request off.
                                    () = ctx.changed() => {
                                        if ctx.connections() != connections {
                                            continue 'places;
                                        }
                                    }
                                    () = ctx.stopped() => return Ok(()),
                                }
                            }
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
                tokio::select! {
                    () = ctx.changed() => {},
                    () = tokio::time::sleep_until(due) => {},
                    () = ctx.stopped() => return Ok(())
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOON: i64 = 1_767_268_800; // 2026-01-01T12:00:00Z
    const MIDNIGHT: i64 = 1_767_225_600; // 2026-01-01T00:00:00Z

    fn place(met: bool) -> Place {
        Place {
            lat: 0.,
            lon: 0.,
            met,
            zone: None,
        }
    }

    fn open_answer() -> Value {
        json!({
            "utc_offset_seconds": 0,
            "current": {"time": MIDNIGHT, "temperature_2m": 4, "weather_code": 0, "is_day": 0, "wind_speed_10m": 3},
            "hourly": {
                "time": [MIDNIGHT, MIDNIGHT + 3600, MIDNIGHT + 7200],
                "temperature_2m": [4, 5, 6],
                "weather_code": [0, 2, 61],
                "is_day": [0, 0, 1],
                "wind_speed_10m": [3, 4, 5]
            },
            "daily": {
                "time": [MIDNIGHT, MIDNIGHT + 86400],
                "temperature_2m_min": [2, 1],
                "temperature_2m_max": [6, 7],
                "weather_code": [2, 61]
            }
        })
    }

    fn met_answer() -> Value {
        let row = |time: &str, temp: Value, symbol: &str| {
            json!({"time": time, "data": {
                "instant": {"details": {"air_temperature": temp, "wind_speed": 2}},
                "next_1_hours": {"summary": {"symbol_code": symbol}, "details": {"precipitation_amount": 1}}
            }})
        };
        json!({"properties": {"timeseries": [
            row("2026-01-01T00:00:00Z", json!(4), "clearsky_night"),
            row("2026-01-01T01:00:00Z", Value::Null, "partlycloudy_night"),
            row("2026-01-01T02:00:00Z", json!(6), "lightrain"),
        ]}})
    }

    fn value(f: Option<Forecast>) -> Value {
        serde_json::to_value(f.unwrap()).unwrap()
    }

    #[test]
    fn both_services_use_the_same_words_and_milliseconds() {
        let a = value(open(
            &open_answer(),
            &place(false),
            MIDNIGHT,
            &TimeZone::UTC,
        ));
        let b = value(met(&met_answer(), &place(true), MIDNIGHT, &TimeZone::UTC));
        for v in [a, b] {
            assert_eq!(v["kind"], "clear-night");
            assert_eq!(v["hours"][1]["kind"], "partly-night");
            assert_eq!(v["hours"][0]["time"], MIDNIGHT * 1000);
            assert_eq!(v["temps"].as_array().unwrap().len(), 3);
        }
    }

    #[test]
    fn a_missing_number_is_null_and_the_rest_of_the_place_stays() {
        let mut v = open_answer();
        v["current"] = json!({"time": MIDNIGHT, "wind_speed_10m": 3});
        v["hourly"]["temperature_2m"] = json!([null, 5, 6]);
        let out = value(open(&v, &place(false), MIDNIGHT, &TimeZone::UTC));
        assert!(out["temp"].is_null() && out["kind"].is_null() && out["text"].is_null());
        assert_eq!(out["wind"], 3.0);
        assert!(out["hours"][0]["temp"].is_null());
        assert_eq!(out["hours"].as_array().unwrap().len(), 3);
        assert_eq!(out["days"].as_array().unwrap().len(), 2);
        assert_eq!(
            (out["low"].as_f64(), out["high"].as_f64()),
            (Some(1.), Some(7.))
        );
        // MET Norway: an hour without a temperature is still an hour.
        let out = value(met(&met_answer(), &place(true), MIDNIGHT, &TimeZone::UTC));
        assert!(out["hours"][1]["temp"].is_null());
        assert_eq!(out["hours"][1]["kind"], "partly-night");
        assert_eq!(out["temps"], json!([4.0, null, 6.0]));
        // No day has a number at all: low and high are null, the hours stay.
        let mut v = open_answer();
        v["daily"] = json!({"time": [MIDNIGHT]});
        let out = value(open(&v, &place(false), MIDNIGHT, &TimeZone::UTC));
        assert!(out["low"].is_null() && out["high"].is_null() && out["rain"].is_null());
        assert_eq!(out["hours"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn the_same_answer_an_hour_later_has_no_hour_in_the_past() {
        for (answer, met) in [(open_answer(), false), (met_answer(), true)] {
            let p = place(met);
            let bytes = serde_json::to_vec(&answer).unwrap();
            let at = |now| forecast(&bytes, &p, now, &TimeZone::UTC).unwrap();
            let first = at(MIDNIGHT);
            let later = at(MIDNIGHT + 3600);
            assert_eq!(first["hours"][0]["time"], MIDNIGHT * 1000);
            assert_eq!(later["hours"][0]["time"], (MIDNIGHT + 3600) * 1000);
            assert_eq!(later["hours"].as_array().unwrap().len(), 2);
            assert_eq!(later["temps"].as_array().unwrap().len(), 2);
            // The hour that holds now speaks for now.
            assert_eq!(later["temp"], later["hours"][0]["temp"]);
            assert_eq!(later["kind"], later["hours"][0]["kind"]);
            assert_ne!(first["kind"], later["kind"]);
        }
    }

    #[test]
    fn a_day_is_noon_of_its_date_in_the_zone_of_this_pc() {
        let auckland = TimeZone::get("Pacific/Auckland").unwrap();
        assert_eq!(noon(20_454, &TimeZone::UTC), NOON * 1000);
        // 12:00 on 1 January 2026 in New Zealand (UTC+13) is 23:00 UTC the day before.
        assert_eq!(noon(20_454, &auckland), (MIDNIGHT - 3600) * 1000);
        // A place on the other side of the earth: its midnight is the day before in UTC, and the day keeps its date.
        let mut v = open_answer();
        v["utc_offset_seconds"] = json!(46_800);
        v["daily"]["time"] = json!([MIDNIGHT - 46_800, MIDNIGHT + 39_600]);
        let out = value(open(&v, &place(false), MIDNIGHT, &TimeZone::UTC));
        assert_eq!(out["days"][0]["date"], NOON * 1000);
        assert_eq!(out["days"][1]["date"], (NOON + 86_400) * 1000);
    }

    #[test]
    fn a_page_of_places_shows_the_first_as_the_short_names_and_lets_go_of_an_old_one() {
        let base = Instant::now();
        let item = |id: &str, confirmed: Option<Instant>| {
            let mut item = Cached::new(&Connection::new(id, id));
            item.values = json!({"temp": 4});
            item.confirmed = confirmed;
            (id.to_string(), item)
        };
        let cache: HashMap<_, _> = [
            item("a", Some(base)),
            item("b", Some(base + Duration::from_secs(60))),
            item("c", None),
        ]
        .into();
        let places: Vec<_> = ["a", "b", "c"].map(|id| Connection::new(id, id)).into();
        let (readings, expiry) = gather(&places, &cache, base + Duration::from_secs(10));
        let names: Vec<_> = readings.keys().map(String::as_str).collect();
        assert_eq!(names, ["weather.a.temp", "weather.b.temp", "weather.temp"]);
        assert_eq!(expiry, Some(base + KEEP));
        // The first expires and its short names go; the second stays until its own time.
        let (readings, expiry) = gather(&places, &cache, base + KEEP);
        let names: Vec<_> = readings.keys().map(String::as_str).collect();
        assert_eq!(names, ["weather.b.temp"]);
        assert_eq!(expiry, Some(base + Duration::from_secs(60) + KEEP));
        assert!(
            gather(&places, &cache, base + KEEP + Duration::from_secs(60))
                .0
                .is_empty()
        );
    }

    #[test]
    fn expires_counts_for_two_hours_at_most() {
        let secs = |n| Some(Duration::from_secs(n));
        assert_eq!(ask_again(None), POLL);
        assert_eq!(ask_again(secs(60)), POLL);
        assert_eq!(ask_again(secs(3600)), Duration::from_secs(3600));
        assert_eq!(ask_again(secs(86_400)), EXPIRES);
    }

    #[test]
    fn after_a_failed_request_the_old_answer_is_worked_out_for_the_new_hour() {
        let mut item = Cached::new(
            &Connection::new("a", "A")
                .with_field("latitude", 0.0)
                .with_field("longitude", 0.0)
                .with_field("provider", "open-meteo"),
        );
        item.body = Some(serde_json::to_vec(&open_answer()).unwrap());
        item.work(MIDNIGHT);
        assert_eq!(item.values["hours"].as_array().unwrap().len(), 3);
        // The next hour, no new answer (the request failed): the first hour is gone all the same.
        item.failed = true;
        item.work(MIDNIGHT + 3600);
        assert_eq!(item.hour, (MIDNIGHT + 3600) / 3600);
        assert_eq!(item.values["hours"].as_array().unwrap().len(), 2);
        assert_eq!(item.values["hours"][0]["time"], (MIDNIGHT + 3600) * 1000);
    }
}
