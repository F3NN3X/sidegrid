//! The stage of one display: three alerts, one more serious in between, with the clock of its own (seconds, in the tests).
use serde_json::{Value, json};
use sidegrid_logic::Values;
use sidegrid_logic::alerts::{Clock, Machine, Shown};
use sidegrid_logic::stage::{Out, Stage};
use std::collections::BTreeMap;

const S: u64 = 1000;

#[derive(Default)]
struct World(BTreeMap<String, Value>);

impl Values for World {
    fn get(&self, name: &str) -> Option<&Value> {
        self.0.get(name)
    }
}

fn alert(id: &str, severity: &str, seconds: u32) -> Value {
    json!({ "id": id, "title": id, "severity": severity, "when": id, "look": { "seconds": seconds, "style": "card" } })
}

fn machine(alerts: Vec<Value>) -> Machine {
    Machine::new(serde_json::from_value(json!({ "format": 1, "alerts": alerts })).unwrap())
}

fn card(out: &Out) -> Option<(String, Option<u64>)> {
    out.card
        .as_ref()
        .map(|staged| (staged.alert.alert.clone(), staged.left))
}

fn on(world: &mut World, name: &str, value: bool) {
    world.0.insert(name.to_string(), json!(value));
}

fn step(m: &mut Machine, stage: &mut Stage, world: &World, second: u64) -> Out {
    m.look(Clock::new(second * S, 720), world);
    stage.update(second * S, m.showing(), &m.open())
}

#[test]
fn one_card_at_a_time_a_more_serious_one_in_front_and_the_other_back_with_the_time_it_had_left() {
    // a began at 0 (warning, 10 s), b at 2 (warning, 10 s), c at 4 (danger, 5 s)
    let mut m = machine(vec![
        alert("a", "warning", 10),
        alert("b", "warning", 10),
        alert("c", "danger", 5),
    ]);
    let mut stage = Stage::new("mine/desk", false);
    let mut world = World::default();
    on(&mut world, "a", true);
    let out = step(&mut m, &mut stage, &world, 0);
    assert_eq!(card(&out), Some(("a".into(), Some(10 * S))));
    assert_eq!(out.next, Some(10 * S));
    on(&mut world, "b", true);
    let out = step(&mut m, &mut stage, &world, 2);
    // the older one stays in front of an equal
    assert_eq!(card(&out), Some(("a".into(), Some(8 * S))));
    assert!(!out.changed);
    on(&mut world, "c", true);
    let out = step(&mut m, &mut stage, &world, 4);
    assert_eq!(card(&out), Some(("c".into(), Some(5 * S))));
    assert!(out.changed);
    assert_eq!(out.next, Some(9 * S));
    // c has had its 5 s: a comes back with the 6 s it had left
    let out = step(&mut m, &mut stage, &world, 9);
    assert_eq!(card(&out), Some(("a".into(), Some(6 * S))));
    assert_eq!(out.next, Some(15 * S));
    // a has had its time, then b, whole
    let out = step(&mut m, &mut stage, &world, 15);
    assert_eq!(card(&out), Some(("b".into(), Some(10 * S))));
    let out = step(&mut m, &mut stage, &world, 25);
    assert_eq!(card(&out), None);
    assert_eq!(out.next, None);
    // the signs are gone, the alerts are not: they are wrong still
    assert_eq!(m.showing().len(), 3);
}

#[test]
fn seconds_count_only_while_the_alert_is_shown_on_this_display() {
    let mut m = machine(vec![alert("a", "info", 10), alert("c", "danger", 100)]);
    let mut stage = Stage::new("mine/desk", false);
    let mut world = World::default();
    on(&mut world, "a", true);
    step(&mut m, &mut stage, &world, 0);
    on(&mut world, "c", true);
    // c is in front for 50 s while a has 6 s of 10 to go
    step(&mut m, &mut stage, &world, 4);
    let out = step(&mut m, &mut stage, &world, 54);
    assert_eq!(card(&out), Some(("c".into(), Some(50 * S))));
    // c is seen (on any display): a comes back with the 6 s
    on(&mut world, "c", false);
    let out = step(&mut m, &mut stage, &world, 55);
    assert_eq!(card(&out), Some(("a".into(), Some(6 * S))));
}

