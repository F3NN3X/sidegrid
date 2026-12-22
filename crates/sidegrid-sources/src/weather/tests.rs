use super::forecast::{noon, sun_date};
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
    f.and_then(|f| f.values("A")).unwrap()
}

#[test]
fn both_services_use_the_same_words_and_milliseconds() {
    let a = value(open_meteo::forecast(
        &open_answer(),
        &place(false),
        MIDNIGHT,
        &TimeZone::UTC,
    ));
    let b = value(met_norway::forecast(
        &met_answer(),
        &place(true),
        MIDNIGHT,
        &TimeZone::UTC,
        &mut Today::new(),
    ));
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
    let out = value(open_meteo::forecast(
        &v,
        &place(false),
        MIDNIGHT,
        &TimeZone::UTC,
    ));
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
    let out = value(met_norway::forecast(
        &met_answer(),
        &place(true),
        MIDNIGHT,
        &TimeZone::UTC,
        &mut Today::new(),
    ));
    assert!(out["hours"][1]["temp"].is_null());
    assert_eq!(out["hours"][1]["kind"], "partly-night");
    assert_eq!(out["temps"], json!([4.0, null, 6.0]));
    // No day has a number at all: low and high are null, the hours stay.
    let mut v = open_answer();
    v["daily"] = json!({"time": [MIDNIGHT]});
    let out = value(open_meteo::forecast(
        &v,
        &place(false),
        MIDNIGHT,
        &TimeZone::UTC,
    ));
    assert!(out["low"].is_null() && out["high"].is_null() && out["rain"].is_null());
    assert_eq!(out["hours"].as_array().unwrap().len(), 3);
}

