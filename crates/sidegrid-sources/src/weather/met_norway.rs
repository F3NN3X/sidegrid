//! MET Norway: the weather in one answer, and the sun in another one for each day.
use super::forecast::{
    Day, Forecast, Hour, Now, Place, Sun, condition_of, has_light, is_day, kind, noon, offset_of,
    sun_date, sun_noon, zone_name,
};
use jiff::{Timestamp, tz::TimeZone};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use url::Url;

/// MET Norway takes four decimals at most.
fn at(service: &str, p: &Place) -> Url {
    let mut url = Url::parse(&format!("https://api.met.no/weatherapi/{service}")).unwrap();
    url.query_pairs_mut()
        .append_pair("lat", &format!("{:.4}", p.lat))
        .append_pair("lon", &format!("{:.4}", p.lon));
    url
}

pub(super) fn url(p: &Place) -> Url {
    at("locationforecast/2.0/complete", p)
}

/// Where the sun of one date is asked for, a date there in days since 1970.
pub(super) fn sun_url(p: &Place, on: i64) -> Option<Url> {
    let at_midnight = Timestamp::from_second(sun_date(p, on).checked_mul(86_400)?).ok()?;
    let date = at_midnight.to_zoned(TimeZone::UTC).date().to_string();
    let mut url = at("sunrise/3.0/sun", p);
    url.query_pairs_mut().append_pair("date", &date);
    Some(url)
}

/// The sun of one date. Where it doesn't rise or doesn't set the answer has no time for it, and says whether it is seen at its highest.
pub(super) fn sun(bytes: &[u8]) -> Option<Sun> {
    let v: Value = serde_json::from_slice(bytes).ok()?;
    let v = v.get("properties")?;
    let time = |event: &str| {
        let at = v[event]["time"].as_str()?.parse::<Timestamp>().ok()?;
        Some(at.as_second())
    };
    Some(match (time("sunrise"), time("sunset")) {
        (None, None) if v["solarnoon"]["visible"].as_bool()? => Sun::UP,
        (None, None) => Sun::DOWN,
        (rise, set) => Sun::at(rise, set),
    })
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

/// What was said of an hour of today. An answer begins with the hour it was given in, so those before it are only known from here.
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Debug)]
pub(super) struct Said {
    temp: Option<f64>,
    uv: Option<f64>,
    rain: Option<f64>,
}
/// The hours of today there, by when they begin.
pub(super) type Today = BTreeMap<i64, Said>;

/// One local day of MET Norway's hours, as they come.
#[derive(Default)]
struct Span {
    low: Option<f64>,
    high: Option<f64>,
    rain: Option<f64>,
    kind: Option<&'static str>,
    noon_distance: Option<i64>,
    uv: Option<f64>,
    /// The hour the sun is highest in is among them, so `uv` is the highest of the day.
    sees_noon: bool,
}

impl Span {
    fn add(&mut self, said: &Said, is_noon: bool) {
        if let Some(t) = said.temp {
            self.low = Some(self.low.map_or(t, |low| low.min(t)));
            self.high = Some(self.high.map_or(t, |high| high.max(t)));
        }
        if let Some(uv) = said.uv {
            self.uv = Some(self.uv.map_or(uv, |high| high.max(uv)));
            self.sees_noon |= is_noon;
        }
        if let Some(mm) = said.rain {
            *self.rain.get_or_insert(0.) += mm;
        }
    }
}

/// `today` has what earlier answers said of the hours that are over, and gets what this one says.
pub(super) fn forecast(
    v: &Value,
    p: &Place,
    now: i64,
    here: &TimeZone,
    today: &mut Today,
) -> Option<Forecast> {
    let series = v.pointer("/properties/timeseries")?.as_array()?;
    let time = |row: &Value| row["time"].as_str()?.parse::<Timestamp>().ok();
    let date = |ts: Timestamp| (ts.as_second() + offset_of(p, ts)).div_euclid(86_400);
    let this_day = date(Timestamp::from_second(now).ok()?);
    let begins = time(series.first()?)?.as_second();
    today.retain(|at, _| {
        *at < begins && Timestamp::from_second(*at).is_ok_and(|ts| date(ts) == this_day)
    });
    let mut days = BTreeMap::<i64, Span>::new();
    let mut hours = vec![];
    let mut current = None;
    let mut rain_until = 0;
    for row in series {
        let ts = time(row)?;
        let at = ts.as_second();
        let data = &row["data"];
        let details = &data["instant"]["details"];
        let temp = details["air_temperature"].as_f64();
        let uv = details["ultraviolet_index_clear_sky"].as_f64();
        let one = !data["next_1_hours"].is_null();
        let period = &data[if one { "next_1_hours" } else { "next_6_hours" }];
        let on = date(ts);
        // Where the offset has half an hour, the first hour of the answer can begin the day before: it is none of today's.
        if on >= this_day {
            let mm = period["details"]["precipitation_amount"].as_f64();
            let rain = mm.filter(|_| at >= rain_until);
            if rain.is_some() {
                rain_until = at + if one { 3600 } else { 21_600 };
            }
            let said = Said { temp, uv, rain };
            if on == this_day {
                today.insert(at, said);
            } else {
                let is_noon = (at - sun_noon(p, on)).abs() <= 1800;
                days.entry(on).or_default().add(&said, is_noon);
            }
        }
        if at + 3600 <= now {
            continue;
        }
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
            uv,
            clouds: details["cloud_area_fraction"].as_f64(),
            from: details["wind_from_direction"].as_f64(),
        });
        if hours.len() < 48 && at < now + 48 * 3600 {
            hours.push(Hour {
                time: at * 1000,
                temp,
                kind: word,
                chance: period["details"]["probability_of_precipitation"].as_f64(),
                uv,
            });
        }
        if on < this_day {
            continue;
        }
        let distance = ((at + offset_of(p, ts)).rem_euclid(86_400) - 43_200).abs();
        let span = days.entry(on).or_default();
        if code.is_some() && span.noon_distance.is_none_or(|least| distance < least) {
            span.kind = code.and_then(|n| kind(n, has_light(p, on)));
            span.noon_distance = Some(distance);
        }
    }
    let noon_today = sun_noon(p, this_day);
    for (at, said) in &*today {
        let span = days.entry(this_day).or_default();
        span.add(said, (at - noon_today).abs() <= 1800);
    }
    let days = days
        .into_iter()
        .take(7)
        .map(|(on, span)| Day {
            on,
            date: noon(on, here),
            kind: span.kind,
            low: span.low,
            high: span.high,
            rain: span.rain,
            uv: span.uv.filter(|_| span.sees_noon),
            sun: Sun::default(),
        })
        .collect();
    Some(Forecast::new(current?, hours, days, zone_name(p)))
}
