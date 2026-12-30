//! The island: tables of steps, each with the clock of its own (seconds, in the tests).
use serde_json::{Value, json};
use sidegrid_logic::Values;
use sidegrid_logic::alerts::{Clock, Event, Machine as Alerts, Shown};
use sidegrid_logic::island::{Machine, Out, Source};
use std::collections::BTreeMap;

const S: u64 = 1000;

#[derive(Default)]
struct World(BTreeMap<String, Value>);

impl World {
    fn with(pairs: &[(&str, Value)]) -> Self {
        Self(
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect(),
        )
    }
}

impl Values for World {
    fn get(&self, name: &str) -> Option<&Value> {
        self.0.get(name)
    }

    fn unit(&self, name: &str) -> Option<&str> {
        (name == "cpu.temp").then_some("°C")
    }

    fn top(&self, name: &str) -> Option<&str> {
        (name == "media.position").then_some("media.length")
    }
}

fn island(rules: Value) -> Machine {
    Machine::new(serde_json::from_value(json!({ "rules": rules })).unwrap())
}

fn rules() -> Value {
    json!([
        { "id": "game", "title": "Game", "when": "game.running", "for": 2, "show": "Playing {game.name}" },
        { "id": "music", "title": "Music", "when": "media.playing", "show": "{media.title}" },
    ])
}

fn shows(out: &Out) -> Option<(String, String)> {
    out.show.as_ref().map(|show| {
        let from = if show.from == Source::Alert {
            "alert"
        } else {
            "rule"
        };
        (from.to_string(), show.id.clone())
    })
}

type Shows = Option<(String, String)>;

fn some(from: &str, id: &str) -> Option<(String, String)> {
    Some((from.to_string(), id.to_string()))
}

#[test]
fn the_first_rule_that_holds_shows_after_its_seconds() {
    let mut m = island(rules());
    let world = World::with(&[
        ("game.running", json!(true)),
        ("media.playing", json!(true)),
        ("game.name", json!("Chess")),
        ("media.title", json!("Song")),
    ]);
    let steps: [(u64, Option<(String, String)>); 4] = [
        (0, some("rule", "music")),
        (1, some("rule", "music")),
        (2, some("rule", "game")),
        (30, some("rule", "game")),
    ];
    for (second, want) in steps {
        assert_eq!(
            shows(&m.look(second * S, &world, &[])),
            want,
            "at {second} s"
        );
    }
    let out = m.look(31 * S, &world, &[]);
    let show = out.show.unwrap();
    assert_eq!(show.text.template, "Playing {game.name}");
    assert_eq!(show.text.values[0].value, Some(json!("Chess")));
    assert_eq!(show.since, 2 * S);
    assert!(!out.changed);
}

#[test]
fn it_says_when_it_wants_to_be_asked_again() {
    let mut m = island(rules());
    let world = World::with(&[("game.running", json!(true))]);
    assert_eq!(m.look(10 * S, &world, &[]).next, Some(12 * S));
    assert_eq!(m.look(12 * S, &world, &[]).next, None);
    assert_eq!(m.names(), ["game.running", "media.playing"]);
}

#[test]
fn a_rule_with_seconds_shows_then_is_gone_also_while_it_holds_until_it_was_false_once() {
    let mut m = island(json!([
        { "id": "timer", "title": "Timer", "when": "timer.done", "seconds": 4, "show": "Done" },
    ]));
    let on = World::with(&[("timer.done", json!(true))]);
    let off = World::default();
    let steps: [(u64, bool, Shows); 6] = [
        (0, true, some("rule", "timer")),
        (3, true, some("rule", "timer")),
        (4, true, None),
        (50, true, None),
        (51, false, None),
        (52, true, some("rule", "timer")),
    ];
    for (second, holds, want) in steps {
        let world = if holds { &on } else { &off };
        assert_eq!(
            shows(&m.look(second * S, world, &[])),
            want,
            "at {second} s"
        );
    }
    let out = m.look(52 * S, &on, &[]);
    assert_eq!(out.next, Some(56 * S));
}