#[test]
fn the_same_answer_an_hour_later_has_no_hour_in_the_past() {
    for (answer, met) in [(open_answer(), false), (met_answer(), true)] {
        let p = place(met);
        let bytes = serde_json::to_vec(&answer).unwrap();
        let at = |now| value(read(&bytes, &p, now, &TimeZone::UTC, &mut Today::new()));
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
    // A PC anywhere reads the weekday of the place from it, a Thursday.
    for zone in [
        "Pacific/Kiritimati",
        "America/Los_Angeles",
        "Asia/Kolkata",
        "Europe/Oslo",
    ] {
        let here = TimeZone::get(zone).unwrap();
        let at = Timestamp::from_millisecond(noon(20_454, &here)).unwrap();
        let read = at.to_zoned(here).weekday();
        assert_eq!(read, jiff::civil::Weekday::Thursday, "{zone}");
    }
    // A place on the other side of the earth: its midnight is the day before in UTC, and the day keeps its date.
    let mut v = open_answer();
    v["utc_offset_seconds"] = json!(46_800);
    v["daily"]["time"] = json!([MIDNIGHT - 46_800, MIDNIGHT + 39_600]);
    let out = value(open_meteo::forecast(
        &v,
        &place(false),
        MIDNIGHT,
        &TimeZone::UTC,
    ));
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

/// 29 March 2026 in Oslo, 00:00. At 02:00 the clocks go to 03:00.
const CHANGE: i64 = 1_774_738_800;
const RISE: i64 = CHANGE + 6 * 3600;
const SET: i64 = CHANGE + 18 * 3600 + 1800;

fn oslo(met: bool) -> Place {
    Place {
        lat: 59.91,
        lon: 10.75,
        met,
        zone: TimeZone::get("Europe/Oslo").ok(),
    }
}

/// One made-up day and the next, as each service says it. The UV index is highest, 3, when the sun is.
fn same_days() -> (Value, Value) {
    let hours: Vec<i64> = (0..48).map(|i| CHANGE + i * 3600).collect();
    let uv = |at: &i64| (3. - ((at - CHANGE) / 3600 % 24 - 12).abs() as f64 * 0.5).max(0.);
    let temp = |at: &i64| ((at - CHANGE) / 3600 % 24) as f64;
    let open = json!({
        "utc_offset_seconds": 3600,
        "timezone": "Europe/Oslo",
        "hourly": {
            "time": hours,
            "temperature_2m": hours.iter().map(temp).collect::<Vec<_>>(),
            "weather_code": vec![0; 48],
            "is_day": hours.iter().map(|at| i64::from(uv(at) > 0.)).collect::<Vec<_>>(),
            "uv_index_clear_sky": hours.iter().map(uv).collect::<Vec<_>>(),
        },
        "current": {"time": CHANGE, "temperature_2m": 0, "uv_index_clear_sky": 0, "weather_code": 0, "is_day": 0},
        "daily": {
            "time": [CHANGE, CHANGE + 86_400],
            "weather_code": [0, 0],
            "uv_index_clear_sky_max": [3, 3],
            "sunrise": [RISE, RISE + 86_400],
            "sunset": [SET, SET + 86_400],
        },
    });
    let rows: Vec<Value> = hours
        .iter()
        .map(|at| {
            let light = if uv(at) > 0. { "day" } else { "night" };
            json!({"time": Timestamp::from_second(*at).unwrap().to_string(), "data": {
                "instant": {"details": {"air_temperature": temp(at), "ultraviolet_index_clear_sky": uv(at)}},
                "next_1_hours": {"summary": {"symbol_code": format!("clearsky_{light}")}, "details": {}}
            }})
        })
        .collect();
    (open, json!({"properties": {"timeseries": rows}}))
}

fn sun_answer(rise: Value, set: Value, is_seen: bool) -> Vec<u8> {
    let v = json!({"properties": {
        "sunrise": {"time": rise}, "sunset": {"time": set}, "solarnoon": {"visible": is_seen}
    }});
    serde_json::to_vec(&v).unwrap()
}

fn met_item(answer: &Value, lat: f64, lon: f64, zone: &str) -> Cached {
    let mut item = Cached::new(
        &Connection::new("a", "A")
            .with_field("latitude", lat)
            .with_field("longitude", lon)
            .with_field("timezone", zone),
    );
    item.body = Some(serde_json::to_vec(answer).unwrap());
    item
}

#[test]
fn both_services_say_the_same_of_one_day_also_when_the_clocks_change() {
    let (open, met) = same_days();
    let a = value(open_meteo::forecast(
        &open,
        &oslo(false),
        CHANGE,
        &TimeZone::UTC,
    ));
    let mut item = met_item(&met, 59.91, 10.75, "Europe/Oslo");
    item.work(CHANGE);
    // Without the sun's answer everything else is there, and the sun is unknown.
    assert_eq!(item.values["temp"], 0.0);
    assert_eq!(item.values["uv-high"], 3.0);
    assert!(item.values["sun"].is_null() && item.values["sunrise"].is_null());
    let (p, on) = (oslo(true), item.sun_due().unwrap());
    let url = met_norway::sun_url(&p, on).unwrap();
    assert!(url.query().unwrap().ends_with("date=2026-03-29"));
    let answer = sun_answer(
        json!("2026-03-29T05:00+00:00"),
        json!("2026-03-29T17:30+00:00"),
        true,
    );
    item.suns.insert(on, met_norway::sun(&answer).unwrap());
    item.work(CHANGE);
    let b = &item.values;
    for name in a.as_object().unwrap().keys() {
        assert!(b.get(name).is_some(), "{name}");
    }
    for name in [
        "temp", "kind", "uv", "uv-high", "sun", "sunrise", "sunset", "zone", "hours",
    ] {
        assert_eq!(a[name], b[name], "{name}");
    }
    assert_eq!(a["sunrise"], RISE * 1000);
    assert_eq!(a["hours"][12]["uv"], 3.0);
    // The day has 23 hours there, and each of the two keeps its own.
    let names = |v: &Value| {
        v["days"][0]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&a), names(b));
    assert_eq!(b["days"][0]["high"], 22.0);
    for name in ["uv", "sun", "sunrise", "sunset", "kind"] {
        assert_eq!(a["days"][0][name], b["days"][0][name], "{name}");
    }
    assert_eq!(a["days"][1]["uv"], b["days"][1]["uv"]);
}

#[test]
fn what_is_over_of_today_still_counts_also_after_a_restart() {
    let (_, mut met) = same_days();
    let rows = met["properties"]["timeseries"].as_array_mut().unwrap();
    for row in &mut *rows {
        row["data"]["next_1_hours"]["details"] = json!({"precipitation_amount": 1});
    }
    let evening = CHANGE + 20 * 3600;
    let later = json!({"properties": {"timeseries": rows[20..]}});
    let mut item = met_item(&met, 59.91, 10.75, "Europe/Oslo");
    item.work(CHANGE);
    let of_today = |item: &Cached| {
        ["low", "high", "rain", "uv"].map(|name| item.values["days"][0][name].as_f64())
    };
    let whole = [Some(0.), Some(22.), Some(23.), Some(3.)];
    assert_eq!(of_today(&item), whole);
    // The evening's answer begins with the evening.
    item.body = Some(serde_json::to_vec(&later).unwrap());
    item.work(evening);
    assert_eq!(of_today(&item), whole);
    let (place, told) = item.told().unwrap();
    let mut again = met_item(&later, 59.91, 10.75, "Europe/Oslo");
    again.remember(&json!({ place: told }));
    again.work(evening);
    assert_eq!(of_today(&again), whole);
    // Who never heard of the day knows what is left of it, and says nothing of the UV index at noon.
    let mut new = met_item(&later, 59.91, 10.75, "Europe/Oslo");
    new.work(evening);
    assert_eq!(of_today(&new), [Some(20.), Some(22.), Some(3.), None]);
}

#[tokio::test(start_paused = true)]
async fn each_date_of_the_sun_waits_by_itself() {
    let (_, met) = same_days();
    let mut item = met_item(&met, 59.91, 10.75, "Europe/Oslo");
    item.work(CHANGE);
    let [today, tomorrow, ..] = item.days[..] else {
        panic!("two days");
    };
    assert_eq!(item.sun_due(), Some(today));
    // Today's fails, and tomorrow's is next.
    let wait = (Instant::now() + POLL, true);
    item.sun_waits.insert(today, wait);
    assert_eq!(item.sun_due(), Some(tomorrow));
    item.suns.insert(tomorrow, Sun::UP);
    assert_eq!(item.sun_due(), None);
    assert!(matches!(item.state(), State::Ok { note: Some(_) }));
    tokio::time::advance(POLL).await;
    assert_eq!(item.sun_due(), Some(today));
}

#[tokio::test(start_paused = true)]
async fn the_sun_of_a_new_date_is_not_asked_for_at_midnight() {
    // Three days there, and no change of the clocks.
    let midnight = CHANGE + 86_400 - 3600;
    let rows: Vec<Value> = (0..72)
        .map(|i| {
            let at = Timestamp::from_second(midnight + i * 3600).unwrap();
            json!({"time": at.to_string(), "data": {"instant": {"details": {}}}})
        })
        .collect();
    let rows = json!({"properties": {"timeseries": rows}});
    let mut item = met_item(&rows, 59.91, 10.75, "Europe/Oslo");
    item.work(midnight);
    for on in item.days[..2].iter().copied() {
        item.suns.insert(on, Sun::UP);
    }
    // Two are asked for, and not the third.
    assert_eq!(item.suns_missing().count(), 0);
    item.work(midnight + 86_400);
    let (on, at) = item.suns_missing().next().unwrap();
    assert_eq!(on, item.days[1]);
    let wait = (at - Instant::now()).as_secs();
    assert!(SPREAD.contains(&wait), "{wait}");
}

#[test]
fn an_hour_of_the_day_before_is_none_of_todays() {
    // Midnight in India on 2 January 2026 is at half past six in the evening.
    let midnight = MIDNIGHT + 18 * 3600 + 1800;
    let row = |at: i64, temp: i64, rain: i64| {
        json!({"time": Timestamp::from_second(at).unwrap().to_string(), "data": {
            "instant": {"details": {"air_temperature": temp}},
            "next_1_hours": {"summary": {"symbol_code": "rain"}, "details": {"precipitation_amount": rain}}
        }})
    };
    let rows = [
        row(midnight - 1800, 40, 9),
        row(midnight + 1800, 20, 1),
        row(midnight + 5400, 21, 1),
    ];
    let answer = json!({"properties": {"timeseries": rows}});
    let mut item = met_item(&answer, 28.6, 77.2, "Asia/Kolkata");
    item.work(midnight + 600);
    assert_eq!(item.days, [20_455]);
    let day = &item.values["days"][0];
    assert_eq!(
        (&day["low"], &day["high"], &day["rain"]),
        (&json!(20.0), &json!(21.0), &json!(2.0))
    );
    assert_eq!(item.values["hours"].as_array().unwrap().len(), 3);
}

#[test]
fn a_day_without_a_sunrise_or_a_sunset_says_so_and_has_the_right_pictures() {
    let zone = "Arctic/Longyearbyen";
    let place = Place {
        lat: 78.22,
        lon: 15.65,
        met: false,
        zone: TimeZone::get(zone).ok(),
    };
    // Midnight there on 22 December and on 22 June 2026, with 24 hours of a clear sky.
    for (midnight, offset, length, word, light) in [
        (1_797_894_000, 3600, 0, "down", "clear-night"),
        (1_782_079_200, 7200, 86_400, "up", "clear"),
    ] {
        let times: Vec<i64> = (0..24).map(|i| midnight + i * 3600).collect();
        let open = json!({
            "utc_offset_seconds": offset,
            "hourly": {"time": times, "weather_code": vec![0; 24]},
            "daily": {"time": [midnight], "weather_code": [0], "uv_index_clear_sky_max": [0],
                "sunrise": [midnight], "sunset": [midnight + length]},
        });
        let rows: Vec<Value> = times.iter().map(|at| json!({
            "time": Timestamp::from_second(*at).unwrap().to_string(),
            "data": {"instant": {"details": {}}, "next_1_hours": {"summary": {"symbol_code": "clearsky"}}}
        })).collect();
        let mut item = met_item(
            &json!({"properties": {"timeseries": rows}}),
            78.22,
            15.65,
            zone,
        );
        item.work(midnight);
        let answer = sun_answer(Value::Null, Value::Null, word == "up");
        item.suns
            .insert(item.days[0], met_norway::sun(&answer).unwrap());
        item.work(midnight);
        let a = value(open_meteo::forecast(
            &open,
            &place,
            midnight,
            &TimeZone::UTC,
        ));
        for v in [&a, &item.values] {
            assert_eq!(
                (&v["sun"], &v["days"][0]["sun"]),
                (&json!(word), &json!(word))
            );
            assert!(v["sunrise"].is_null() && v["sunset"].is_null());
            assert_eq!(v["days"][0]["kind"], light);
            // At midnight and at noon.
            assert_eq!(
                (&v["hours"][0]["kind"], &v["hours"][12]["kind"]),
                (&json!(light), &json!(light))
            );
        }
        assert_eq!(a["uv-high"], 0.0);
    }
}

#[test]
fn a_clock_a_day_ahead_of_the_sun_asks_for_the_suns_own_date() {
    let there = |lon, zone| Place {
        lat: 1.87,
        lon,
        met: true,
        zone: TimeZone::get(zone).ok(),
    };
    assert_eq!(
        sun_date(&there(-157.4, "Pacific/Kiritimati"), 20_454),
        20_453
    );
    assert_eq!(sun_date(&there(174.8, "Pacific/Auckland"), 20_454), 20_454);
    assert_eq!(sun_date(&there(10.75, "Europe/Oslo"), 20_454), 20_454);
}
