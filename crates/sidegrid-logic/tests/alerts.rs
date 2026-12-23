//! Alerts: tables of steps, each with the clock of its own (seconds, in the tests).
use serde_json::{Value, json};
use sidegrid_logic::Values;
use sidegrid_logic::alerts::{Clock, Event, Highlight, Machine, Notice, Out};
use std::collections::BTreeMap;

const S: u64 = 1000;

#[derive(Default)]
struct World {
    values: BTreeMap<String, Value>,
}

impl World {
    fn set(&mut self, name: &str, value: Value) {
        self.values.insert(name.to_string(), value);
    }
}

impl Values for World {
    fn get(&self, name: &str) -> Option<&Value> {
        self.values.get(name)
    }

    fn unit(&self, name: &str) -> Option<&str> {
        name.starts_with("cpu.temp").then_some("°C")
    }
}

fn file(alerts: Value) -> Value {
    json!({ "format": 1, "look": { "seconds": 0 }, "alerts": alerts })
}

fn machine(file: Value) -> Machine {
    Machine::new(serde_json::from_value(file).unwrap())
}

fn hot() -> Value {
    json!({
        "id": "pc-hot", "title": "The processor is hot", "severity": "danger",
        "when": { "value": "cpu.temp", "above": 90 }, "for": 10, "again": 300,
        "text": "Over 90 for a while: {alert.value:0}."
    })
}

/// What happened, as short words.
fn said(out: &Out) -> Vec<String> {
    out.events
        .iter()
        .map(|event| match event {
            Event::Began(shown) => format!("began:{}", shown.alert),
            Event::Changed(shown) => format!("changed:{}", shown.alert),
            Event::Ended { alert, why, .. } => format!(
                "ended:{alert}:{}",
                serde_json::to_value(why).unwrap().as_str().unwrap()
            ),
            Event::Seen { alert, .. } => format!("seen:{alert}"),
        })
        .collect()
}

fn utc(now: u64) -> Clock {
    Clock::new(now, 12 * 60)
}

fn look(machine: &mut Machine, world: &World, second: u64) -> Vec<String> {
    said(&machine.look(utc(second * S), world))
}

