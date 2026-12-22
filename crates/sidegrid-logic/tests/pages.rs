//! Which page a display shows: tables of steps, each with the clock of its own (seconds, in the tests).
use serde_json::{Value, json};
use sidegrid_logic::pages::{Out, Pages, Setup, Why};
use std::collections::BTreeMap;

type Values = BTreeMap<String, Value>;

fn values(pairs: &[(&str, Value)]) -> Values {
    pairs
        .iter()
        .map(|(name, value)| (name.to_string(), value.clone()))
        .collect()
}

fn setup(rules: Value) -> Setup {
    let pages = ["home", "game", "music", "pc"].map(String::from).to_vec();
    Setup::new(pages, serde_json::from_value(rules).unwrap())
}

fn rules() -> Value {
    json!([
        { "id": "gaming", "when": "game.running", "page": "game" },
        { "id": "playing", "when": "media.playing", "page": "music", "for": 1 },
    ])
}

const S: u64 = 1000;
const MIN: u64 = 60 * S;

fn at(out: &Out) -> (&str, String) {
    let why = match &out.state.why {
        Why::Start => "start".to_string(),
        Why::Rule(id) => format!("rule:{id}"),
        Why::Touch => "touch".into(),
        Why::Key => "key".into(),
        Why::Alert => "alert".into(),
    };
    (out.state.page.as_str(), why)
}

#[test]
fn the_first_rule_that_has_held_for_its_seconds_wins() {
    let mut pages = Pages::new(setup(rules()));
    let game = values(&[
        ("game.running", json!(true)),
        ("media.playing", json!(true)),
    ]);
    let steps: [(u64, &str, &str); 5] = [
        (0, "home", "start"),
        // the music has held for its 1 s, the game not yet for its 3
        (1, "music", "rule:playing"),
        (2, "music", "rule:playing"),
        (3, "game", "rule:gaming"),
        (10, "game", "rule:gaming"),
    ];
    for (second, page, why) in steps {
        let out = pages.look(second * S, &game);
        assert_eq!(
            (out.state.page.as_str(), at(&out).1),
            (page, why.to_string()),
            "at {second} s"
        );
    }
}

#[test]
fn a_rule_changes_the_page_only_when_it_becomes_another_winner() {
    let mut pages = Pages::new(setup(rules()));
    let on = values(&[("game.running", json!(true))]);
    pages.look(0, &on);
    assert!(pages.look(3 * S, &on).changed);
    let out = pages.look(4 * S, &on);
    assert!(!out.changed);
    assert_eq!(at(&out), ("game", "rule:gaming".to_string()));
}

#[test]
fn when_no_rule_holds_any_more_the_display_goes_back_to_where_it_was() {
    let mut pages = Pages::new(setup(rules()));
    pages.choose(0, "pc", Why::Touch);
    let on = values(&[("game.running", json!(true))]);
    let steps: [(u64, bool, &str, &str); 5] = [
        (6 * 60, true, "pc", "touch"), // the finger's wait is not over
        (6 * 60 + 3, true, "game", "rule:gaming"),
        (6 * 60 + 9, false, "pc", "start"), // the game ended: where it was
        (6 * 60 + 10, false, "pc", "start"),
        (7 * 60, false, "pc", "start"),
    ];
    for (second, game, page, why) in steps {
        let now = if game { &on } else { &Values::new() };
        let out = pages.look(second * S, now);
        assert_eq!(
            (out.state.page.as_str(), at(&out).1),
            (page, why.to_string()),
            "at {second} s"
        );
    }
}

#[test]
fn a_page_chosen_since_is_not_taken_back() {
    let mut pages = Pages::new(setup(rules()));
    let on = values(&[("game.running", json!(true))]);
    pages.look(0, &on);
    pages.look(3 * S, &on);
    pages.choose(4 * S, "music", Why::Key);
    let out = pages.look(10 * S, &Values::new());
    assert_eq!(at(&out), ("music", "key".to_string()));
}

#[test]
fn a_touch_makes_the_rules_wait_and_each_touch_anew() {
    let mut pages = Pages::new(setup(rules()));
    let on = values(&[("game.running", json!(true))]);
    pages.look(0, &on);
    let out = pages.touch(2 * S);
    assert_eq!(out.state.wait_until, Some(2 * S + 5 * MIN));
    assert_eq!(pages.touch(60 * S).state.wait_until, Some(60 * S + 5 * MIN));
    // held for much longer than 3 s, but the finger came
    assert_eq!(at(&pages.look(100 * S, &on)).0, "home");
    // over: what holds takes over
    let out = pages.look(60 * S + 5 * MIN, &on);
    assert_eq!(at(&out), ("game", "rule:gaming".to_string()));
    assert_eq!(out.state.wait_until, None);
}