#[test]
fn a_rule_without_an_end_that_gets_seconds_shows_for_all_of_them() {
    let endless = json!([{ "id": "on", "title": "On", "when": "on", "show": "On" }]);
    let on = World::with(&[("on", json!(true))]);
    let mut m = island(endless);
    assert_eq!(shows(&m.look(0, &on, &[])), some("rule", "on"));
    let five = json!([{ "id": "on", "title": "On", "when": "on", "seconds": 5, "show": "On" }]);
    m.set(serde_json::from_value(json!({ "rules": five })).unwrap());
    // Nothing changed for a minute, so nobody looked.
    assert_eq!(shows(&m.look(60 * S, &on, &[])), some("rule", "on"));
    assert_eq!(shows(&m.look(65 * S, &on, &[])), None);
}

#[test]
fn a_rule_that_is_gone_makes_room_for_the_next() {
    let mut m = island(json!([
        { "id": "a", "title": "A", "when": "a", "seconds": 3, "show": "A" },
        { "id": "b", "title": "B", "when": "b", "show": "B" },
    ]));
    let world = World::with(&[("a", json!(true)), ("b", json!(true))]);
    assert_eq!(shows(&m.look(0, &world, &[])), some("rule", "a"));
    assert_eq!(shows(&m.look(3 * S, &world, &[])), some("rule", "b"));
}

#[test]
fn a_changes_rule_shows_for_its_seconds_when_the_value_has_changed() {
    let mut m = island(json!([
        { "id": "page", "title": "Page", "when": { "value": "screen.page", "changes": true }, "seconds": 3, "show": "Now {screen.page}" },
    ]));
    let at = |page: &str| World::with(&[("screen.page", json!(page))]);
    assert_eq!(shows(&m.look(0, &at("a"), &[])), None);
    assert_eq!(shows(&m.look(S, &at("b"), &[])), some("rule", "page"));
    assert_eq!(shows(&m.look(2 * S, &at("b"), &[])), some("rule", "page"));
    assert_eq!(shows(&m.look(4 * S, &at("b"), &[])), None);
    let out = m.look(10 * S, &at("c"), &[]);
    assert_eq!(shows(&out), some("rule", "page"));
    assert_eq!(out.next, Some(13 * S));
    // a change in the middle of it shows for its seconds anew
    assert_eq!(m.look(12 * S, &at("d"), &[]).next, Some(15 * S));
}

fn open_alerts(file: Value) -> Vec<Shown> {
    let mut alerts = Alerts::new(serde_json::from_value(file).unwrap());
    let world = World::with(&[("x", json!(true))]);
    let mut open = Vec::new();
    let out = alerts.look(Clock::new(0, 720), &world);
    for event in out.events {
        if let Event::Began(shown) = event {
            open.push(shown);
        }
    }
    open
}

#[test]
fn an_alert_whose_look_is_the_island_comes_first_by_severity_then_by_time() {
    let alert = |id: &str, severity: &str, style: &str| json!({ "id": id, "title": id, "severity": severity, "when": "x", "look": { "style": style, "seconds": 0 } });
    let mut open = open_alerts(json!({ "format": 1, "alerts": [
        alert("info-1", "info", "island"),
        alert("card", "danger", "card"),
        alert("warn", "warning", "island"),
        alert("auto", "warning", "auto"),
        alert("danger", "danger", "island"),
    ]}));
    open[0].started = 1; // the first
    open[2].started = 2;
    open[3].started = 3;
    open[4].started = 5;
    let mut m = island(rules());
    let world = World::with(&[("media.playing", json!(true))]);
    let out = m.look(0, &world, &open);
    assert_eq!(
        shows(&out).map(|(_, id)| id.split('-').next().unwrap().to_string()),
        Some("danger".to_string())
    );
    assert_eq!(
        out.show
            .as_ref()
            .unwrap()
            .severity
            .map(|s| s.to_string())
            .as_deref(),
        Some("danger")
    );
    // with the danger one seen, the first of the warnings by time
    open.remove(4);
    let out = m.look(S, &world, &open);
    assert!(shows(&out).unwrap().1.starts_with("warn"));
    // and when none is left, the island's own rules
    let out = m.look(2 * S, &world, &[]);
    assert_eq!(shows(&out), some("rule", "music"));
    assert!(out.changed);
}

#[test]
fn an_island_that_is_off_shows_nothing_and_a_card_is_not_its_business() {
    let open = open_alerts(json!({ "format": 1, "alerts": [
        { "id": "c", "title": "c", "severity": "info", "when": "x", "look": { "style": "card", "seconds": 0 } },
    ]}));
    let mut m = island(rules());
    let world = World::with(&[("media.playing", json!(true))]);
    assert_eq!(shows(&m.look(0, &world, &open)), some("rule", "music"));
    m.set(serde_json::from_value(json!({ "off": true, "rules": rules() })).unwrap());
    assert_eq!(shows(&m.look(S, &world, &open)), None);
}