fn id_of(out: &Out) -> String {
    match &out.events[0] {
        Event::Began(shown) => shown.id.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_level_alert_begins_after_its_seconds_and_ends_when_it_stops_holding() {
    let mut m = machine(file(json!([hot()])));
    let mut world = World::default();
    let steps: [(u64, Option<i32>, &[&str]); 6] = [
        (0, Some(95), &[]),
        (9, Some(95), &[]),
        (10, Some(95), &["began:pc-hot"]),
        (20, Some(99), &[]),
        (21, Some(50), &["ended:pc-hot:over"]),
        (22, None, &[]),
    ];
    for (second, temp, want) in steps {
        world.set("cpu.temp", temp.map_or(Value::Null, Value::from));
        assert_eq!(look(&mut m, &world, second), want, "at {second} s");
    }
    assert_eq!(m.showing().len(), 0);
}

#[test]
fn a_hold_that_is_broken_starts_again() {
    let mut m = machine(file(json!([hot()])));
    let mut world = World::default();
    for (second, temp, want) in [(0, 95, 0), (5, 50, 0), (6, 95, 0), (15, 95, 0), (16, 95, 1)] {
        world.set("cpu.temp", json!(temp));
        assert_eq!(look(&mut m, &world, second).len(), want, "at {second} s");
    }
}

#[test]
fn the_text_is_a_template_with_the_values_it_names_and_their_units() {
    let mut m = machine(file(json!([hot()])));
    let mut world = World::default();
    world.set("cpu.temp", json!(95.5));
    m.look(utc(0), &world);
    let out = m.look(utc(10 * S), &world);
    let Event::Began(shown) = &out.events[0] else {
        panic!()
    };
    assert_eq!(shown.text.template, "Over 90 for a while: {cpu.temp:0}.");
    assert_eq!(shown.text.values.len(), 1);
    assert_eq!(shown.text.values[0].name, "cpu.temp");
    assert_eq!(shown.text.values[0].value, Some(json!(95.5)));
    assert_eq!(shown.text.values[0].unit.as_deref(), Some("°C"));
    // the history keeps it as it was then
    assert_eq!(m.history()[0].text, shown.text);
    assert_eq!(shown.severity.to_string(), "danger");
}

#[test]
fn the_title_says_it_when_there_is_no_text_and_other_braces_are_values() {
    let alerts = json!([
        { "id": "a", "title": "Plain {x}", "severity": "info", "when": "go", "look": { "seconds": 0 } },
        { "id": "b", "title": "Hot", "severity": "info", "when": "go", "look": { "seconds": 0 },
          "text": "{alert.title}: {cpu.temp} of {cpu.temp:1} and {nobody.knows}" },
    ]);
    let mut m = machine(file(alerts));
    let mut world = World::default();
    world.set("go", json!(true));
    world.set("cpu.temp", json!(40));
    let out = m.look(utc(0), &world);
    let texts: Vec<_> = out
        .events
        .iter()
        .map(|e| {
            if let Event::Began(s) = e {
                s.text.clone()
            } else {
                panic!()
            }
        })
        .collect();
    assert_eq!(texts[0].template, "Plain {x}");
    assert_eq!(
        texts[1].template,
        "Hot: {cpu.temp} of {cpu.temp:1} and {nobody.knows}"
    );
    let names: Vec<_> = texts[1]
        .values
        .iter()
        .map(|v| (v.name.as_str(), v.value.is_some()))
        .collect();
    assert_eq!(names, [("cpu.temp", true), ("nobody.knows", false)]);
}

#[test]
fn what_was_true_when_the_server_started_does_come() {
    let mut m = machine(file(
        json!([{ "id": "up", "title": "Up", "severity": "info", "when": "game.running" }]),
    ));
    let mut world = World::default();
    world.set("game.running", json!(true));
    assert_eq!(look(&mut m, &world, 0), ["began:up"]);
}

#[test]
fn until_keeps_an_alert_from_going_on_and_off_round_a_limit() {
    let alert = json!({
        "id": "hot", "title": "Hot", "severity": "warning", "look": { "seconds": 0 },
        "when": { "value": "t", "above": 90 }, "until": { "value": "t", "below": 80 }
    });
    let mut m = machine(file(json!([alert])));
    let mut world = World::default();
    let steps: [(u64, i32, &[&str]); 6] = [
        (0, 91, &["began:hot"]),
        (1, 89, &[]),
        (2, 91, &[]),
        (3, 85, &[]),
        (4, 79, &["ended:hot:over"]),
        (5, 91, &["began:hot"]), // no `for`: it begins at once
    ];
    for (second, t, want) in steps {
        world.set("t", json!(t));
        assert_eq!(look(&mut m, &world, second), want, "at {second} s");
    }
    assert_eq!(look(&mut m, &world, 6), Vec::<String>::new());
}

#[test]
fn it_comes_back_only_after_again_seconds() {
    let mut m = machine(file(json!([hot()])));
    let mut world = World::default();
    let steps: [(u64, i32, &[&str]); 7] = [
        (0, 95, &[]),
        (10, 95, &["began:pc-hot"]),
        (11, 50, &["ended:pc-hot:over"]),
        (12, 95, &[]),
        (22, 95, &[]), // held for 10 s, but it ended at 11 and may come after 311
        (310, 95, &[]),
        (311, 95, &["began:pc-hot"]),
    ];
    for (second, t, want) in steps {
        world.set("cpu.temp", json!(t));
        let out = m.look(utc(second * S), &world);
        assert_eq!(said(&out), want, "at {second} s");
        if second == 22 {
            assert_eq!(out.next, Some(311 * S));
        }
    }
}

#[test]
fn one_that_was_seen_stays_quiet_until_it_was_over_once() {
    let alert = json!({ "id": "a", "title": "A", "severity": "info", "when": "x", "look": { "seconds": 0 } });
    let mut m = machine(file(json!([alert])));
    let mut world = World::default();
    world.set("x", json!(true));
    let out = m.look(utc(0), &world);
    let id = id_of(&out);
    assert_eq!(said(&m.seen(S, &id)), ["seen:a"]);
    assert_eq!(m.showing().len(), 0);
    assert_eq!(m.history()[0].seen, Some(S));
    assert_eq!(look(&mut m, &world, 2), Vec::<String>::new());
    assert_eq!(look(&mut m, &world, 100), Vec::<String>::new());
    world.set("x", json!(false));
    assert_eq!(look(&mut m, &world, 101), Vec::<String>::new());
    world.set("x", json!(true));
    assert_eq!(look(&mut m, &world, 102), ["began:a"]);
    // seen is nothing when it is not there
    assert!(m.seen(103 * S, "nobody-1").events.is_empty());
}

#[test]
fn after_its_seconds_a_level_alert_stays_in_the_list_until_it_is_over() {
    let alert = json!({ "id": "a", "title": "A", "severity": "info", "when": "x", "highlight": "auto", "look": { "seconds": 8 } });
    let mut m = machine(file(json!([alert])));
    let mut world = World::default();
    world.set("x", json!(true));
    let out = m.look(utc(0), &world);
    // the seconds are the stage's: the machine has nothing to ask again for
    assert_eq!(out.next, None);
    assert_eq!(look(&mut m, &world, 8), Vec::<String>::new());
    assert_eq!(look(&mut m, &world, 600), Vec::<String>::new());
    assert_eq!(m.showing().len(), 1);
    assert_eq!(m.showing()[0].highlight, Highlight::Auto(vec!["x".into()]));
    world.set("x", json!(false));
    assert_eq!(look(&mut m, &world, 601), ["ended:a:over"]);
    world.set("x", json!(true));
    assert_eq!(look(&mut m, &world, 602), ["began:a"]);
}

#[test]
fn the_usual_look_is_filled_in_and_an_alert_may_differ() {
    let file = json!({
        "format": 1,
        "look": { "style": "card", "seconds": 12, "behind": "dim" },
        "alerts": [
            { "id": "a", "title": "A", "severity": "info", "when": "x", "highlight": "auto", "go": { "page": "pc", "back": true } },
            { "id": "b", "title": "B", "severity": "info", "when": "x", "look": { "style": "full", "at": "br" },
              "highlight": ["cpu-card"], "screens": ["mine/desk"] },
        ]
    });
    let mut m = machine(file);
    let mut world = World::default();
    world.set("x", json!(1));
    let out = m.look(utc(0), &world);
    let [Event::Began(a), Event::Began(b)] = &out.events[..] else {
        panic!()
    };
    let look = |s: &sidegrid_logic::alerts::Shown| {
        (
            s.look.style.clone(),
            s.look.at.clone(),
            s.look.behind.clone(),
            s.look.size.clone(),
            s.look.seconds,
        )
    };
    assert_eq!(
        look(a),
        ("card".into(), "t".into(), "dim".into(), "M".into(), 12.0)
    );
    assert_eq!(
        look(b),
        ("full".into(), "br".into(), "dim".into(), "M".into(), 12.0)
    );
    assert_eq!(a.highlight, Highlight::Auto(vec!["x".into()]));
    assert_eq!(b.highlight, Highlight::Cards(vec!["cpu-card".into()]));
    assert_eq!(
        a.go.as_ref().map(|go| (go.page.as_str(), go.back)),
        Some(("pc", true))
    );
    assert_eq!(b.screens, ["mine/desk"]);
    // a level alert has no end of its own but being over, or seen
    assert_eq!(a.expires, None);
}

#[test]
fn a_one_off_shows_when_the_value_changes_never_the_first_time_it_is_seen() {
    let alert = json!({
        "id": "song", "title": "A new song", "severity": "info", "when": { "value": "media.title", "changes": true },
        "look": { "seconds": 5 }, "again": 20
    });
    let mut m = machine(file(json!([alert])));
    let mut world = World::default();
    let steps: [(u64, Option<&str>, &[&str]); 10] = [
        (0, Some("one"), &[]), // the first time it is seen
        (1, Some("two"), &["began:song"]),
        (2, Some("two"), &[]),
        (3, Some("three"), &[]), // showing, and it has to wait to come again
        (6, Some("three"), &[]),
        (7, None, &[]),
        (8, Some("four"), &[]), // coming back from not known is no change
        // 60 s after its 5 seconds it leaves the list, with nobody having seen it
        (66, Some("four"), &["ended:song:expired"]),
        (67, Some("five"), &[]), // and has to wait 20 s to come again
        (86, Some("six"), &["began:song"]),
    ];
    for (second, title, want) in steps {
        world.set("media.title", title.map_or(Value::Null, Value::from));
        assert_eq!(look(&mut m, &world, second), want, "at {second} s");
    }
}

#[test]
fn a_one_off_that_comes_while_the_same_one_shows_takes_its_place() {
    let alert = json!({ "id": "n", "title": "N", "severity": "info", "when": { "value": "v", "changes": true } });
    let mut m = machine(file(json!([alert])));
    let mut world = World::default();
    for (second, v, want) in [(0, 1, 0), (1, 2, 1), (2, 3, 2)] {
        world.set("v", json!(v));
        assert_eq!(look(&mut m, &world, second).len(), want, "at {second} s");
    }
    assert_eq!(m.showing().len(), 1);
}

#[test]
fn a_test_fires_once_marked_as_a_test_whatever_it_holds_and_replaces_the_test_before() {
    let mut off = hot();
    off["off"] = json!(true);
    let mut m = machine(file(json!([off])));
    let mut world = World::default();
    world.set("cpu.temp", json!(20));
    let out = m.test(utc(0), "pc-hot", &world);
    let Event::Began(shown) = &out.events[0] else {
        panic!()
    };
    assert!(shown.test && m.history()[0].test);
    assert_eq!(
        said(&m.test(utc(S), "pc-hot", &world)),
        ["ended:pc-hot:replaced", "began:pc-hot"]
    );
    assert!(m.test(utc(S), "nobody", &world).events.is_empty());
    // a test does not make the real one wait, or end
    assert_eq!(m.showing().len(), 1);
    assert_eq!(look(&mut m, &world, 2), Vec::<String>::new());
}

fn quiet_file() -> Value {
    json!({
        "format": 1, "look": { "seconds": 0 }, "quiet": { "from": "22:00", "to": "07:00" },
        "alerts": [
            { "id": "i", "title": "I", "severity": "info", "when": "x" },
            { "id": "d", "title": "D", "severity": "danger", "when": "x" },
        ]
    })
}

fn clock(hour: u32, minute: u32) -> Clock {
    Clock::new(u64::from(hour * 60 + minute) * 60_000, hour * 60 + minute)
}

#[test]
fn in_quiet_hours_only_the_serious_ones_show_and_the_others_go_in_the_history() {
    let mut m = machine(quiet_file());
    let mut world = World::default();
    world.set("x", json!(true));
    // after midnight, in the window that began the evening before
    let out = m.look(clock(2, 30), &world);
    assert_eq!(said(&out), ["began:d"]);
    let rows: Vec<_> = m
        .history()
        .iter()
        .map(|row| (row.alert.as_str(), row.quiet))
        .collect();
    assert_eq!(rows, [("d", false), ("i", true)]);
}

#[test]
fn quiet_hours_follow_the_local_time_of_day_also_across_the_clock_change() {
    // (hour, minute, how many of the two show)
    let steps: [(u32, u32, usize); 4] = [(21, 59, 2), (22, 0, 1), (6, 59, 1), (7, 0, 2)];
    for (hour, minute, shown) in steps {
        let mut m = machine(quiet_file());
        let mut world = World::default();
        world.set("x", json!(true));
        let out = m.look(clock(hour, minute), &world);
        assert_eq!(out.events.len(), shown, "at {hour}:{minute}");
    }
    // The steady clock goes on, and the local time of day jumps when the clock is put forward an hour.
    let mut m = machine(quiet_file());
    let mut world = World::default();
    world.set("x", json!(false));
    m.look(Clock::new(1000, 21 * 60 + 59), &world);
    world.set("x", json!(true));
    let out = m.look(Clock::new(2000, 22 * 60 + 59), &world);
    assert_eq!(said(&out), ["began:d"]);
}

#[test]
fn a_quiet_alert_does_not_begin_again_every_look_and_a_test_ignores_quiet_hours() {
    let mut m = machine(quiet_file());
    let mut world = World::default();
    world.set("x", json!(true));
    m.look(clock(23, 0), &world);
    assert!(m.look(clock(23, 1), &world).events.is_empty());
    assert_eq!(m.history().len(), 2);
    let out = m.test(clock(23, 2), "i", &world);
    assert_eq!(said(&out), ["began:i"]);
}

#[test]
fn muted_for_a_time_what_began_and_still_holds_comes_when_it_is_over() {
    let alert = |id: &str| json!({ "id": id, "title": id, "severity": "danger", "when": { "value": id, "is": true } });
    let mut m = machine(file(json!([alert("a"), alert("b")])));
    let mut world = World::default();
    world.set("a", json!(true));
    assert_eq!(look(&mut m, &world, 0), ["began:a"]);
    let out = m.mute(S, Some(60 * S));
    assert_eq!(said(&out), ["ended:a:quiet"]);
    assert_eq!(out.next, Some(60 * S));
    assert!(m.history()[0].quiet && m.history()[0].ended.is_none());
    world.set("b", json!(true));
    assert_eq!(look(&mut m, &world, 2), Vec::<String>::new());
    assert!(m.history()[0].quiet && m.history()[0].alert == "b");
    assert!(m.showing().is_empty());
    // the mute is over: both still hold, and both come
    assert_eq!(look(&mut m, &world, 61), ["began:a", "began:b"]);
    assert_eq!(m.showing().len(), 2);
}

#[test]
fn what_came_and_went_while_muted_is_in_the_history_only() {
    let alert = json!({ "id": "a", "title": "A", "severity": "danger", "when": "x" });
    let one_off = json!({ "id": "o", "title": "O", "severity": "danger", "when": { "value": "v", "changes": true } });
    let mut m = machine(file(json!([alert, one_off])));
    let mut world = World::default();
    world.set("v", json!(1));
    m.look(utc(0), &world);
    m.mute(S, Some(100 * S));
    world.set("x", json!(true));
    world.set("v", json!(2));
    assert!(look(&mut m, &world, 2).is_empty());
    world.set("x", json!(false));
    assert!(look(&mut m, &world, 3).is_empty());
    assert_eq!(look(&mut m, &world, 101), Vec::<String>::new());
    assert!(m.showing().is_empty());
    let rows: Vec<_> = m
        .history()
        .iter()
        .map(|r| (r.alert.as_str(), r.quiet, r.ended.is_some()))
        .collect();
    assert_eq!(rows, [("o", true, true), ("a", true, true)]);
}

#[test]
fn what_began_in_quiet_hours_and_still_holds_when_they_end_is_shown_then() {
    let mut m = machine(quiet_file());
    let mut world = World::default();
    world.set("x", json!(true));
    // 06:00 to 07:00: the info alert is hidden; 'd' is danger and shows
    let out = m.look(Clock::new(0, 6 * 60), &world);
    assert_eq!(said(&out), ["began:d"]);
    assert_eq!(out.next, Some(60 * 60_000));
    assert!(look_at(&mut m, &world, 30 * 60_000, 6 * 60 + 30).is_empty());
    assert_eq!(look_at(&mut m, &world, 60 * 60_000, 7 * 60), ["began:i"]);
    assert_eq!(m.showing().len(), 2);
    // The first reading after quiet hours can also be the one that clears it.
    let mut boundary = machine(quiet_file());
    boundary.look(clock(6, 59), &world);
    world.set("x", json!(false));
    assert_eq!(said(&boundary.look(clock(7, 0), &world)), ["ended:d:over"]);
    world.set("x", json!(true));
    // the hours begin again with one that is hidden and over before they end: nothing comes
    let mut m = machine(quiet_file());
    m.look(Clock::new(0, 6 * 60), &world);
    world.set("x", json!(false));
    m.look(Clock::new(1000, 6 * 60 + 10), &world);
    assert!(look_at(&mut m, &world, 60 * 60_000, 7 * 60).is_empty());
}

fn look_at(m: &mut Machine, world: &World, now: u64, minute: u32) -> Vec<String> {
    said(&m.look(Clock::new(now, minute), world))
}

#[test]
fn a_notification_shows_when_the_filter_lets_it_through() {
    let alert = json!({
        "id": "mail", "title": "Mail", "severity": "info", "look": { "seconds": 6 },
        "notice": { "apps": ["Outlook", "Teams"], "without": ["teams"], "has": "Invoice" },
        "text": "{notice.app}: {notice.title} {notice.text}"
    });
    let mut m = machine(file(json!([alert])));
    let world = World::default();
    let note = |app: &str, title: &str, text: &str| Notice {
        app: app.into(),
        title: title.into(),
        text: text.into(),
    };
    let go = |m: &mut Machine, n: Notice| said(&m.notice(utc(0), &n, &world));
    assert_eq!(
        go(&mut m, note("Slack", "Invoice", "")),
        Vec::<String>::new()
    );
    assert_eq!(
        go(&mut m, note("Teams", "Invoice", "")),
        Vec::<String>::new()
    );
    assert_eq!(
        go(&mut m, note("outlook", "Hello", "no")),
        Vec::<String>::new()
    );
    let out = m.notice(
        utc(S),
        &note("outlook", "Hello", "your {invoice} is due"),
        &world,
    );
    let Event::Began(shown) = &out.events[0] else {
        panic!()
    };
    // somebody else's braces never become values
    assert_eq!(shown.text.template, "outlook: Hello your (invoice) is due");
    assert!(shown.text.values.is_empty());
    // a look doesn't end it: only off, the file, or its time does, 60 s after its 6 seconds
    assert_eq!(look(&mut m, &world, 7), Vec::<String>::new());
    assert_eq!(m.showing().len(), 1);
    assert_eq!(look(&mut m, &world, 66), Vec::<String>::new());
    assert_eq!(look(&mut m, &world, 67), ["ended:mail:expired"]);
}

#[test]
fn a_test_of_a_notification_alert_uses_a_notification_of_its_own() {
    let alert = json!({ "id": "mail", "title": "Mail", "severity": "info", "notice": {}, "text": "{notice.app}|{notice.title}" });
    let mut m = machine(file(json!([alert])));
    let out = m.test(utc(0), "mail", &World::default());
    let Event::Began(shown) = &out.events[0] else {
        panic!()
    };
    assert_eq!(shown.text.template, "Test|Test notification");
}

#[test]
fn an_alert_that_is_switched_off_or_gone_ends_and_one_that_differs_says_so() {
    let alert = |look: Value| json!({ "id": "a", "title": "A", "severity": "info", "when": "x", "look": look });
    let mut m = machine(file(
        json!([alert(json!({ "seconds": 0 })), { "id": "b", "title": "B", "severity": "info", "when": "x" }]),
    ));
    let mut world = World::default();
    world.set("x", json!(1));
    assert_eq!(look(&mut m, &world, 0), ["began:a", "began:b"]);
    let out = m.set(
        serde_json::from_value(file(json!([alert(json!({ "seconds": 0, "style": "banner" })), { "id": "c", "title": "C", "severity": "info", "when": "x" }]))).unwrap(),
        utc(S),
        &world,
    );
    assert_eq!(said(&out), ["changed:a", "ended:b:removed"]);
    assert_eq!(look(&mut m, &world, 2), ["began:c"]);
    let mut off = file(json!([alert(json!({ "seconds": 0 }))]));
    off["off"] = json!(true);
    assert_eq!(
        said(&m.set(serde_json::from_value(off).unwrap(), utc(3 * S), &world)),
        ["ended:a:off", "ended:c:removed"].map(String::from)
    );
    assert_eq!(look(&mut m, &world, 4), Vec::<String>::new());
}

#[test]
fn a_changed_condition_has_to_hold_again() {
    let mut m = machine(file(json!([hot()])));
    let mut world = World::default();
    world.set("cpu.temp", json!(95));
    m.look(utc(0), &world);
    let mut changed = hot();
    changed["when"] = json!({ "value": "cpu.temp", "above": 80 });
    m.set(
        serde_json::from_value(file(json!([changed]))).unwrap(),
        utc(8 * S),
        &world,
    );
    // it had held since 0, but the condition is another now: its 10 s start again
    assert!(look(&mut m, &world, 10).is_empty());
    assert!(look(&mut m, &world, 19).is_empty());
    assert_eq!(look(&mut m, &world, 20), ["began:pc-hot"]);
    // A replacement condition also has to hold when the prior alert was open.
    let out = m.set(
        serde_json::from_value(file(json!([hot()]))).unwrap(),
        utc(21 * S),
        &world,
    );
    assert_eq!(said(&out), ["ended:pc-hot:replaced"]);
    assert_eq!(m.look(utc(21 * S), &world).next, Some(31 * S));
    assert_eq!(look(&mut m, &world, 31), ["began:pc-hot"]);
}

#[test]
fn the_history_keeps_the_last_200_newest_first() {
    let alert = json!({ "id": "a", "title": "A", "severity": "info", "when": { "value": "v", "changes": true } });
    let mut m = machine(file(json!([alert])));
    let mut world = World::default();
    for i in 0..230 {
        world.set("v", json!(i));
        m.look(utc(i * S), &world);
    }
    assert_eq!(m.history().len(), 200);
    assert!(m.history()[0].started > m.history()[199].started);
    assert_eq!(m.history()[0].ended, None);
    assert_eq!(m.history()[1].ended, Some(229 * S));
    // Trying one out pushes none of them out.
    let real = m.history().to_vec();
    for i in 230..500 {
        m.test(utc(i * S), "a", &world);
    }
    let (tests, kept): (Vec<_>, Vec<_>) = m.history().iter().cloned().partition(|row| row.test);
    assert_eq!((tests.len(), tests[0].started), (10, 499 * S));
    assert!(
        real.iter()
            .map(|row| &row.id)
            .eq(kept.iter().map(|row| &row.id))
    );
}

#[test]
fn it_names_what_it_reads_and_ends_nothing_for_a_missing_value() {
    let alert = json!({
        "id": "m", "title": "M", "severity": "warning", "look": { "seconds": 0 },
        "when": { "value": "src.value", "missing": true }, "until": "src.value"
    });
    let mut m = machine(file(json!([alert, hot()])));
    assert_eq!(m.names(), ["src.value", "cpu.temp"]);
    let mut world = World::default();
    assert_eq!(look(&mut m, &world, 0), ["began:m"]);
    world.set("src.value", json!(3));
    assert_eq!(look(&mut m, &world, 1), ["ended:m:over"]);
}

#[test]
fn no_alert_begins_while_its_until_holds() {
    let alert = json!({
        "id": "hot", "title": "Hot", "severity": "warning",
        "when": { "value": "t", "above": 90 }, "until": { "value": "t", "above": 50 }
    });
    let mut m = machine(file(json!([alert])));
    let mut world = World::default();
    // it is over by `until` from the start: nothing begins, however long it holds
    world.set("t", json!(95));
    assert!(look(&mut m, &world, 0).is_empty());
    assert!(look(&mut m, &world, 100).is_empty());
    // `until` stops holding, `when` too, then `when` alone comes back: it begins
    world.set("t", json!(20));
    look(&mut m, &world, 101);
    world.set("t", json!(95));
    assert!(look(&mut m, &world, 102).is_empty());
    assert!(m.history().is_empty());
}

#[test]
fn a_one_off_and_a_notice_leave_the_list_60_seconds_after_their_seconds_with_no_display_on() {
    let alerts = json!([
        { "id": "song", "title": "S", "severity": "info", "when": { "value": "v", "changes": true }, "look": { "seconds": 4 } },
        { "id": "mail", "title": "M", "severity": "info", "notice": {}, "look": { "seconds": 4 } },
        { "id": "wait", "title": "W", "severity": "info", "notice": {}, "look": { "seconds": 0 } },
    ]);
    let mut m = machine(file(alerts));
    let mut world = World::default();
    world.set("v", json!(1));
    m.look(utc(0), &world);
    world.set("v", json!(2));
    assert_eq!(look(&mut m, &world, 10), ["began:song"]);
    let note = Notice {
        app: "A".into(),
        title: "T".into(),
        text: "".into(),
    };
    let out = m.notice(utc(10 * S), &note, &world);
    assert_eq!(said(&out), ["began:mail", "began:wait"]);
    assert_eq!(out.next, Some(74 * S));
    assert_eq!(look(&mut m, &world, 73), Vec::<String>::new());
    assert_eq!(
        look(&mut m, &world, 74),
        ["ended:song:expired", "ended:mail:expired"]
    );
    // one that waits to be seen stays until it is
    assert_eq!(m.showing().len(), 1);
    assert_eq!(look(&mut m, &world, 10_000), Vec::<String>::new());
}

#[test]
fn a_value_that_is_not_known_any_more_in_the_middle_is_waited_for_60_seconds() {
    let alert = json!({ "id": "hot", "title": "Hot", "severity": "warning", "when": { "value": "t", "above": 90 } });
    let mut m = machine(file(json!([alert])));
    let mut world = World::default();
    world.set("t", json!(95));
    assert_eq!(look(&mut m, &world, 0), ["began:hot"]);
    // gone for a while, then back: nothing happens
    world.set("t", Value::Null);
    let out = m.look(utc(10 * S), &world);
    assert!(out.events.is_empty());
    assert_eq!(out.next, Some(70 * S));
    assert!(look(&mut m, &world, 69).is_empty());
    world.set("t", json!(96));
    assert!(look(&mut m, &world, 69).is_empty());
    assert_eq!(m.showing().len(), 1);
    // gone again, and the 60 s start again from here
    world.set("t", Value::Null);
    assert!(look(&mut m, &world, 100).is_empty());
    assert!(look(&mut m, &world, 159).is_empty());
    assert_eq!(look(&mut m, &world, 160), ["ended:hot:unknown"]);
    assert_eq!(
        m.history()[0].why,
        Some(sidegrid_logic::alerts::End::Unknown)
    );
    // known and low is over at once, not waited for
    world.set("t", json!(95));
    assert_eq!(look(&mut m, &world, 161), ["began:hot"]);
    world.set("t", json!(10));
    assert_eq!(look(&mut m, &world, 162), ["ended:hot:over"]);
}

#[test]
fn with_until_a_value_that_is_not_known_changes_nothing() {
    let alert = json!({
        "id": "hot", "title": "Hot", "severity": "warning",
        "when": { "value": "t", "above": 90 }, "until": { "value": "t", "below": 80 }
    });
    let mut m = machine(file(json!([alert])));
    let mut world = World::default();
    world.set("t", json!(95));
    look(&mut m, &world, 0);
    world.set("t", Value::Null);
    assert!(look(&mut m, &world, 1000).is_empty());
    assert_eq!(m.showing().len(), 1);
}

#[test]
fn an_open_alert_that_is_edited_gets_its_new_text_and_seconds_and_what_is_off_ends_at_once() {
    let alert = |text: &str, seconds: u32| {
        json!({
            "id": "a", "title": "A", "severity": "info", "when": "x", "text": text, "look": { "seconds": seconds },
            "highlight": "auto"
        })
    };
    let mut m = machine(file(json!([alert("one {cpu.temp}", 8)])));
    let mut world = World::default();
    world.set("x", json!(true));
    world.set("cpu.temp", json!(40));
    m.look(utc(0), &world);
    world.set("cpu.temp", json!(50));
    // saved as it was: nothing differs, not even the values in its text
    let same = m.set(
        serde_json::from_value(file(json!([alert("one {cpu.temp}", 8)]))).unwrap(),
        utc(S),
        &world,
    );
    assert!(same.events.is_empty());
    let out = m.set(
        serde_json::from_value(file(json!([alert("two {cpu.temp}", 20)]))).unwrap(),
        utc(2 * S),
        &world,
    );
    assert_eq!(said(&out), ["changed:a"]);
    let shown = &m.showing()[0];
    assert_eq!(shown.text.template, "two {cpu.temp}");
    assert_eq!(shown.text.values[0].value, Some(json!(50)));
    assert_eq!(shown.look.seconds, 20.0);

    // a one-off gets the new seconds in its time in the list
    let one = |seconds: u32| json!({ "id": "o", "title": "O", "severity": "info", "when": { "value": "v", "changes": true }, "look": { "seconds": seconds } });
    let mut m = machine(file(json!([one(5)])));
    world.set("v", json!(1));
    m.look(utc(0), &world);
    world.set("v", json!(2));
    m.look(utc(S), &world);
    assert_eq!(m.showing()[0].expires, Some(66 * S));
    m.set(
        serde_json::from_value(file(json!([one(10)]))).unwrap(),
        utc(2 * S),
        &world,
    );
    assert_eq!(m.showing()[0].expires, Some(71 * S));
}

#[test]
fn a_quiet_alert_that_is_switched_off_ends_in_the_same_call() {
    let mut m = machine(quiet_file());
    let mut world = World::default();
    world.set("x", json!(true));
    m.look(clock(23, 0), &world);
    // 'i' is hidden, 'd' shows; switching both off ends the one that shows, and forgets the one that waits
    let mut off = quiet_file();
    off["alerts"][0]["off"] = json!(true);
    off["alerts"][1]["off"] = json!(true);
    let out = m.set(serde_json::from_value(off).unwrap(), clock(23, 1), &world);
    assert_eq!(said(&out), ["ended:d:off"]);
    assert!(m.history().iter().all(|row| row.ended.is_some()));
    // and the quiet hours are over: the one that was off does not come
    assert!(look_at(&mut m, &world, 8 * 60 * 60_000, 8 * 60).is_empty());
    assert!(m.showing().is_empty());
}

#[test]
fn next_after_a_saved_file_is_the_time_of_what_is_still_pending() {
    let mut m = machine(file(json!([hot()])));
    let mut world = World::default();
    world.set("cpu.temp", json!(95));
    assert_eq!(m.look(utc(0), &world).next, Some(10 * S));
    let mut changed = hot();
    changed["when"] = json!({ "value": "cpu.temp", "above": 80 });
    let out = m.set(
        serde_json::from_value(file(json!([changed]))).unwrap(),
        utc(2 * S),
        &world,
    );
    // the 10 s start again at the next look: nothing is pending until then
    assert_eq!(out.next, None);
    assert_eq!(m.look(utc(3 * S), &world).next, Some(13 * S));
    let same = m.set(
        serde_json::from_value(file(json!([hot()]))).unwrap(),
        utc(4 * S),
        &world,
    );
    assert_eq!(same.next, None);
}

/// What the machine says of the last minutes is what it said while they went by.
#[test]
fn looked_back_an_alert_came_as_often_as_it_did() {
    let config = |alert: Value| serde_json::from_value(file(json!([alert]))).unwrap();
    // Every second for five minutes: over 90 for 20 s from 60, for 5 s from 120, and for 20 s from 200.
    let hot = |s: u64| (60..80).contains(&s) || (120..125).contains(&s) || (200..220).contains(&s);
    let temp = |s: u64| if hot(s) { 95 } else { 60 };
    for (again, for_, comes) in [
        (0, 10, vec![70, 210]),
        (0, 0, vec![60, 120, 200]),
        (300, 10, vec![70]),
    ] {
        let mut alert = self::hot();
        (alert["again"], alert["for"]) = (again.into(), for_.into());
        let (mut live, mut world, mut came) = (
            machine(file(json!([alert.clone()]))),
            World::default(),
            Vec::new(),
        );
        for second in 0..=300 {
            world.set("cpu.temp", temp(second).into());
            if look(&mut live, &world, second)
                .iter()
                .any(|said| said.starts_with("began"))
            {
                came.push(second * S);
            }
        }
        let usual: sidegrid_formats::types::Alerts = config(alert.clone());
        let readings = (0..=300).map(|s| (s * S, json!(temp(s)))).collect();
        let readings = BTreeMap::from([("cpu.temp".to_string(), readings)]);
        alert["off"] = true.into();
        let alert = serde_json::from_value(alert).unwrap();
        let times = sidegrid_logic::past::times(alert, &usual, &readings, 0, 300 * S);
        assert_eq!(times, came);
        assert_eq!(times, comes.iter().map(|s| s * S).collect::<Vec<_>>());
        // Of the last minutes only, but with what was before them: it was on already, or waited for its time.
        let since =
            |from: u64| -> Vec<u64> { came.iter().copied().filter(|at| *at >= from).collect() };
        for from in [65, 75, 205] {
            let alert = usual.alerts[0].clone();
            let times = sidegrid_logic::past::times(alert, &usual, &readings, from * S, 300 * S);
            assert_eq!(times, since(from * S), "from {from}");
        }
    }
}

#[test]
fn those_of_one_program_are_counted_until_somebody_has_seen_them() {
    let notes = json!({ "id": "chat", "title": "Chat", "severity": "info", "notice": {} });
    let (mut machine, world) = (machine(file(json!([notes]))), World::default());
    let mut come = |second: u64, app: &str| {
        let notice = Notice {
            app: app.into(),
            title: "Hi".into(),
            text: String::new(),
        };
        machine.notice(utc(second * S), &notice, &world);
        let shown = machine.showing()[0].clone();
        if second == 3 {
            machine.seen(second * S, &shown.id);
        }
        shown.count
    };
    let counts = [
        come(1, "Chat"),
        come(2, "Chat"),
        come(3, "Chat"),
        come(4, "Chat"),
        come(5, "Mail"),
    ];
    assert_eq!(counts, [1, 2, 3, 1, 1]);
}
