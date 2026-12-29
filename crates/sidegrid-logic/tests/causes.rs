//! What an alert says by itself, held to the cases that `web/studio/rules/alerts/cause.test.ts` holds too.
use serde_json::{Value, json};
use sidegrid_logic::alerts::{Clock, Event, Machine, Notice, Shown};
use sidegrid_logic::{Called, Values, cause};
use std::collections::BTreeMap;

const S: u64 = 1000;

#[derive(Default)]
struct World {
    values: BTreeMap<String, Value>,
    called: Value,
}

impl World {
    fn of(values: &Value, called: &Value) -> Self {
        let values = serde_json::from_value(values.clone()).unwrap_or_default();
        let called = called.clone();
        Self { values, called }
    }

    fn set(&mut self, name: &str, value: impl Into<Value>) {
        self.values.insert(name.into(), value.into());
    }
}

impl Values for World {
    fn get(&self, name: &str) -> Option<&Value> {
        self.values.get(name)
    }

    fn unit(&self, name: &str) -> Option<&str> {
        self.called[name]["unit"].as_str()
    }

    fn called(&self, name: &str) -> Called {
        let of = |key: &str| self.called[name][key].as_str().map(str::to_string);
        Called {
            label: of("label"),
            short: of("short"),
            icon: of("icon"),
        }
    }
}

fn cases() -> Value {
    serde_json::from_str(include_str!("../../../tests/cases/causes.json")).unwrap()
}