#[test]
fn an_alert_that_waits_to_be_seen_lets_those_of_its_severity_by_and_is_shown_when_nothing_else_is()
{
    let mut m = machine(vec![alert("w", "warning", 0), alert("a", "warning", 5)]);
    let mut stage = Stage::new("mine/desk", false);
    let mut world = World::default();
    on(&mut world, "w", true);
    let out = step(&mut m, &mut stage, &world, 0);
    assert_eq!(card(&out), Some(("w".into(), None)));
    assert_eq!(out.next, None);
    // one of the same severity with time comes: it goes first
    on(&mut world, "a", true);
    let out = step(&mut m, &mut stage, &world, 3);
    assert_eq!(card(&out), Some(("a".into(), Some(5 * S))));
    let out = step(&mut m, &mut stage, &world, 8);
    assert_eq!(card(&out), Some(("w".into(), None)));
    let id = m.showing()[0].id.clone();
    m.seen(9 * S, &id);
    let out = stage.update(9 * S, m.showing(), &m.open());
    assert_eq!(card(&out), None);
}

fn mixed() -> Machine {
    let alerts = json!([
        { "id": "auto", "title": "a", "severity": "info", "when": "x", "look": { "seconds": 5 } },
        { "id": "isl", "title": "i", "severity": "danger", "when": "x", "look": { "style": "island", "seconds": 5 } },
        { "id": "ban", "title": "b", "severity": "warning", "when": "x", "look": { "style": "banner", "seconds": 5 } },
        { "id": "only", "title": "o", "severity": "warning", "when": "x", "screens": ["mine/wall"], "look": { "style": "card", "seconds": 5 } },
    ]);
    Machine::new(serde_json::from_value(json!({ "format": 1, "alerts": alerts })).unwrap())
}

fn open(m: &mut Machine) -> Vec<Shown> {
    let mut world = World::default();
    on(&mut world, "x", true);
    m.look(Clock::new(0, 720), &world);
    m.showing().to_vec()
}

#[test]
fn auto_is_the_island_where_there_is_one_and_a_card_where_there_is_none() {
    let mut m = mixed();
    let alerts = open(&mut m);
    let mut with = Stage::new("mine/desk", true);
    let out = with.update(0, &alerts, &ids(&alerts));
    // the island has its alerts in the order: the most serious first
    let island: Vec<_> = out.island.iter().map(|a| a.alert.as_str()).collect();
    assert_eq!(island, ["isl", "auto"]);
    assert_eq!(card(&out), Some(("ban".into(), Some(5 * S))));
    let mut without = Stage::new("mine/desk", false);
    let out = without.update(0, &alerts, &ids(&alerts));
    assert!(out.island.is_empty());
    assert_eq!(card(&out), Some(("isl".into(), Some(5 * S))));
    // the island's first counts its seconds, the one behind it does not
    let out = with.update(5 * S, &alerts, &ids(&alerts));
    let island: Vec<_> = out.island.iter().map(|a| a.alert.as_str()).collect();
    assert_eq!(island, ["auto"]);
    assert_eq!(out.card, None);
    assert_eq!(out.next, Some(10 * S));
}

#[test]
fn only_the_alerts_for_this_screen_are_staged() {
    let mut m = mixed();
    let alerts = open(&mut m);
    let mut wall = Stage::new("mine/wall", false);
    let out = wall.update(0, &alerts, &ids(&alerts));
    // danger first, then the two warnings by age: banner began before `only`
    assert_eq!(card(&out).unwrap().0, "isl");
    let out = wall.update(5 * S, &alerts, &ids(&alerts));
    assert_eq!(card(&out).unwrap().0, "ban");
    let out = wall.update(10 * S, &alerts, &ids(&alerts));
    assert_eq!(card(&out).unwrap().0, "only");
    wall.set("mine/desk", false);
    let out = wall.update(15 * S, &alerts, &ids(&alerts));
    assert_eq!(card(&out).unwrap().0, "auto");
}