#[test]
fn a_finger_that_goes_elsewhere_stays_there_while_the_rules_wait() {
    let mut pages = Pages::new(setup(rules()));
    let on = values(&[("game.running", json!(true))]);
    pages.look(0, &on);
    pages.look(3 * S, &on);
    assert_eq!(
        at(&pages.choose(10 * S, "pc", Why::Touch)),
        ("pc", "touch".to_string())
    );
    assert_eq!(
        at(&pages.look(11 * S, &values(&[("media.playing", json!(true))]))).0,
        "pc"
    );
    assert_eq!(
        at(&pages.look(20 * S, &values(&[("media.playing", json!(true))]))).0,
        "pc"
    );
    let out = pages.look(10 * S + 5 * MIN, &values(&[("media.playing", json!(true))]));
    assert_eq!(at(&out), ("music", "rule:playing".to_string()));
}

#[test]
fn a_tap_on_the_mark_ends_the_wait_at_once() {
    let mut pages = Pages::new(setup(rules()));
    let on = values(&[("game.running", json!(true))]);
    pages.look(0, &on);
    pages.touch(5 * S);
    assert_eq!(at(&pages.look(10 * S, &on)).0, "home");
    let out = pages.end_wait(11 * S, &on);
    assert_eq!(at(&out), ("game", "rule:gaming".to_string()));
    assert_eq!(out.state.wait_until, None);
}

#[test]
fn a_lock_holds_until_it_is_undone_over_everything_but_an_alerts_go() {
    let mut pages = Pages::new(setup(rules()));
    let on = values(&[("game.running", json!(true))]);
    pages.look(0, &on);
    assert!(pages.lock(S, true).state.locked);
    assert_eq!(at(&pages.look(10 * S, &on)).0, "home");
    assert_eq!(at(&pages.choose(11 * S, "pc", Why::Touch)).0, "home");
    // far past any wait
    assert_eq!(at(&pages.look(60 * MIN, &on)).0, "home");
    assert_eq!(
        at(&pages.alert_go(61 * MIN, "hot", "pc", false)),
        ("pc", "alert".to_string())
    );
    // over, without `back`: its page stays, and the rules wait for a new winner
    assert_eq!(
        at(&pages.alert_over(62 * MIN, "hot")),
        ("pc", "key".to_string())
    );
    pages.lock(62 * MIN, false);
    assert_eq!(at(&pages.look(62 * MIN, &on)).0, "game");
}

#[test]
fn the_go_of_an_alert_gives_the_page_back_when_it_is_over_or_seen() {
    let mut pages = Pages::new(setup(json!([])));
    pages.choose(0, "music", Why::Key);
    assert_eq!(
        at(&pages.alert_go(S, "hot", "pc", true)),
        ("pc", "alert".to_string())
    );
    assert_eq!(
        at(&pages.alert_over(5 * S, "hot")),
        // given back as it was: chosen by a key
        ("music", "key".to_string())
    );
    // an alert that does not come back leaves the page
    pages.alert_go(6 * S, "cold", "pc", false);
    assert_eq!(at(&pages.alert_over(7 * S, "cold")).0, "pc");
}

#[test]
fn an_alert_is_not_given_back_when_somebody_touched_meanwhile() {
    let mut pages = Pages::new(setup(json!([])));
    pages.alert_go(S, "hot", "pc", true);
    pages.choose(2 * S, "music", Why::Touch);
    assert_eq!(at(&pages.alert_over(5 * S, "hot")).0, "music");
    pages.alert_go(6 * S, "hot", "pc", true);
    pages.touch(7 * S);
    assert_eq!(at(&pages.alert_over(8 * S, "hot")).0, "pc");
}

#[test]
fn two_alerts_that_go_give_back_the_first_page_once_the_last_is_over() {
    let mut pages = Pages::new(setup(json!([])));
    pages.alert_go(S, "a", "game", true);
    pages.alert_go(2 * S, "b", "pc", true);
    assert_eq!(at(&pages.alert_over(3 * S, "a")).0, "pc");
    assert_eq!(at(&pages.alert_over(4 * S, "b")).0, "home");
}

