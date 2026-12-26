//! The time, how far the minute, day, week and year are, and the parts of this month. The user says which day a week begins with.
use crate::host::{Context, Run, Source};
use crate::reading::{Reading, State};
use serde_json::{Value, json};
use std::time::Duration;
use time::{Date, OffsetDateTime};

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const WEEKDAYS: [(&str, &str); 7] = [
    ("mon", "M"),
    ("tue", "T"),
    ("wed", "W"),
    ("thu", "T"),
    ("fri", "F"),
    ("sat", "S"),
    ("sun", "S"),
];

pub struct Clock;

impl Source for Clock {
    fn id(&self) -> &'static str {
        "clock"
    }

    fn declares(&self) -> &'static [&'static str] {
        &["clock"]
    }

    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(async move {
            let mut shown = None;
            loop {
                let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
                let first = first_day(context.setting("units.week").as_ref());
                let mut readings = every_second(now, first);
                if shown != Some((now.date(), first)) {
                    shown = Some((now.date(), first));
                    readings.extend(every_day(now, first));
                }
                context.publish(readings);
                context.state(State::Ok { note: None });
                let next = Duration::from_millis(1000 - u64::from(now.millisecond()));
                tokio::select! {
                    keep_on = context.pause(next) => if !keep_on {
                        return Ok(());
                    },
                    // The first day of the week can be another one.
                    () = context.changed() => {}
                }
            }
        })
    }
}

/// The day a week begins with, in days after Monday, as `units.week` has it.
pub(crate) fn first_day(setting: Option<&Value>) -> u8 {
    match setting.and_then(Value::as_str) {
        Some("monday") => 0,
        Some("saturday") => 5,
        Some("sunday") => 6,
        // Left to Windows.
        _ => of_windows().unwrap_or(0),
    }
}

#[cfg(windows)]
fn of_windows() -> Option<u8> {
    crate::win::locale::first_day()
}

#[cfg(not(windows))]
fn of_windows() -> Option<u8> {
    None
}

/// How many days of its week come before this one.
fn into_week(date: Date, first: u8) -> u8 {
    (date.weekday().number_days_from_monday() + 7 - first) % 7
}

/// What changes with the time, as it is at `now`.
fn every_second(now: OffsetDateTime, first: u8) -> Vec<Reading> {
    let into_day =
        f64::from(now.hour()) * 3600.0 + f64::from(now.minute()) * 60.0 + f64::from(now.second());
    let day = into_day / 86400.0;
    let week = (f64::from(into_week(now.date(), first)) + day) / 7.0;
    let year =
        (f64::from(now.ordinal() - 1) + day) / f64::from(time::util::days_in_year(now.year()));
    vec![
        Reading::new("now", now.unix_timestamp() * 1000),
        Reading::number("clock.minute", f64::from(now.second()) / 0.6),
        Reading::number("clock.day", day * 100.0),
        Reading::number("clock.week", week * 100.0),
        Reading::number("clock.year", year * 100.0),
    ]
}

/// What changes with the date: this month's days, the weekday letters, the month and the week. The days begin with an empty place for each
/// day of the first week that is of the month before, so seven in a row stand under their letters. The names here are English: a page writes
/// those of the user's language from `calendar.date`, the noon of this day, and from `at` of each weekday, the noon of that one in this week.
fn every_day(now: OffsetDateTime, first: u8) -> Vec<Reading> {
    let date = now.date();
    let before = date
        .replace_day(1)
        .map_or(0, |start| into_week(start, first));
    // The day of this month that the week began on, which is below 1 when that was in the one before.
    let week = i64::from(date.day()) - i64::from(into_week(date, first));
    let days = (1..=time::util::days_in_month(date.month(), date.year())).map(|n| {
        let state = if n == date.day() { "on" } else { "off" };
        let is_near = (week..week + 7).contains(&i64::from(n));
        json!({ "id": format!("day-{n}"), "n": n, "state": state, "this-week": is_near })
    });
    let empty = (1..=before).map(|i| json!({ "id": format!("before-{i}") }));
    let weekdays = WEEKDAYS.iter().cycle().skip(usize::from(first)).take(7);
    let noon = date.midnight().assume_offset(now.offset()).unix_timestamp() + 12 * 3600;
    let start = noon - i64::from(into_week(date, first)) * 86_400;
    let weekdays: Vec<Value> = (0..)
        .zip(weekdays)
        .map(|(i, (id, letter))| {
            let at = start + i * 86_400;
            let state = if at == noon { "on" } else { "off" };
            json!({ "id": id, "name": letter, "at": at * 1000, "state": state })
        })
        .collect();
    vec![
        Reading::new("calendar.days", empty.chain(days).collect::<Vec<Value>>()),
        // The day of the days above, for a page in another time zone too.
        Reading::new("calendar.date", noon * 1000),
        Reading::new("calendar.weekdays", weekdays),
        Reading::new(
            "calendar.month",
            format!("{} {}", MONTHS[date.month() as usize - 1], date.year()),
        ),
        // The number stays that of ISO, whichever day a week begins with.
        Reading::new("calendar.week", date.iso_week()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Recorder, start};
    use std::sync::Arc;
    use time::Month;

    #[test]
    fn a_week_begins_with_the_day_the_user_says() {
        // A Wednesday, of a month that begins with a Tuesday.
        let date = Date::from_calendar_date(2026, Month::September, 30).unwrap();
        let noon = date.midnight().assume_utc() + Duration::from_secs(12 * 3600);
        for (setting, letters, before, days) in [
            ("monday", "MTWTFSS", 1, 2.5),
            ("sunday", "SMTWTFS", 2, 3.5),
            ("saturday", "SSMTWTF", 3, 4.5),
        ] {
            let first = first_day(Some(&json!(setting)));
            let read = |readings: Vec<Reading>, name: &str| {
                let found = readings.into_iter().find(|r| r.name == name);
                found.unwrap().value
            };
            let week = read(every_second(noon, first), "clock.week");
            assert!((week.as_f64().unwrap() - days / 0.07).abs() < 0.1, "{week}");
            let weekdays = read(every_day(noon, first), "calendar.weekdays");
            let names = weekdays.as_array().unwrap().iter();
            let names: String = names.map(|d| d["name"].as_str().unwrap()).collect();
            assert_eq!(names, letters);
            for (i, day) in (0..).zip(weekdays.as_array().unwrap()) {
                let at = noon + Duration::from_secs(86_400) * i
                    - Duration::from_secs(86_400) * (before as u32 + 1);
                assert_eq!(day["at"], json!(at.unix_timestamp() * 1000));
                assert_eq!(day["state"] == "on", at == noon);
            }
            let rows = read(every_day(noon, first), "calendar.days");
            let rows = rows.as_array().unwrap();
            assert_eq!(rows.iter().position(|d| d["n"] == 1), Some(before));
            assert_eq!(rows.len(), before + 30);
            let near = rows.iter().filter(|d| d["this-week"] == true).count();
            assert_eq!(near, before + 2);
            assert_eq!(read(every_day(noon, first), "calendar.week"), json!(40));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn another_first_day_is_seen_at_once() {
        let host = Arc::new(Recorder::new().with_setting("units.week", json!("monday")));
        let running = start(Arc::new(Clock), host.clone());
        let first = || host.values()["calendar.weekdays"][0]["id"].clone();
        tokio::time::sleep(Duration::from_millis(1)).await;
        assert_eq!(first(), json!("mon"));
        host.set_setting("units.week", json!("sunday"));
        tokio::time::sleep(Duration::from_millis(1)).await;
        assert_eq!(first(), json!("sun"));
        running.stop().await;
    }
}
