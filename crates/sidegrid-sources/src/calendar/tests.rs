use super::*;
use crate::{Recorder, start};
use ical::LocalZone;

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
    let out = readings(&feeds, 60., now);
    let rows = value(&out, "calendar.events").as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["title"], "Holiday");
    assert_eq!(rows[0]["state"], "on");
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
    let out = readings(&feeds, 60., later);
    assert_eq!(value(&out, "calendar.next"), "Review");
    assert_eq!(value(&out, "calendar.events").as_array().unwrap().len(), 2);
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
    let out = readings(std::slice::from_ref(&silent), 15., now);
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
        note.contains("time zone") && note.contains("first time"),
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