#[test]
fn a_page_that_is_gone_becomes_the_first_page_and_a_rule_keeps_its_time() {
    let mut pages = Pages::new(setup(rules()));
    pages.choose(0, "pc", Why::Touch);
    let on = values(&[("game.running", json!(true))]);
    pages.look(10 * MIN, &on);
    let mut changed = setup(rules());
    changed.pages = vec!["game".into(), "music".into()];
    let out = pages.replace(changed, 10 * MIN + S);
    assert_eq!(at(&out), ("game", "start".to_string()));
    // the rule has held since 10 min: 3 s are over by now, though the screen changed in between
    let out = pages.look(10 * MIN + 3 * S, &on);
    assert_eq!(at(&out), ("game", "rule:gaming".to_string()));
    // a rule whose `when` is another has to hold again
    let mut other = setup(json!([{ "id": "gaming", "when": "game.other", "page": "music" }]));
    other.pages = vec!["home".into(), "music".into()];
    pages.replace(other, 20 * MIN);
    let on = values(&[("game.other", json!(true))]);
    assert_eq!(at(&pages.look(20 * MIN, &on)).0, "home");
    assert_eq!(at(&pages.look(20 * MIN + 3 * S, &on)).0, "music");
}

#[test]
fn a_display_that_has_its_page_always_shows_it_and_one_without_rules_has_none() {
    let mut fixed = setup(rules());
    fixed.fixed = Some("pc".into());
    let mut pages = Pages::new(fixed);
    let on = values(&[("game.running", json!(true))]);
    assert_eq!(at(&pages.look(0, &on)).0, "pc");
    assert_eq!(at(&pages.look(10 * S, &on)).0, "pc");
    assert_eq!(at(&pages.choose(11 * S, "music", Why::Touch)).0, "pc");
    assert_eq!(at(&pages.alert_go(12 * S, "hot", "music", false)).0, "pc");

    let mut none = setup(rules());
    none.rules_on = false;
    let mut pages = Pages::new(none);
    assert_eq!(at(&pages.look(10 * S, &on)).0, "home");
    assert_eq!(pages.look(10 * S, &on).next, None);
}

#[test]
fn it_says_when_it_wants_to_be_asked_again() {
    let mut pages = Pages::new(setup(rules()));
    let on = values(&[("game.running", json!(true))]);
    assert_eq!(pages.look(10 * S, &Values::new()).next, None);
    assert_eq!(pages.look(10 * S, &on).next, Some(13 * S));
    assert_eq!(pages.look(13 * S, &on).next, None);
    let out = pages.touch(14 * S);
    assert_eq!(out.next, Some(14 * S + 5 * MIN));
    assert_eq!(pages.names(), ["game.running", "media.playing"]);
}

#[test]
fn a_rule_that_is_off_or_names_a_page_that_is_not_there_never_wins() {
    let rules = json!([
        { "id": "a", "when": "game.running", "page": "game", "off": true },
        { "id": "b", "when": "game.running", "page": "nowhere", "for": 0 },
        { "id": "c", "when": "game.running", "page": "music", "for": 0 },
    ]);
    let mut pages = Pages::new(setup(rules));
    let on = values(&[("game.running", json!(true))]);
    assert_eq!(at(&pages.look(0, &on)), ("music", "rule:c".to_string()));
}

#[test]
fn a_screen_without_pages_does_not_panic() {
    let mut pages = Pages::new(Setup::new(vec![], vec![]));
    assert_eq!(at(&pages.look(0, &Values::new())).0, "");
    assert_eq!(at(&pages.choose(S, "x", Why::Touch)).0, "");
}

#[test]
fn a_rule_that_ends_after_an_alerts_go_leads_back_to_the_page_before_the_rule() {
    let mut pages = Pages::new(setup(rules()));
    let on = values(&[("game.running", json!(true))]);
    pages.look(0, &on);
    assert_eq!(
        at(&pages.look(3 * S, &on)),
        ("game", "rule:gaming".to_string())
    );
    assert_eq!(
        at(&pages.alert_go(4 * S, "hot", "pc", true)),
        ("pc", "alert".to_string())
    );
    // the alert is over: the rule is as it was
    assert_eq!(
        at(&pages.alert_over(5 * S, "hot")),
        ("game", "rule:gaming".to_string())
    );
    // and when it ends, the page before it
    assert_eq!(
        at(&pages.look(6 * S, &Values::new())),
        ("home", "start".to_string())
    );
    // the page before the first rule does not stay behind for the next rule
    pages.alert_go(7 * S, "cold", "pc", false);
    let playing = values(&[("media.playing", json!(true))]);
    pages.look(8 * S, &playing);
    assert_eq!(
        at(&pages.look(9 * S, &playing)),
        // the rule begins under the alert, which keeps the page
        ("pc", "alert".to_string())
    );
    // the alert has the page: the rule that ends changes what lies under it
    assert_eq!(
        at(&pages.look(10 * S, &Values::new())),
        ("pc", "alert".to_string())
    );
    assert_eq!(
        at(&pages.alert_over(11 * S, "cold")),
        ("pc", "key".to_string())
    );
}

