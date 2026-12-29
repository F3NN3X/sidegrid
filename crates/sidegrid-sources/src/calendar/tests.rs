use super::*;
use crate::{Recorder, start};
use ical::LocalZone;

const UTC: LocalZone = LocalZone::Pinned("UTC");
const ICS: &str = "BEGIN:VCALENDAR
BEGIN:VEVENT
UID:one
SUMMARY:Standup
DTSTART:20260302T090000Z
DTEND:20260302T093000Z
END:VEVENT
BEGIN:VEVENT
UID:day
SUMMARY:Holiday
DTSTART;VALUE=DATE:20260302
END:VEVENT
BEGIN:VEVENT
UID:later
SUMMARY:Review
DTSTART:20260304T140000Z
END:VEVENT
END:VCALENDAR";

fn at(s: &str) -> i64 {
    s.parse::<Timestamp>().unwrap().as_millisecond()
}

fn answered(id: &str, text: &str, now: i64) -> Feed {
    let events = read(text.as_bytes()).unwrap();
    let upcoming = ical::occurrences(&events, now, now + WINDOW, LocalZone::Pinned("UTC")).list;
    Feed {
        id: id.into(),
        events: Some(events),
        upcoming,
        due: Some(Instant::now()),
        ..Feed::default()
    }
}

fn value<'a>(readings: &'a [Reading], name: &str) -> &'a Value {
    &readings.iter().find(|r| r.name == name).unwrap().value
}