#[test]
fn a_rule_that_is_off_never_shows_and_a_saved_island_keeps_the_time_a_rule_has_held() {
    let mut m = island(json!([
        { "id": "a", "title": "A", "when": "a", "off": true, "show": "A" },
        { "id": "b", "title": "B", "when": "b", "for": 5, "show": "B" },
    ]));
    let world = World::with(&[("a", json!(true)), ("b", json!(true))]);
    assert_eq!(shows(&m.look(0, &world, &[])), None);
    m.set(
        serde_json::from_value(
            json!({ "rules": [{ "id": "b", "title": "B", "when": "b", "for": 5, "show": "B2" }] }),
        )
        .unwrap(),
    );
    assert_eq!(shows(&m.look(5 * S, &world, &[])), some("rule", "b"));
}

#[test]
fn a_value_that_is_not_known_is_named_but_empty() {
    let mut m = island(rules());
    let world = World::with(&[("media.playing", json!(true)), ("media.title", Value::Null)]);
    let out = m.look(0, &world, &[]);
    let show = out.show.unwrap();
    assert_eq!(show.text.values[0].name, "media.title");
    assert_eq!(show.text.values[0].value, None);
}

#[test]
fn the_seconds_of_a_rule_count_from_when_it_is_shown_not_while_it_is_behind_another() {
    let mut m = island(json!([
        { "id": "a", "title": "A", "when": "a", "show": "A" },
        { "id": "b", "title": "B", "when": "b", "seconds": 4, "show": "B" },
    ]));
    let both = World::with(&[("a", json!(true)), ("b", json!(true))]);
    let only_b = World::with(&[("b", json!(true))]);
    assert_eq!(shows(&m.look(0, &both, &[])), some("rule", "a"));
    assert_eq!(shows(&m.look(10 * S, &both, &[])), some("rule", "a"));
    // a is over: b shows now, for its 4 seconds from here
    let out = m.look(11 * S, &only_b, &[]);
    assert_eq!(shows(&out), some("rule", "b"));
    assert_eq!(out.show.as_ref().unwrap().since, 11 * S);
    assert_eq!(out.next, Some(15 * S));
    assert_eq!(shows(&m.look(14 * S, &only_b, &[])), some("rule", "b"));
    assert_eq!(shows(&m.look(15 * S, &only_b, &[])), None);
}

#[test]
fn a_changes_rule_behind_another_shows_its_seconds_when_it_is_shown() {
    let mut m = island(json!([
        { "id": "a", "title": "A", "when": "a", "show": "A" },
        { "id": "c", "title": "C", "when": { "value": "c", "changes": true }, "seconds": 3, "show": "C" },
    ]));
    let world = |c: i32, a: bool| World::with(&[("a", json!(a)), ("c", json!(c))]);
    m.look(0, &world(1, true), &[]);
    assert_eq!(shows(&m.look(S, &world(2, true), &[])), some("rule", "a"));
    assert_eq!(
        shows(&m.look(20 * S, &world(2, false), &[])),
        some("rule", "c")
    );
    assert_eq!(
        shows(&m.look(22 * S, &world(2, false), &[])),
        some("rule", "c")
    );
    assert_eq!(shows(&m.look(23 * S, &world(2, false), &[])), None);
}

#[test]
fn an_edited_when_starts_the_rule_over() {
    let rule =
        |when: &str| json!([{ "id": "b", "title": "B", "when": when, "for": 5, "show": "B" }]);
    let mut m = island(rule("b"));
    let world = World::with(&[("b", json!(true)), ("c", json!(true))]);
    m.look(0, &world, &[]);
    m.set(serde_json::from_value(json!({ "rules": rule("c") })).unwrap());
    assert_eq!(shows(&m.look(5 * S, &world, &[])), None);
    assert_eq!(shows(&m.look(10 * S, &world, &[])), some("rule", "b"));
}