#[test]
fn what_the_rules_say_while_an_alert_has_the_page_comes_after_it() {
    let mut pages = Pages::new(setup(rules()));
    let on = values(&[("game.running", json!(true))]);
    pages.look(0, &on);
    pages.look(3 * S, &on);
    pages.alert_go(4 * S, "hot", "pc", true);
    assert_eq!(
        at(&pages.look(5 * S, &Values::new())),
        ("pc", "alert".to_string())
    );
    assert_eq!(
        at(&pages.alert_over(6 * S, "hot")),
        ("home", "start".to_string())
    );
    // The same for a rule that begins meanwhile, and what it leads back to.
    pages.alert_go(7 * S, "hot", "pc", true);
    pages.look(8 * S, &on);
    assert_eq!(at(&pages.look(11 * S, &on)).0, "pc");
    assert_eq!(
        at(&pages.alert_over(12 * S, "hot")),
        ("game", "rule:gaming".to_string())
    );
    assert_eq!(at(&pages.look(13 * S, &Values::new())).0, "home");
}

#[test]
fn replacing_the_screen_keeps_the_page_before_a_rule_while_the_rule_applies() {
    let mut pages = Pages::new(setup(rules()));
    pages.choose(0, "pc", Why::Touch);
    let on = values(&[("game.running", json!(true))]);
    pages.look(6 * MIN, &on);
    assert_eq!(at(&pages.look(6 * MIN + 3 * S, &on)).0, "game");
    pages.alert_go(6 * MIN + 4 * S, "hot", "music", true);
    pages.replace(setup(rules()), 6 * MIN + 5 * S);
    assert_eq!(
        at(&pages.look(6 * MIN + 6 * S, &Values::new())),
        ("music", "alert".to_string())
    );
    assert_eq!(
        at(&pages.alert_over(6 * MIN + 7 * S, "hot")),
        ("pc", "start".to_string())
    );
    // the page before is gone from the screen: the first page
    let mut pages = Pages::new(setup(rules()));
    pages.choose(0, "pc", Why::Touch);
    pages.look(6 * MIN, &on);
    pages.look(6 * MIN + 3 * S, &on);
    let mut fewer = setup(rules());
    fewer.pages = vec!["home".into(), "game".into()];
    pages.replace(fewer, 6 * MIN + 4 * S);
    assert_eq!(
        at(&pages.look(6 * MIN + 5 * S, &Values::new())),
        ("home", "start".to_string())
    );
}

#[test]
fn rules_that_are_off_or_off_for_the_display_keep_no_time_they_have_held() {
    let on = values(&[("game.running", json!(true))]);
    let mut pages = Pages::new(setup(rules()));
    pages.look(0, &on);
    // switched off for the display, a long while
    let mut none = setup(rules());
    none.rules_on = false;
    pages.replace(none, 50 * S);
    pages.look(60 * S, &on);
    pages.replace(setup(rules()), 100 * S);
    assert_eq!(at(&pages.look(100 * S, &on)).0, "home");
    assert_eq!(at(&pages.look(103 * S, &on)).0, "game");

    // the rule itself off
    let mut pages = Pages::new(setup(rules()));
    pages.look(0, &on);
    let mut off = rules();
    off[0]["off"] = json!(true);
    pages.replace(setup(off), 2 * S);
    pages.look(3 * S, &on);
    pages.replace(setup(rules()), 4 * S);
    assert_eq!(at(&pages.look(4 * S, &on)).0, "home");
    assert_eq!(at(&pages.look(7 * S, &on)).0, "game");
}

#[test]
fn alerts_that_have_the_page_are_a_list_the_last_open_one_is_shown() {
    // two alerts, one with back; over in both orders
    for order in [["a", "b"], ["b", "a"]] {
        let mut pages = Pages::new(setup(rules()));
        pages.choose(0, "music", Why::Key);
        assert_eq!(at(&pages.alert_go(S, "a", "pc", true)).0, "pc");
        assert_eq!(at(&pages.alert_go(2 * S, "b", "game", false)).0, "game");
        let out = pages.alert_over(3 * S, order[0]);
        let want_page = if order[0] == "a" { "game" } else { "pc" };
        assert_eq!(at(&out), (want_page, "alert".to_string()));
        let out = pages.alert_over(4 * S, order[1]);
        if order[1] == "a" {
            // the last one has `back`: what lies under it
            assert_eq!(at(&out), ("music", "key".to_string()), "{order:?}");
        } else {
            // the last one has none: its page stays, as if a key had chosen it
            assert_eq!(at(&out), ("game", "key".to_string()), "{order:?}");
        }
        // over twice is nothing
        assert!(!pages.alert_over(5 * S, order[1]).changed);
    }
}