#[test]
fn an_answer_becomes_the_values_of_the_next_fortnight() {
    let now = at("2026-03-02T08:30:00Z");
    let feeds = [answered("work", ICS, now)];
    let out = readings(&feeds, 60., now, UTC);
    let rows = value(&out, "calendar.events").as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["title"], "Holiday");
    assert_eq!(rows[0]["state"], "on");
    assert_eq!(
        (&rows[0]["allday"], &rows[1]["allday"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(
        rows[1]["id"],
        format!("work:one|{}", at("2026-03-02T09:00:00Z"))
    );
    // The next one is not the all-day one, and it is half an hour off of an hour that counts as near.
    assert_eq!(value(&out, "calendar.next"), "Standup");
    assert_eq!(value(&out, "calendar.next.at"), at("2026-03-02T09:00:00Z"));
    assert_eq!(value(&out, "calendar.next.near"), 50.0);
    // A minute later is worked out from the same events: what has begun is under way, and what has ended is gone.
    let later = at("2026-03-02T09:31:00Z");
    let feeds = [answered("work", ICS, later)];
    let out = readings(&feeds, 60., later, UTC);
    assert_eq!(value(&out, "calendar.next"), "Review");
    assert_eq!(value(&out, "calendar.events").as_array().unwrap().len(), 2);
}

#[test]
fn what_began_before_today_stands_under_today_until_its_last_day() {
    let ics = "BEGIN:VCALENDAR
BEGIN:VEVENT
UID:trip
DTSTART;VALUE=DATE:20260301
DTEND;VALUE=DATE:20260305
END:VEVENT
BEGIN:VEVENT
UID:night
DTSTART:20260302T220000Z
DTEND:20260303T010000Z
END:VEVENT
END:VCALENDAR";
    let days = |now: &str| {
        let now = at(now);
        let out = readings(&[answered("a", ics, now)], 15., now, UTC);
        let rows = value(&out, "calendar.events").as_array().unwrap().clone();
        let days = rows.iter().map(|r| (r["day"].as_i64(), r["last"].as_i64()));
        days.collect::<Vec<_>>()
    };
    let day = |n: u8| Some(at(&format!("2026-03-0{n}T00:00:00Z")));
    let began = days("2026-03-02T23:00:00Z");
    assert_eq!(began, [(day(2), day(4)), (day(2), None)]);
    // After midnight the one over the night still stands under the evening it began.
    let night = days("2026-03-03T00:30:00Z");
    assert_eq!(night, [(day(2), None), (day(3), day(4))]);
    // On the last day there is nothing more to say.
    assert_eq!(days("2026-03-04T09:00:00Z"), [(day(4), None)]);
}

#[test]
fn a_day_ends_where_the_next_begins_and_an_hour_that_comes_twice_is_the_first() {
    let start = |line: &str, local| {
        let ics =
            format!("BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:a\n{line}\nEND:VEVENT\nEND:VCALENDAR");
        let events = read(ics.as_bytes()).unwrap();
        let (from, to) = (at("2026-01-01T00:00:00Z"), at("2026-12-31T00:00:00Z"));
        let all = ical::occurrences(&events, from, to, local).list;
        assert_eq!(all.len(), 1, "{line}");
        (all[0].start, all[0].end)
    };
    let oslo = LocalZone::Pinned("Europe/Oslo");
    // The day after the last one, the same day (which some write for one day), and none at all.
    for end in [
        "DTEND;VALUE=DATE:20260303",
        "DTEND;VALUE=DATE:20260302",
        "X-NONE:1",
    ] {
        let day = start(&format!("DTSTART;VALUE=DATE:20260302\n{end}"), oslo);
        assert_eq!(
            day,
            (at("2026-03-01T23:00:00Z"), at("2026-03-02T23:00:00Z")),
            "{end}"
        );
    }
    // The clock goes back at three and at two o'clock, and on at two.
    for (zone, wall, first) in [
        ("Europe/Oslo", "20261025T023000", "2026-10-25T00:30:00Z"),
        (
            "America/New_York",
            "20261101T013000",
            "2026-11-01T05:30:00Z",
        ),
        ("Europe/Oslo", "20260329T023000", "2026-03-29T01:30:00Z"),
        ("Europe/Oslo", "20261025T033000", "2026-10-25T02:30:00Z"),
    ] {
        let named = start(&format!("DTSTART;TZID={zone}:{wall}"), UTC);
        assert_eq!(named.0, at(first), "{zone} {wall}");
        let own = start(&format!("DTSTART:{wall}"), LocalZone::Pinned(zone));
        assert_eq!(own.0, at(first), "{zone} {wall}, the PC's own");
    }
}

#[test]
fn a_calendar_that_never_answered_is_null_and_not_an_empty_list() {
    let now = at("2026-03-02T08:30:00Z");
    let silent = Feed {
        id: "silent".into(),
        failed: true,
        due: Some(Instant::now()),
        ..Feed::default()
    };
    let out = readings(std::slice::from_ref(&silent), 15., now, UTC);
    assert!(value(&out, "calendar.events").is_null());
    assert!(value(&out, "calendar.next").is_null());
    // With one that has answered, the list is that one's, whatever the other did.
    let out = readings(
        &[
            silent,
            answered("work", "BEGIN:VCALENDAR\nEND:VCALENDAR", now),
        ],
        15.,
        now,
        UTC,
    );
    assert_eq!(value(&out, "calendar.events"), &json!([]));
}

#[test]
fn the_state_says_what_could_not_be_done() {
    let now = at("2026-03-02T08:30:00Z");
    let odd = "BEGIN:VCALENDAR
BEGIN:VEVENT
UID:a
DTSTART;TZID=Nowhere Standard Time:20260302T090000
RRULE:FREQ=YEARLY;BYWEEKNO=20
END:VEVENT
END:VCALENDAR";
    let State::Ok { note: Some(note) } = state_of(&[answered("a", odd, now)]) else {
        panic!("ok, with a note")
    };
    assert!(
        note.contains("time zone") && note.contains("first event"),
        "{note}"
    );
    assert!(matches!(
        state_of(&[answered("a", ICS, now)]),
        State::Ok { note: None }
    ));
    let failed = Feed {
        failed: true,
        due: Some(Instant::now()),
        ..Feed::default()
    };
    assert!(matches!(state_of(&[failed]), State::Stopped { .. }));
}

#[tokio::test]
async fn an_address_on_this_pc_is_never_asked_and_the_calendar_says_it_has_not_answered() {
    let recorder = Arc::new(Recorder::new());
    recorder.set_connections(
        "calendar",
        vec![Connection::new("home", "Home").with_address("http://127.0.0.1:9/secret/key.ics")],
    );
    let running = start(Arc::new(Calendar), recorder.clone());
    tokio::time::timeout(Duration::from_secs(10), async {
        while !matches!(recorder.states().last(), Some((_, State::Stopped { .. }))) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(recorder.values()["calendar.events"].is_null());
    running.stop().await;
    let shown = format!("{:?}{:?}", recorder.states(), recorder.log());
    assert!(!shown.contains("secret"), "{shown}");
}