#[test]
fn the_seconds_of_a_rule_count_only_while_it_is_the_one_shown_and_what_is_left_stays() {
    let mut m = island(json!([
        { "id": "r", "title": "R", "when": "r", "seconds": 20, "show": "R" },
        { "id": "later", "title": "L", "when": "later", "show": "L" },
    ]));
    let world = World::with(&[("r", json!(true))]);
    let open = open_alerts(json!({ "format": 1, "alerts": [
        { "id": "c", "title": "c", "severity": "info", "when": "x", "look": { "style": "island", "seconds": 0 } },
    ]}));
    assert_eq!(shows(&m.look(200 * S, &world, &[])), some("rule", "r"));
    // an alert is in front from 204 to 215: the rule has had 4 of its 20 seconds
    assert_eq!(shows(&m.look(204 * S, &world, &[])), some("rule", "r"));
    assert_eq!(
        shows(&m.look(204 * S, &world, &open)),
        Some(("alert".into(), open[0].id.clone()))
    );
    assert_eq!(shows(&m.look(214 * S, &world, &open)).unwrap().0, "alert");
    let out = m.look(215 * S, &world, &[]);
    assert_eq!(shows(&out), some("rule", "r"));
    assert_eq!(out.next, Some(231 * S));
    assert_eq!(shows(&m.look(230 * S, &world, &[])), some("rule", "r"));
    assert_eq!(shows(&m.look(231 * S, &world, &[])), None);
}

#[test]
fn a_rule_that_waits_behind_another_rule_does_not_count_either() {
    let mut m = island(json!([
        { "id": "a", "title": "A", "when": "a", "seconds": 10, "show": "A" },
        { "id": "b", "title": "B", "when": "b", "seconds": 10, "show": "B" },
    ]));
    let both = World::with(&[("a", json!(true)), ("b", json!(true))]);
    assert_eq!(shows(&m.look(0, &both, &[])), some("rule", "a"));
    assert_eq!(shows(&m.look(10 * S, &both, &[])), some("rule", "b"));
    let out = m.look(15 * S, &both, &[]);
    assert_eq!(shows(&out), some("rule", "b"));
    assert_eq!(out.next, Some(20 * S));
    assert_eq!(shows(&m.look(20 * S, &both, &[])), None);
}

#[test]
fn disabling_an_island_rule_resets_its_hold() {
    let config = |off: bool| {
        serde_json::from_value(json!({ "rules": [
        { "id": "a", "title": "A", "when": "a", "for": 5, "show": "A", "off": off }
    ] }))
        .unwrap()
    };
    let mut m = Machine::new(config(false));
    let world = World::with(&[("a", json!(true))]);
    m.look(0, &world, &[]);
    m.set(config(true));
    m.look(S, &world, &[]);
    m.set(config(false));
    assert_eq!(m.look(20 * S, &world, &[]).next, Some(25 * S));
}

#[test]
fn other_seconds_count_from_what_was_shown_already() {
    let rule = |seconds: u64| json!([{ "id": "r", "title": "R", "when": "r", "seconds": seconds, "show": "R" }]);
    let mut m = island(rule(5));
    let set = |m: &mut Machine, seconds| {
        m.set(serde_json::from_value(json!({ "rules": rule(seconds) })).unwrap());
    };
    let world = World::with(&[("r", json!(true))]);
    m.look(0, &world, &[]);
    m.look(5 * S, &world, &[]);
    assert_eq!(shows(&m.look(6 * S, &world, &[])), None);
    // Five of the twenty are over.
    set(&mut m, 20);
    assert_eq!(shows(&m.look(7 * S, &world, &[])), some("rule", "r"));
    assert_eq!(shows(&m.look(21 * S, &world, &[])), some("rule", "r"));
    // The rest of them doesn't come again after a shorter time.
    for (at, seconds) in [(22, 10), (23, 3), (24, 10)] {
        set(&mut m, seconds);
        assert_eq!(shows(&m.look(at * S, &world, &[])), None);
    }
}

#[test]
fn what_is_left_goes_out_with_what_it_is_left_of() {
    let mut m = island(json!([
        { "id": "r", "title": "R", "when": "r", "show": "{media.position of media.length} {media.position:left}" },
    ]));
    let world = World::with(&[
        ("r", json!(true)),
        ("media.position", json!(60)),
        ("media.length", json!(200)),
    ]);
    let text = m.look(0, &world, &[]).show.unwrap().text;
    let names: Vec<_> = text.values.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["media.position", "media.length"]);

    let mut m =
        island(json!([{ "id": "r", "title": "R", "when": "r", "show": "{media.position:left}" }]));
    let text = m.look(0, &world, &[]).show.unwrap().text;
    assert_eq!(text.values[1].name, "media.length");
    assert_eq!(text.values[1].value, Some(json!(200)));
}
