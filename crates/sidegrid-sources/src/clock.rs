//! The time, how far the day, week and year are, and the parts of this month.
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
            let mut day = None;
            loop {
                let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
                let mut readings = every_second(now);
                if day != Some(now.date()) {
                    day = Some(now.date());
                    readings.extend(every_day(now.date()));
                }
                context.publish(readings);
                context.state(State::Ok { note: None });
                if !context
                    .pause(Duration::from_millis(1000 - u64::from(now.millisecond())))
                    .await
                {
                    return Ok(());
                }
            }
        })
    }
}

/// What changes with the time, as it is at `now`.
pub fn every_second(now: OffsetDateTime) -> Vec<Reading> {
    let into_day =
        f64::from(now.hour()) * 3600.0 + f64::from(now.minute()) * 60.0 + f64::from(now.second());
    let day = into_day / 86400.0;
    let week = (f64::from(now.weekday().number_days_from_monday()) + day) / 7.0;
    let year =
        (f64::from(now.ordinal() - 1) + day) / f64::from(time::util::days_in_year(now.year()));
    vec![
        Reading::new("now", now.unix_timestamp() * 1000),
        Reading::number("clock.day", day * 100.0),
        Reading::number("clock.week", week * 100.0),
        Reading::number("clock.year", year * 100.0),
    ]
}

/// What changes with the date: this month's days, the weekday letters, the month and the week.
pub fn every_day(date: Date) -> Vec<Reading> {
    let days: Vec<Value> = (1..=time::util::days_in_month(date.month(), date.year()))
        .map(|n| json!({ "n": n, "state": if n == date.day() { "on" } else { "off" } }))
        .collect();
    let weekdays: Vec<Value> = WEEKDAYS
        .iter()
        .map(|(id, letter)| json!({ "id": id, "name": letter }))
        .collect();
    vec![
        Reading::new("calendar.days", days),
        Reading::new("calendar.weekdays", weekdays),
        Reading::new(
            "calendar.month",
            format!("{} {}", MONTHS[date.month() as usize - 1], date.year()),
        ),
        Reading::new("calendar.week", date.iso_week()),
    ]
}
