//! Open-Meteo: one answer has all of it.
use super::forecast::{
    Day, Forecast, Hour, Now, Place, Sun, condition_of, has_light, is_day, kind, noon, offset_of,
    zone_name,
};
use jiff::{Timestamp, tz::TimeZone};
use serde_json::Value;
use url::Url;

/// The UV index is the one without clouds, as MET Norway has no other.
pub(super) fn url(p: &Place) -> Url {
    let mut url = Url::parse("https://api.open-meteo.com/v1/forecast").unwrap();
    url.query_pairs_mut()
        .append_pair("latitude", &p.lat.to_string())
        .append_pair("longitude", &p.lon.to_string())
        .append_pair(
            "current",
            concat!(
                "temperature_2m,apparent_temperature,relative_humidity_2m,",
                "weather_code,wind_speed_10m,wind_gusts_10m,pressure_msl,is_day,uv_index_clear_sky,",
                "cloud_cover,wind_direction_10m"
            ),
        )
        .append_pair(
            "hourly",
            concat!(
                "temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,",
                "wind_speed_10m,wind_gusts_10m,pressure_msl,precipitation_probability,is_day,",
                "uv_index_clear_sky,cloud_cover,wind_direction_10m"
            ),
        )
        .append_pair(
            "daily",
            concat!(
                "temperature_2m_max,temperature_2m_min,weather_code,precipitation_sum,",
                "uv_index_clear_sky_max,sunrise,sunset"
            ),
        )
        .append_pair("forecast_hours", "48")
        .append_pair("forecast_days", "7")
        .append_pair("timezone", "auto")
        .append_pair("wind_speed_unit", "ms")
        .append_pair("timeformat", "unixtime");
    url
}

/// Open-Meteo's number: a field of `current`, or row `row` of a field of `hourly`.
fn number_at(block: &Value, name: &str, row: Option<usize>) -> Option<f64> {
    match row {
        Some(i) => block[name][i].as_f64(),
        None => block[name].as_f64(),
    }
}

/// The sun on day `i` of `daily`. A day it doesn't rise on begins and ends at the same moment here, and one it doesn't set on lasts 24 hours.
fn sun(daily: &Value, i: usize) -> Sun {
    let (rise, set) = (daily["sunrise"][i].as_i64(), daily["sunset"][i].as_i64());
    match rise.zip(set).map(|(rise, set)| set - rise) {
        Some(..=0) => Sun::DOWN,
        Some(86_400..) => Sun::UP,
        _ => Sun::at(rise, set),
    }
}

pub(super) fn forecast(v: &Value, p: &Place, now: i64, here: &TimeZone) -> Option<Forecast> {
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
            uv: hourly["uv_index_clear_sky"][i].as_f64(),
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
        uv: number_at(block, "uv_index_clear_sky", row),
        clouds: number_at(block, "cloud_cover", row),
        from: number_at(block, "wind_direction_10m", row),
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
        let light = has_light(p, date);
        days.push(Day {
            on: date,
            date: noon(date, here),
            low: daily["temperature_2m_min"][i].as_f64(),
            high: daily["temperature_2m_max"][i].as_f64(),
            kind: daily["weather_code"][i]
                .as_i64()
                .and_then(|n| kind(n, light)),
            rain: daily["precipitation_sum"][i].as_f64(),
            uv: daily["uv_index_clear_sky_max"][i].as_f64(),
            sun: sun(daily, i),
        });
    }
    days.truncate(7);
    let zone = v["timezone"].as_str().map(String::from);
    let zone = zone.unwrap_or_else(|| zone_name(p));
    Some(Forecast::new(reading, hours, days, zone))
}
