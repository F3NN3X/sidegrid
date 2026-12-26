//! The days of a month, for a card that pages through them. Every card names the month it shows, `now` or one such as 2026-11, and gets the
//! names of the two beside it. So none pages another one, and only the months that a page shows are worked out.
use super::Feed;
use super::ical::{self, DAY_MS, Event, LocalZone, midnight, to_instant};
use crate::clock::first_day;
use crate::host::Context;
use crate::reading::Reading;
use jiff::civil::{Date, date};
use jiff::{Timestamp, ToSpan};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::Arc;

/// So many months can be paged through, on either side of this one.
const MONTHS: i32 = 24;
/// Of so many on either side of one that is shown it is said already which are beside them: whoever touches a key again before the next look
/// (`LOOK` in calendar.rs) goes on from there.
const NEAR: i32 = 6;
/// The month it is now, whichever that is.
const NOW: &str = "now";

fn day_at(at: i64, local: LocalZone) -> Date {
    // The beginning of its day, as that day's number since 1970: no zone is more than half a day away from noon.
    let days = (midnight(at, local) + DAY_MS / 2).div_euclid(DAY_MS);
    let near = date(1970, 1, 1).saturating_add(days.days());
    let begins = |day: &Date| begin(*day, local) <= at;
    let all = [near.tomorrow().unwrap_or(near), near];
    all.into_iter()
        .find(begins)
        .unwrap_or(near.yesterday().unwrap_or(near))
}

/// When a day begins, in ms.
fn begin(day: Date, local: LocalZone) -> i64 {
    let days = day.duration_since(date(1970, 1, 1)).as_hours() / 24;
    to_instant(days * DAY_MS, None, local)
}

fn id_of(month: Date) -> String {
    format!("{:04}-{:02}", month.year(), month.month())
}

/// The first of the month that is so many after the one of `today`.
fn first_of(today: Date, months: i32) -> Date {
    today.first_of_month().saturating_add(months.months())
}

/// The names a month can be asked by, each with how far it is from now.
fn names(today: Date) -> impl Iterator<Item = (String, i32)> {
    let all = (-MONTHS..=MONTHS).map(move |months| (id_of(first_of(today, months)), months));
    std::iter::once((NOW.to_string(), 0)).chain(all)
}

/// The days that have an appointment. None as long as no calendar has answered.
fn busy(
    all: &[Arc<Vec<Event>>],
    days: &[(Date, i64, i64)],
    local: LocalZone,
) -> Option<HashSet<Date>> {
    let spans: Vec<_> = days.iter().map(|(_, from, to)| (*from, *to)).collect();
    let mut found = HashSet::new();
    for events in all {
        let busy = ical::busy(events, &spans, local);
        let own = days.iter().zip(busy).filter(|(_, is_busy)| *is_busy);
        found.extend(own.map(|((day, ..), _)| *day));
    }
    (!all.is_empty()).then_some(found)
}

/// Which month it is, and which are beside it. It takes no appointments, so it costs nothing.
fn place(name: &str, months: i32, today: Date, local: LocalZone) -> [Reading; 3] {
    let beside = |months: i32| (months.abs() <= MONTHS).then(|| id_of(first_of(today, months)));
    let of =
        |what: &str, value: Value| Reading::new(format!("calendar.month.{name}.{what}"), value);
    [
        of(
            "at",
            (begin(first_of(today, months), local) + DAY_MS / 2).into(),
        ),
        of("before", beside(months - 1).into()),
        of("after", beside(months + 1).into()),
    ]
}

/// What there is of the month that is asked for as `name`, `months` away. `first` is the day a week begins with, in days after Monday.
fn readings(
    name: &str,
    months: i32,
    all: &[Arc<Vec<Event>>],
    first: u8,
    now: i64,
    local: LocalZone,
) -> Vec<Reading> {
    let today = day_at(now, local);
    let into_week = |day: Date| (day.weekday().to_monday_zero_offset() + 7 - first as i8) % 7;
    let week = today.saturating_sub(i64::from(into_week(today)).days());
    let start = first_of(today, months);
    let ends = |day: Date| day.tomorrow().map_or(i64::MAX, |next| begin(next, local));
    let days: Vec<_> = start
        .series(1.day())
        .take(start.days_in_month().unsigned_abs().into())
        .map(|day| (day, begin(day, local), ends(day)))
        .collect();
    let busy = busy(all, &days, local);
    let empty = (1..=into_week(start)).map(|i| json!({ "id": format!("before-{i}") }));
    let rows = days.iter().map(|(day, from, _)| {
        json!({
            "id": day.to_string(),
            "n": day.day(),
            "at": from + DAY_MS / 2,
            "state": if *day == today { "on" } else { "off" },
            "events": busy.as_ref().map(|busy| busy.contains(day)),
            "this-week": *day >= week && *day < week.saturating_add(7.days()),
        })
    });
    let days = Reading::new(
        format!("calendar.month.{name}.days"),
        empty.chain(rows).collect::<Value>(),
    );
    let mut all = vec![days];
    all.extend(place(name, months, today, local));
    all
}

/// The months that are shown now, by the names they are asked by.
pub(super) fn shown(context: &Context, now: i64) -> Vec<(String, i32)> {
    if !context.wanted("calendar.month.*") {
        return Vec::new();
    }
    const PARTS: [&str; 4] = ["days", "at", "before", "after"];
    let is_seen = |name: &str| {
        PARTS
            .iter()
            .any(|part| context.seen(&format!("calendar.month.{name}.{part}")))
    };
    names(day_at(now, LocalZone::System))
        .filter(|(name, _)| is_seen(name))
        .collect()
}