#[test]
fn a_touch_or_a_chosen_page_empties_the_list() {
    let mut pages = Pages::new(setup(json!([])));
    pages.alert_go(S, "a", "pc", true);
    pages.alert_go(2 * S, "b", "game", true);
    assert_eq!(at(&pages.touch(3 * S)), ("game", "touch".to_string()));
    assert_eq!(
        at(&pages.alert_over(4 * S, "b")),
        ("game", "touch".to_string())
    );
    assert_eq!(
        at(&pages.alert_over(5 * S, "a")),
        ("game", "touch".to_string())
    );
    pages.alert_go(6 * S, "c", "pc", true);
    assert_eq!(at(&pages.choose(7 * S, "music", Why::Touch)).0, "music");
    assert_eq!(at(&pages.alert_over(8 * S, "c")).0, "music");
}

#[test]
fn the_rules_change_only_what_lies_under_the_alerts_and_a_page_left_by_one_is_not_pulled_away() {
    let mut pages = Pages::new(setup(rules()));
    let game = values(&[("game.running", json!(true))]);
    pages.look(0, &game);
    assert_eq!(
        at(&pages.look(3 * S, &game)),
        ("game", "rule:gaming".to_string())
    );
    pages.alert_go(4 * S, "a", "pc", false);
    // the game ends while the alert is open, and music begins: the page shown is the alert's
    let music = values(&[("media.playing", json!(true))]);
    pages.look(5 * S, &music);
    assert_eq!(at(&pages.look(6 * S, &music)), ("pc", "alert".to_string()));
    // the alert is over, without back: its page stays, and the rule that applied meanwhile doesn't pull it away
    let out = pages.alert_over(7 * S, "a");
    assert_eq!(at(&out), ("pc", "key".to_string()));
    assert_eq!(out.state.wait_until, None);
    assert_eq!(at(&pages.look(8 * S, &music)), ("pc", "key".to_string()));
    assert_eq!(
        at(&pages.look(9 * S, &Values::new())),
        ("pc", "key".to_string())
    );
    // a new winner does
    assert_eq!(at(&pages.look(10 * S, &game)), ("pc", "key".to_string()));
    assert_eq!(
        at(&pages.look(13 * S, &game)),
        ("game", "rule:gaming".to_string())
    );
    assert_eq!(
        at(&pages.look(14 * S, &Values::new())),
        ("pc", "start".to_string())
    );
}

#[test]
fn editing_the_winning_rule_changes_its_target_and_removing_it_returns_home() {
    let mut pages = Pages::new(setup(rules()));
    pages.choose(0, "pc", Why::Key);
    let on = values(&[("game.running", json!(true))]);
    pages.look(6 * MIN, &on);
    assert_eq!(at(&pages.look(6 * MIN + 3 * S, &on)).0, "game");
    let mut edited = rules();
    edited[0]["page"] = json!("music");
    pages.replace(setup(edited), 7 * MIN);
    assert_eq!(at(&pages.look(7 * MIN, &on)).0, "music");
    pages.replace(setup(json!([])), 8 * MIN);
    assert_eq!(at(&pages.look(8 * MIN, &on)).0, "pc");
}

#[test]
fn a_rule_decided_only_as_long_as_it_is_there_and_shows_that_page() {
    let on = values(&[("game.running", json!(true))]);
    let to =
        |page: &str| json!([{ "id": "gaming", "when": "game.running", "page": page, "for": 0 }]);
    let hold: [fn(&mut Pages); 2] = [
        |pages| drop(pages.touch(S)),
        |pages| drop(pages.lock(S, true)),
    ];
    for hold in hold {
        let mut pages = Pages::new(setup(to("game")));
        pages.look(0, &on);
        hold(&mut pages);
        assert_eq!(pages.decided(), Some("gaming"));
        // Another page, gone, and another rule with its id: the display stays where it is, and no rule put it there.
        for rules in [to("music"), json!([]), to("pc")] {
            pages.replace(setup(rules), 2 * S);
            assert_eq!(pages.look(2 * S, &on).state.page, "game");
            assert_eq!(pages.decided(), None);
        }
        pages.alert_go(3 * S, "hot", "home", true);
        assert_eq!(pages.decided(), None, "under an alert");
        pages.replace(setup(to("game")), 4 * S);
        assert_eq!(pages.decided(), Some("gaming"), "as it was");
    }
}