#[test]
fn an_alert_that_is_edited_keeps_what_was_shown_of_its_seconds() {
    let mut m = machine(vec![alert("a", "info", 10)]);
    let mut stage = Stage::new("mine/desk", false);
    let mut world = World::default();
    on(&mut world, "a", true);
    step(&mut m, &mut stage, &world, 0);
    let out = step(&mut m, &mut stage, &world, 4);
    assert_eq!(card(&out), Some(("a".into(), Some(6 * S))));
    m.set(
        serde_json::from_value(json!({ "format": 1, "alerts": [alert("a", "info", 20)] })).unwrap(),
        Clock::new(5 * S, 720),
        &world,
    );
    let out = stage.update(5 * S, m.showing(), &m.open());
    assert_eq!(card(&out), Some(("a".into(), Some(15 * S))));
}

fn ids(alerts: &[Shown]) -> Vec<String> {
    alerts.iter().map(|alert| alert.id.clone()).collect()
}

#[test]
fn a_serious_alert_that_waits_to_be_seen_is_not_pushed_aside_by_lesser_ones() {
    let mut m = machine(vec![
        alert("w", "danger", 0),
        alert("a", "warning", 5),
        alert("b", "info", 5),
    ]);
    let mut stage = Stage::new("mine/desk", false);
    let mut world = World::default();
    on(&mut world, "w", true);
    on(&mut world, "a", true);
    on(&mut world, "b", true);
    let out = step(&mut m, &mut stage, &world, 0);
    assert_eq!(card(&out), Some(("w".into(), None)));
    assert_eq!(out.next, None);
    let id = m.showing()[0].id.clone();
    m.seen(S, &id);
    // seen: the others, the more serious first
    let out = stage.update(S, m.showing(), &m.open());
    assert_eq!(card(&out), Some(("a".into(), Some(5 * S))));
}

#[test]
fn what_a_stage_knows_stays_while_the_machine_has_the_alert() {
    let mut m = machine(vec![alert("a", "info", 10)]);
    let mut stage = Stage::new("mine/desk", false);
    let mut world = World::default();
    on(&mut world, "a", true);
    step(&mut m, &mut stage, &world, 0);
    let out = step(&mut m, &mut stage, &world, 4);
    assert_eq!(card(&out), Some(("a".into(), Some(6 * S))));
    // it is for another screen for a while, and muted: time doesn't go by here
    stage.set("mine/wall", false);
    m.mute(5 * S, Some(30 * S));
    let out = stage.update(5 * S, m.showing(), &m.open());
    assert_eq!(card(&out), None);
    let out = stage.update(20 * S, m.showing(), &m.open());
    assert_eq!(card(&out), None);
    // the screen is this one again, and the mute is over: it has the 5 s it had left when it went
    stage.set("mine/desk", false);
    m.look(Clock::new(31 * S, 720), &world);
    let out = stage.update(31 * S, m.showing(), &m.open());
    assert_eq!(card(&out), Some(("a".into(), Some(5 * S))));
}