/// Works out the months that are shown. A lot of repeats can take a while, so nothing else waits for it.
pub(super) async fn publish(context: &Context, feeds: &[Feed], shown: &[(String, i32)]) {
    if shown.is_empty() {
        return;
    }
    let all: Vec<_> = feeds
        .iter()
        .filter_map(|feed| feed.events.clone())
        .collect();
    let first = first_day(context.setting("units.week").as_ref());
    let shown = shown.to_vec();
    let now = Timestamp::now().as_millisecond();
    let work = move || {
        let of = |(name, months): &(String, i32)| {
            readings(name, *months, &all, first, now, LocalZone::System)
        };
        let today = day_at(now, LocalZone::System);
        let near = names(today).filter(|(name, months)| {
            name != NOW && shown.iter().any(|(_, one)| (one - months).abs() <= NEAR)
        });
        let near = near.flat_map(|(name, months)| place(&name, months, today, LocalZone::System));
        near.chain(shown.iter().flat_map(of)).collect()
    };
    if let Ok(readings) = tokio::task::spawn_blocking(work).await {
        context.publish(readings);
    }
}

#[test]
fn a_month_says_what_its_days_are_and_which_are_beside_it() {
    const HERE: LocalZone = LocalZone::Pinned("Europe/Berlin");
    let at = |text: &str| text.parse::<Timestamp>().unwrap().as_millisecond();
    let ics = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:a\nDTSTART:20261102T220000Z\nDTEND:20261103T020000Z\nRRULE:FREQ=WEEKLY\nEND:VEVENT\n\
        BEGIN:VEVENT\nUID:b\nDTSTART;VALUE=DATE:20261118\nDTEND;VALUE=DATE:20261120\nEND:VEVENT\nEND:VCALENDAR";
    let events = [Arc::new(ical::parse_ics(ics))];
    // Half past midnight there, on the last day of October, and the clock goes back in that month.
    let now = at("2026-10-30T23:30:00Z");
    let of = |name: &str, months: i32, all: &[Arc<Vec<Event>>]| {
        readings(name, months, all, 0, now, HERE)
            .into_iter()
            .map(|one| one.value)
            .collect::<Vec<_>>()
    };
    let which = |rows: &Value, field: &str, is: Value| -> Vec<u64> {
        let rows = rows
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row[field] == is);
        rows.filter_map(|row| row["n"].as_u64()).collect()
    };
    let this = of("now", 0, &events);
    assert_eq!(which(&this[0], "state", json!("on")), [31]);
    assert_eq!(
        which(&this[0], "this-week", json!(true)),
        [26, 27, 28, 29, 30, 31]
    );
    assert_eq!((&this[2], &this[3]), (&json!("2026-09"), &json!("2026-11")));
    let next = of("2026-11", 1, &events);
    assert_eq!(next[0].as_array().unwrap().len(), 6 + 30);
    assert_eq!(
        which(&next[0], "events", json!(true)),
        [2, 9, 16, 18, 19, 23, 30]
    );
    assert_eq!(which(&next[0], "this-week", json!(true)), [1]);
    assert_eq!(next[1], json!(at("2026-11-01T11:00:00Z")));
    assert_eq!(of("2028-10", MONTHS, &events)[3], Value::Null);
    // Without a calendar nobody knows whether there is anything.
    assert_eq!(
        which(&of("now", 0, &[])[0], "events", Value::Null).len(),
        31
    );
}

#[test]
fn no_repeat_hides_the_days_of_another_and_a_hostile_one_ends() {
    const HERE: LocalZone = LocalZone::Pinned("UTC");
    let now = "2026-11-10T12:00:00Z"
        .parse::<Timestamp>()
        .unwrap()
        .as_millisecond();
    let busy = |events: &str| -> Vec<u64> {
        let ics = format!("BEGIN:VCALENDAR\n{events}END:VCALENDAR");
        let all = [Arc::new(ical::parse_ics(&ics))];
        let rows = readings("now", 0, &all, 0, now, HERE).remove(0).value;
        let rows = rows
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["events"] == true);
        rows.filter_map(|row| row["n"].as_u64()).collect()
    };
    let one = |uid: &str, rest: &str| format!("BEGIN:VEVENT\nUID:{uid}\n{rest}\nEND:VEVENT\n");
    // Every six hours until the 5th, of which the first of the 4th is left out.
    let often = one(
        "a",
        "DTSTART:20261102T010000Z\nRRULE:FREQ=HOURLY;INTERVAL=6;UNTIL=20261105T230000Z\nEXDATE:20261104T010000Z",
    );
    assert_eq!(busy(&often), [2, 3, 4, 5]);
    // More than 200 in the first days, and one at the end of the month.
    let many: String = (0..300)
        .map(|i| one(&format!("m{i}"), "DTSTART:20261101T080000Z"))
        .collect();
    let last = one("z", "DTSTART:20261130T000000Z");
    assert_eq!(busy(&format!("{many}{last}")), [1, 30]);
    let hostile = one("h", "DTSTART:19700101T000000Z\nRRULE:FREQ=SECONDLY");
    assert_eq!(busy(&hostile).len(), 30);
}