#[test]
fn the_cases_both_languages_share() {
    let all = cases();
    let mut wrong = Vec::new();
    for case in all["cases"].as_array().unwrap() {
        let world = World::of(&case["values"], &all["called"]);
        let before = World::of(&case["before"], &all["called"]);
        let when = serde_json::from_value(case["when"].clone()).unwrap();
        let now = cause::causes(&when, &world, Some(&before));
        let words = (case["title"].as_str().unwrap(), case["text"].as_str());
        let said = cause::say(words, &when, &now, &world);
        let mut told = json!({ "text": said.text, "brief": said.brief });
        for (key, value) in [("icon", said.icon), ("names", said.names)] {
            if let Some(value) = value {
                told[key] = value.into();
            }
        }
        if told != case["says"] {
            wrong.push(format!("{}: {told}", case["about"]));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Over two values, and the world it looks at.
fn system() -> (Machine, World) {
    let one = |value: &str, above: u32, below: u32| {
        (
            json!({ "value": value, "above": above }),
            json!({ "value": value, "below": below }),
        )
    };
    let ((a, b), (c, d)) = (one("mem.load", 75, 70), one("gpu.temp", 75, 70));
    let file = json!({ "format": 1, "alerts": [{
        "id": "system", "title": "System", "severity": "danger", "for": 10, "again": 60, "look": { "seconds": 8 },
        "when": { "any": [a, c] }, "until": { "all": [b, d] }
    }] });
    let mut world = World::of(&json!({}), &cases()["called"]);
    world.set("mem.load", 40);
    world.set("gpu.temp", 40);
    (Machine::new(serde_json::from_value(file).unwrap()), world)
}

fn says(shown: &Shown) -> (&str, Vec<&Value>) {
    let values = shown.brief.values.iter();
    let values = values.filter_map(|named| named.value.as_ref());
    (&shown.brief.template, values.collect())
}

#[test]
fn an_open_alert_says_what_is_wrong_now_and_is_still_the_same_one() {
    let (mut m, mut world) = system();
    let mut look = |world: &World, ms: u64| {
        let out = m.look(Clock::new(ms, 720), world);
        let began = out.events.iter().filter(|e| matches!(e, Event::Began(_)));
        (
            began.count(),
            out.events.len(),
            out.next,
            m.showing().to_vec(),
        )
    };
    world.set("mem.load", 82);
    look(&world, 0);
    let (began, _, _, first) = look(&world, 10 * S);
    assert_eq!(
        (began, says(&first[0])),
        (1, ("Memory {mem.load}", vec![&json!(82)]))
    );

    // Another number in the same second waits for the next one.
    world.set("mem.load", 83);
    let (_, events, next, shown) = look(&world, 10 * S + 400);
    assert_eq!((events, next, &shown), (0, Some(11 * S), &first));
    let (_, events, next, shown) = look(&world, 11 * S);
    assert_eq!((events, next), (0, None));
    assert_eq!(says(&shown[0]).1, [&json!(83)]);

    // Another one is wrong.
    world.set("mem.load", 72);
    world.set("gpu.temp", 78);
    let (_, events, _, shown) = look(&world, 20 * S);
    assert_eq!((events, says(&shown[0]).0), (0, "GPU {gpu.temp}"));
    assert_eq!(shown[0].icon.as_deref(), Some("gpu"));
    // Only its `until` keeps it: it speaks of the last one still. What isn't known for a moment leaves it as it was.
    world.set("gpu.temp", 73);
    let (_, _, _, shown) = look(&world, 30 * S);
    assert_eq!(says(&shown[0]), ("GPU {gpu.temp}", vec![&json!(73)]));
    world.set("gpu.temp", Value::Null);
    let (_, _, _, still) = look(&world, 40 * S);
    assert_eq!(still, shown);

    assert_eq!((&still[0].id, still[0].started), (&first[0].id, 10 * S));
    assert_eq!(m.history().len(), 1);
    assert_eq!(
        m.history()[0].text,
        first[0].text,
        "it keeps what it said when it began"
    );
}

#[test]
fn an_open_alert_that_something_is_off_keeps_its_cause_while_that_is_not_known() {
    for off in [
        json!("!game.running"),
        json!({ "value": "game.running", "is": false }),
    ] {
        let file = json!({ "format": 1, "alerts": [{
            "id": "system", "title": "System", "severity": "danger",
            "when": { "any": [off, { "value": "cpu.temp", "above": 90 }] }
        }] });
        let mut m = Machine::new(serde_json::from_value(file).unwrap());
        let mut world = World::of(&json!({ "cpu.temp": 10 }), &cases()["called"]);
        let mut says = |world: &World, second: u64| {
            m.look(Clock::new(second * S, 720), world);
            m.showing()[0].brief.template.clone()
        };
        world.set("game.running", false);
        assert_eq!(says(&world, 0), "A game isn't running");
        world.set("game.running", Value::Null);
        assert_eq!(says(&world, 5), "A game isn't running", "{off}");
        assert_eq!(says(&world, 10), "A game isn't running", "{off}");
    }
}

/// `for` is 10 s and `again` 60 s.
#[test]
fn one_that_was_seen_comes_again_for_something_else_and_only_once() {
    let (mut m, mut world) = system();
    let mut look = |world: &World, second: u64, sees: bool| {
        let out = m.look(Clock::new(second * S, 720), world);
        let began = out.events.iter().any(|e| matches!(e, Event::Began(_)));
        let id = m.showing().first().map(|shown| shown.id.clone());
        if let Some(id) = id.filter(|_| sees) {
            m.seen(second * S, &id);
        }
        (began, out.next)
    };
    world.set("mem.load", 82);
    look(&world, 0, false);
    assert!(look(&world, 10, true).0);
    // The graphics card too, but too soon after it was seen: at 70 s, and not at 30 s.
    world.set("gpu.temp", 78);
    assert_eq!(look(&world, 20, false), (false, Some(70 * S)));
    assert_eq!(look(&world, 69, false), (false, Some(70 * S)));
    // It has to stay so for 10 s.
    world.set("gpu.temp", 74);
    assert!(!look(&world, 70, false).0);
    world.set("gpu.temp", 78);
    assert_eq!(look(&world, 80, false), (false, Some(90 * S)));
    assert!(look(&world, 90, true).0);
    // Neither brings it again, however often it goes over its limit, until all of it was over once.
    for second in (200..400).step_by(20) {
        let is_over = second % 40 == 0;
        world.set("gpu.temp", if is_over { 78 } else { 74 });
        world.set("mem.load", if is_over { 74 } else { 82 });
        assert!(!look(&world, second, false).0, "at {second} s");
        assert!(!look(&world, second + 15, false).0, "at {second} s");
    }
    world.set("mem.load", 40);
    world.set("gpu.temp", 40);
    look(&world, 500, false);
    world.set("mem.load", 82);
    look(&world, 600, false);
    assert!(look(&world, 610, false).0);
    assert_eq!(m.history().len(), 3, "each time is a line of its own");
}

/// Two limits of 80 that are over under 70, without a time to wait.
fn two(text: Option<&str>) -> Machine {
    let mut alert = json!({
        "id": "two", "title": "Two", "severity": "danger", "look": { "seconds": 0 },
        "when": { "any": [{ "value": "a.x", "above": 80 }, { "value": "b.x", "above": 80 }] },
        "until": { "all": [{ "value": "a.x", "below": 70 }, { "value": "b.x", "below": 70 }] }
    });
    if let Some(text) = text {
        alert["text"] = text.into();
    }
    Machine::new(serde_json::from_value(json!({ "format": 1, "alerts": [alert] })).unwrap())
}

#[test]
fn a_value_round_its_limit_is_no_news_after_it_was_wrong_once() {
    let (mut m, mut world, mut began) = (two(None), World::default(), Vec::new());
    world.set("a.x", 90);
    for second in (0..120).step_by(5) {
        let is_over = second % 10 == 5;
        world.set("b.x", if is_over { 81 } else { 79 });
        let out = m.look(Clock::new(second * S, 720), &world);
        if out.events.iter().any(|e| matches!(e, Event::Began(_))) {
            began.push(second);
        }
        // Seen each time while the second one is under its limit again.
        let id = m.showing().first().map(|shown| shown.id.clone());
        if let Some(id) = id.filter(|_| !is_over && second > 0) {
            m.seen(second * S, &id);
        }
    }
    assert_eq!(began, [0], "both were wrong before it was seen");
}

#[test]
fn only_what_is_wrong_can_hold_its_text_when_it_is_not_known() {
    let mut m = two(Some("{alert.cause} in {game.name}"));
    let mut world = World::default();
    world.set("a.x", 90);
    world.set("b.x", 10);
    world.set("game.name", "Doom");
    m.look(Clock::new(0, 720), &world);
    world.set("game.name", Value::Null);
    world.set("a.x", 10);
    world.set("b.x", 95);
    m.look(Clock::new(5 * S, 720), &world);
    let shown = &m.showing()[0];
    assert_eq!(shown.text.template, "b.x {b.x} in {game.name}");
    assert_eq!(shown.causes, ["b.x"]);
}

#[test]
fn a_try_out_that_is_edited_still_says_what_is_wrong() {
    let mut m = two(None);
    let mut world = World::default();
    world.set("a.x", 10);
    world.set("b.x", 95);
    m.test(Clock::new(0, 720), "two", &world);
    assert_eq!(m.showing()[0].causes, ["b.x"]);
    let file = json!({ "format": 1, "alerts": [{
        "id": "two", "title": "Another name", "severity": "danger",
        "when": { "any": [{ "value": "a.x", "above": 80 }, { "value": "b.x", "above": 80 }] }
    }] });
    m.set(
        serde_json::from_value(file).unwrap(),
        Clock::new(S, 720),
        &world,
    );
    let shown = &m.showing()[0];
    assert_eq!(shown.title, "Another name");
    assert_eq!(shown.causes, ["b.x"]);
    assert_eq!(shown.brief.template, "b.x {b.x}");
}

#[test]
fn a_notification_without_a_text_says_who_it_is_from_and_its_title() {
    let file = json!({ "format": 1, "alerts": [
        { "id": "mail", "title": "Notification", "severity": "info", "notice": {} }
    ] });
    let mut m = Machine::new(serde_json::from_value(file).unwrap());
    let notice = Notice {
        app: "Mail".into(),
        title: "Hello {you}".into(),
        text: "And more".into(),
    };
    m.notice(Clock::new(0, 720), &notice, &World::default());
    let shown = &m.showing()[0];
    assert_eq!(shown.text.template, "Mail: Hello (you)");
    assert_eq!(shown.brief, shown.text);
}