#[test]
fn a_one_off_that_makes_room_for_a_more_serious_one_is_kept_for_its_turn() {
    // an info one-off of 8 s at 0, a danger one of 120 s one second later
    let alerts = json!([
        { "id": "i", "title": "i", "severity": "info", "when": { "value": "i", "changes": true }, "look": { "style": "card", "seconds": 8 } },
        { "id": "d", "title": "d", "severity": "danger", "when": { "value": "d", "changes": true }, "look": { "style": "card", "seconds": 120 } },
    ]);
    let mut m =
        Machine::new(serde_json::from_value(json!({ "format": 1, "alerts": alerts })).unwrap());
    let mut stage = Stage::new("mine/desk", false);
    let mut world = World::default();
    let set = |w: &mut World, name: &str, n: i32| {
        w.0.insert(name.to_string(), json!(n));
    };
    set(&mut world, "i", 0);
    set(&mut world, "d", 0);
    step(&mut m, &mut stage, &world, 0);
    set(&mut world, "i", 1);
    let out = step(&mut m, &mut stage, &world, 1);
    assert_eq!(card(&out), Some(("i".into(), Some(8 * S))));
    // the danger one at 2 s goes in front, with the info one having had 1 s
    set(&mut world, "d", 1);
    let out = step(&mut m, &mut stage, &world, 2);
    assert_eq!(card(&out), Some(("d".into(), Some(120 * S))));
    // the machine would drop the info one at 69 s: a stage hasn't finished with it
    for second in [30, 69, 70, 100] {
        m.waiting(stage.waiting().to_vec());
        let out = step(&mut m, &mut stage, &world, second);
        assert_eq!(m.showing().len(), 2, "at {second} s");
        assert_eq!(card(&out).unwrap().0, "d");
    }
    // the danger one has had its 120 s at 122: the info one is shown, for what it had left
    m.waiting(stage.waiting().to_vec());
    let out = step(&mut m, &mut stage, &world, 122);
    assert_eq!(card(&out), Some(("i".into(), Some(7 * S))));
    m.waiting(stage.waiting().to_vec());
    let out = step(&mut m, &mut stage, &world, 129);
    assert_eq!(card(&out), None);
    // no stage waits for anything: the info one is over its time (69 s) and leaves, the danger one leaves at 2 + 120 + 60
    m.waiting(stage.waiting().to_vec());
    assert!(stage.waiting().is_empty());
    step(&mut m, &mut stage, &world, 130);
    assert_eq!(m.showing().len(), 1);
    m.waiting(stage.waiting().to_vec());
    step(&mut m, &mut stage, &world, 182);
    assert!(m.showing().is_empty());
}

#[test]
fn whatever_a_stage_says_a_one_off_goes_10_minutes_after_its_time() {
    let alerts = json!([
        { "id": "i", "title": "i", "severity": "info", "when": { "value": "i", "changes": true }, "look": { "seconds": 8 } },
    ]);
    let mut m =
        Machine::new(serde_json::from_value(json!({ "format": 1, "alerts": alerts })).unwrap());
    let mut world = World::default();
    world.0.insert("i".into(), json!(0));
    m.look(Clock::new(0, 720), &world);
    world.0.insert("i".into(), json!(1));
    m.look(Clock::new(S, 720), &world);
    let id = m.showing()[0].id.clone();
    // its time is over at 69 s
    m.waiting([id.clone()]);
    let out = m.look(Clock::new(70 * S, 720), &world);
    assert!(out.events.is_empty());
    assert_eq!(out.next, Some(669 * S));
    assert!(m.look(Clock::new(668 * S, 720), &world).events.is_empty());
    m.waiting([id]);
    assert_eq!(m.look(Clock::new(669 * S, 720), &world).events.len(), 1);
    assert!(m.showing().is_empty());
}

#[test]
fn an_edited_alert_and_another_order_in_the_island_are_a_change() {
    let mut m = machine(vec![alert("a", "info", 10), alert("b", "info", 10)]);
    let mut stage = Stage::new("mine/desk", true);
    let mut world = World::default();
    on(&mut world, "a", true);
    on(&mut world, "b", true);
    let isl = |id: &str, severity: &str| json!({ "id": id, "title": id, "severity": severity, "when": id, "look": { "style": "island", "seconds": 10 } });
    let file = |a: &str| json!({ "format": 1, "alerts": [isl("a", a), isl("b", "info")] });
    m.set(
        serde_json::from_value(file("info")).unwrap(),
        Clock::new(0, 720),
        &world,
    );
    m.look(Clock::new(0, 720), &world);
    let out = stage.update(0, m.showing(), &m.open());
    assert!(out.changed);
    assert!(!stage.update(S, m.showing(), &m.open()).changed);
    // an edit of the text
    let mut edited = file("info");
    edited["alerts"][0]["text"] = json!("new");
    m.set(
        serde_json::from_value(edited).unwrap(),
        Clock::new(2 * S, 720),
        &world,
    );
    assert!(stage.update(2 * S, m.showing(), &m.open()).changed);
    // b before a, by severity
    m.set(
        serde_json::from_value(
            json!({ "format": 1, "alerts": [isl("a", "info"), isl("b", "danger")] }),
        )
        .unwrap(),
        Clock::new(3 * S, 720),
        &world,
    );
    let out = stage.update(3 * S, m.showing(), &m.open());
    assert!(out.changed);
    assert_eq!(out.island[0].alert, "b");
}
