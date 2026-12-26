//! What both services give: a place, its forecast in one shape, the words and pictures of the weather, and where the sun is.
use super::{met_norway, open_meteo};
use crate::Connection;
use jiff::{Timestamp, tz::TimeZone};
use serde::Serialize;
use serde_json::Value;
use url::Url;

/// The words for a WMO weather code (Open-Meteo's `weather_code`), in the words the widgets' icons read.
pub(super) fn condition_of(code: i64) -> &'static str {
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
/// Whether the sun is up (its centre above -0.833 degrees: the horizon with refraction) at `lat`, `lon` at `unix` seconds. NOAA's
/// low-precision solar position, good to a minute or two, which an hourly forecast does not notice.
pub(super) fn is_day(lat: f64, lon: f64, unix: i64) -> bool {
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

pub(super) fn kind(code: i64, day: bool) -> Option<&'static str> {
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

/// The nearest of eight points of the compass.
fn point(degrees: f64) -> Option<&'static str> {
    let points = ["n", "ne", "e", "se", "s", "sw", "w", "nw"];
    let at = (degrees.rem_euclid(360.0) / 45.0).round() as usize % points.len();
    degrees.is_finite().then(|| points[at])
}

/// A colour for the weather, that can be seen on a dark card and on a light one.
fn tint(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "clear" => "#f8b03a",
        "clear-night" => "#5f70b4",
        "partly" | "partly-night" | "cloud" => "#8094b4",
        "fog" => "#9698a4",
        "drizzle" => "#6094d8",
        "rain" => "#4880d0",
        "sleet" => "#6ea2de",
        "snow" => "#94c4ec",
        "storm" => "#8a60c2",
        _ => return None,
    })
}

pub(super) struct Place {
    pub(super) lat: f64,
    pub(super) lon: f64,
    pub(super) met: bool,
    pub(super) zone: Option<TimeZone>,
}
impl Place {
    pub(super) fn from(c: &Connection) -> Option<Self> {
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
    pub(super) fn url(&self) -> Url {
        if self.met {
            met_norway::url(self)
        } else {
            open_meteo::url(self)
        }
    }
}

#[derive(Serialize)]
pub(super) struct Now {
    pub(super) temp: Option<f64>,
    pub(super) kind: Option<&'static str>,
    pub(super) text: Option<&'static str>,
    pub(super) feels: Option<f64>,
    pub(super) wind: Option<f64>,
    pub(super) gust: Option<f64>,
    pub(super) humidity: Option<f64>,
    pub(super) pressure: Option<f64>,
    pub(super) uv: Option<f64>,
    pub(super) clouds: Option<f64>,
    /// The degrees that the wind comes from: 0 is north, and 90 is east.
    #[serde(rename = "wind.from")]
    pub(super) from: Option<f64>,
}

#[derive(Serialize)]
pub(super) struct Hour {
    pub(super) time: i64,
    pub(super) temp: Option<f64>,
    pub(super) kind: Option<&'static str>,
    pub(super) chance: Option<f64>,
    pub(super) uv: Option<f64>,
}

/// When the sun comes up and goes down, in milliseconds. Near the poles there are days without one of them or both, and the word says so.
#[derive(Serialize, Clone, Copy, Default, Debug, PartialEq)]
pub(super) struct Sun {
    /// "usual", "up" when it doesn't set, "down" when it doesn't rise.
    sun: Option<&'static str>,
    sunrise: Option<i64>,
    sunset: Option<i64>,
}

impl Sun {
    pub(super) const UP: Self = Self {
        sun: Some("up"),
        sunrise: None,
        sunset: None,
    };
    pub(super) const DOWN: Self = Self {
        sun: Some("down"),
        ..Self::UP
    };

    /// As it was kept.
    pub(super) fn read(kept: &Value) -> Option<Self> {
        let sun = ["usual", "up", "down"];
        Some(Self {
            sun: Some(sun.into_iter().find(|word| kept["sun"] == *word)?),
            sunrise: kept["sunrise"].as_i64(),
            sunset: kept["sunset"].as_i64(),
        })
    }

    /// From Unix seconds.
    pub(super) fn at(sunrise: Option<i64>, sunset: Option<i64>) -> Self {
        let sun = match (sunrise, sunset) {
            (None, None) => None,
            (Some(_), None) => Some("up"),
            (_, Some(_)) => Some("usual"),
        };
        let millis = |at: i64| at.saturating_mul(1000);
        Self {
            sun,
            sunrise: sunrise.map(millis),
            sunset: sunset.map(millis),
        }
    }
}

#[derive(Serialize)]
pub(super) struct Day {
    /// Its date there, in days since 1970.
    #[serde(skip)]
    pub(super) on: i64,
    pub(super) date: i64,
    pub(super) low: Option<f64>,
    pub(super) high: Option<f64>,
    pub(super) kind: Option<&'static str>,
    pub(super) rain: Option<f64>,
    /// The highest of the day.
    pub(super) uv: Option<f64>,
    #[serde(flatten)]
    pub(super) sun: Sun,
}

/// What a place publishes, apart from its name.
#[derive(Serialize)]
pub(super) struct Forecast {
    #[serde(flatten)]
    now: Now,
    hours: Vec<Hour>,
    pub(super) days: Vec<Day>,
    low: Option<f64>,
    high: Option<f64>,
    temps: Vec<Option<f64>>,
    /// The time zone of the place, by its name in the IANA database: its times are told in it.
    zone: String,
}

/// What today has of its own names.
#[derive(Serialize)]
struct Today<'a> {
    place: &'a str,
    #[serde(flatten)]
    all: &'a Forecast,
    #[serde(rename = "wind.point")]
    point: Option<&'static str>,
    tint: Option<&'static str>,
    rain: Option<f64>,
    #[serde(rename = "uv-high")]
    uv_high: Option<f64>,
    #[serde(flatten)]
    sun: Sun,
}

impl Forecast {
    pub(super) fn new(now: Now, hours: Vec<Hour>, days: Vec<Day>, zone: String) -> Self {
        Self {
            now,
            low: days.iter().filter_map(|d| d.low).reduce(f64::min),
            high: days.iter().filter_map(|d| d.high).reduce(f64::max),
            temps: hours.iter().take(24).map(|h| h.temp).collect(),
            hours,
            days,
            zone,
        }
    }

    /// As it is published, with the name of its place.
    pub(super) fn values(&self, place: &str) -> Option<Value> {
        let today = self.days.first();
        let all = Today {
            place,
            all: self,
            point: self.now.from.and_then(point),
            tint: self.now.kind.and_then(tint),
            rain: today.and_then(|d| d.rain),
            uv_high: today.and_then(|d| d.uv),
            sun: today.map(|d| d.sun).unwrap_or_default(),
        };
        serde_json::to_value(all).ok()
    }
}

/// The values of a place by their names: `weather.<id>.temp`, and of the first place also `weather.temp`.
pub(super) fn named(id: &str, is_first: bool, values: &Value) -> Vec<(String, Value)> {
    let mut all = vec![];
    for (field, value) in values.as_object().into_iter().flatten() {
        all.push((format!("weather.{id}.{field}"), value.clone()));
        if is_first {
            all.push((format!("weather.{field}"), value.clone()));
        }
    }
    all
}

/// Noon of a calendar date (days since 1970) in `zone`, as milliseconds: a day's name is the same wherever its place is.
pub(super) fn noon(days: i64, zone: &TimeZone) -> i64 {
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
pub(super) fn offset_of(p: &Place, at: Timestamp) -> i64 {
    p.zone.as_ref().map_or_else(
        || (p.lon / 15.).round() as i64 * 3600,
        |z| i64::from(z.to_offset(at).seconds()),
    )
}

/// The name of the time zone there: its own, else the one [`offset_of`] takes. In "Etc" a place in the east has a minus.
pub(super) fn zone_name(p: &Place) -> String {
    let own = p.zone.as_ref().and_then(TimeZone::iana_name);
    own.map_or_else(
        || match (p.lon / 15.).round() as i64 {
            0 => "Etc/GMT".into(),
            hours => format!("Etc/GMT{:+}", -hours),
        },
        String::from,
    )
}

/// How far the sun is ahead of UTC there, in seconds.
fn sun_ahead(p: &Place) -> i64 {
    (p.lon * 240.) as i64
}

/// When the sun is highest on a date there (days since 1970), in Unix seconds and to a quarter of an hour. Some clocks are a day away from
/// the sun, so it is the one nearest to noon by the clock.
pub(super) fn sun_noon(p: &Place, on: i64) -> i64 {
    let noon = on.saturating_mul(86_400) + 43_200;
    let clock = noon - offset_of(p, Timestamp::from_second(noon).unwrap_or_default());
    let own = 43_200 - sun_ahead(p);
    own + (clock - own + 43_200).div_euclid(86_400) * 86_400
}

/// The date by the sun that a date there is, which some clocks are a day ahead of.
pub(super) fn sun_date(p: &Place, on: i64) -> i64 {
    (sun_noon(p, on) + sun_ahead(p)).div_euclid(86_400)
}

/// Whether the sun comes up at all on a date there: without it, a day has the pictures of the night.
pub(super) fn has_light(p: &Place, on: i64) -> bool {
    is_day(p.lat, p.lon, sun_noon(p, on))
}
