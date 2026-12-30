//! The logic with files of its own and values that are made up, at moments that are given to it.
mod world;

use super::brain::{Brain, left_in, names_of};
use super::files::Files;
use super::time::{Clock, Time};
use super::*;
use crate::clock;
use crate::values::known::Known;
use serde_json::json;
use sidegrid_sources::{Host, Reading, Source};
use std::collections::BTreeSet;
use std::time::Instant;
use world::{Late, World, timer};

/// A brain on the files of a world, at given moments.
struct Desk<'a> {
    world: &'a World,
    files: Files,
    brain: Brain,
    known: Known,
    clock: Clock,
    began: Instant,
}

/// What the PC's clock says when it begins.
const WALL: u64 = 1_800_000_000_000;

impl<'a> Desk<'a> {
    fn new(world: &'a World) -> Self {
        let (files, began) = (world.files(), Instant::now());
        let mut clock = Clock::start_at(began, WALL);
        let time = clock.time_at(began, WALL, 720);
        let mut desk = Self {
            world,
            brain: Brain::new(files.found.clone(), Default::default(), time),
            files,
            known: Known::default(),
            clock,
            began,
        };
        let found = &desk.files.found;
        desk.known
            .read_with(names_of(found), &left_in(found), &world.parts.values);
        desk
    }

    fn time(&mut self, after: Duration, minute: u32) -> Time {
        let wall = WALL + after.as_millis() as u64;
        self.clock.time_at(self.began + after, wall, minute)
    }

    /// What the display is told so long after it began, at this minute of the day.
    fn at(&mut self, after: Duration, minute: u32) -> Told {
        self.known.look(&self.world.parts.values);
        let time = self.time(after, minute);
        self.brain.look(&self.known, time).told.remove(0).1
    }

    /// The files are read again.
    fn saved(&mut self, after: Duration) -> Told {
        self.files.look(&self.brain.needs(), true);
        let time = self.time(after, 720);
        let found = self.files.found.clone();
        self.brain.set(found, &self.known, time);
        self.at(after, 720)
    }

    fn act(&mut self, act: Act) -> Result<(), No> {
        let time = self.time(Duration::from_secs(1), 720);
        self.brain.act(Some("desk"), &[act], &self.known, time)
    }
}

fn event<'a>(told: &'a Told, name: &str) -> &'a Value {
    let found = told.events.iter().find(|(n, _)| *n == name);
    &found.expect("it is always told").1
}

fn page(told: &Told) -> &str {
    event(told, "page")["page"].as_str().expect("a page")
}

fn shows(told: &Told) -> &str {
    told.screen.as_ref().map_or("", |screen| &screen.name)
}

fn alert(id: &str, when: &Value) -> Value {
    json!({ "id": id, "title": id, "severity": "danger", "when": when, "look": { "seconds": 0 } })
}

#[test]
fn the_time_that_the_pc_sleeps_does_not_count() {
    let world = World::new("sleep", &timer());
    world.display(&json!({}));
    let mut late = alert("late", &json!({ "value": "timer.state", "is": "running" }));
    late["for"] = 60.into();
    world.alerts(&Value::Null, &json!([late]));
    world.timer("running");
    let mut desk = Desk::new(&world);
    let seconds = Duration::from_secs;
    desk.at(Duration::ZERO, 720);
    desk.at(seconds(30), 720);
    // Asleep for eight hours, 30 seconds after it began to hold.
    let woke = seconds(30) + seconds(8 * 3600);
    for (after, begun) in [(0, 0), (29, 0), (31, 1)] {
        desk.at(woke + seconds(after), 720);
        let time = desk.time(woke + seconds(after), 720);
        let open = desk.brain.open(time);
        assert_eq!(open.len(), begun, "{after} seconds after it woke");
        if begun > 0 {
            let since = WALL + (woke + seconds(after)).as_millis() as u64;
            assert_eq!(open[0]["since"], since, "by the PC's clock it is now");
        }
    }
}

/// In March the clock goes from 01:59 to 03:00: the quiet hours end then, and not an hour later.
#[test]
fn quiet_hours_go_by_the_clock_on_the_wall() {
    let world = World::new("quiet", &timer());
    world.display(&json!({ "island": false }));
    let when = json!({ "value": "timer.state", "is": "running" });
    let quiet = json!({ "from": "22:00", "to": "02:30" });
    let mut night = alert("night", &when);
    // What is dangerous comes at night too.
    night["severity"] = "warning".into();
    world.alerts(&quiet, &json!([night]));
    world.timer("running");
    let mut desk = Desk::new(&world);
    let minute = Duration::from_secs(60);
    let told = desk.at(Duration::ZERO, 119);
    assert!(event(&told, "alert").get("show").is_none(), "it is quiet");
    let told = desk.at(minute, 180);
    assert_eq!(event(&told, "alert")["show"]["alert"], "night");
    // In October it is 02:59 and then 02:00 again: what comes in that second hour is quiet again.
    world.timer("off");
    desk.at(minute * 2, 179);
    world.timer("running");
    let told = desk.at(minute * 3, 120);
    assert!(event(&told, "alert").get("show").is_none());
}

#[test]
fn a_display_shows_a_screen_as_long_as_there_is_one() {
    let world = World::new("gone", &timer());
    for id in ["first", "own", "other"] {
        world.screen(id, id, &json!([]));
    }
    world.display(&json!({ "screen": "mine/own" }));
    let mut desk = Desk::new(&world);
    let second = Duration::from_secs(1);
    assert_eq!(shows(&desk.at(Duration::ZERO, 720)), "mine/own");
    let page_two = Act::Page {
        page: "two".into(),
        key: true,
    };
    assert_eq!(desk.act(page_two.clone()), Ok(()));

    // Saved while it is shown: the same page of what is there now.
    let before = desk.at(second, 720);
    world.screen("own", "Another title", &json!([]));
    let told = desk.saved(second * 2);
    assert_eq!((shows(&told), page(&told)), ("mine/own", "two"));
    assert_ne!(told.version, before.version);

    // Another one, chosen in the studio.
    world.display(&json!({ "screen": "mine/other" }));
    let told = desk.saved(second * 3);
    assert_eq!((shows(&told), page(&told)), ("mine/other", "one"));

    // One that somebody chose goes, then its own, then all of them.
    desk.files.look(&BTreeSet::from(["mine/own".into()]), true);
    let (time, found) = (desk.time(second * 4, 720), desk.files.found.clone());
    desk.brain.set(found, &desk.known, time);
    assert_eq!(desk.act(Act::Screen(Some("mine/own".into()))), Ok(()));
    assert_eq!(shows(&desk.at(second * 5, 720)), "mine/own");
    for (gone, left) in [
        ("own", "mine/other"),
        ("other", "mine/first"),
        ("first", "sidegrid/starter"),
    ] {
        std::fs::remove_dir_all(world.root.join("mine/screens").join(gone)).expect("removed");
        let told = desk.saved(second * 6);
        assert_eq!(shows(&told), left, "without {gone}");
        assert!(!page(&told).is_empty());
    }

    // Nobody turns the page of a display that shows one only, or that is locked.
    assert_eq!(desk.act(Act::Lock(None)), Ok(()));
    assert_eq!(desk.act(Act::Next), Err(No::Locked));
    assert_eq!(desk.act(page_two.clone()), Err(No::Missing));
    world.screen("own", "own", &json!([]));
    world.display(&json!({ "screen": "mine/own", "page": "three" }));
    assert_eq!(page(&desk.saved(second * 7)), "three");
    assert_eq!(desk.act(page_two), Err(No::Fixed));
}

/// It goes back by itself to where the rules have it by then, and a finger on it doesn't have them wait.
#[test]
fn a_page_that_is_tried_out_changes_nothing_for_after_it() {
    let world = World::new("tried", &timer());
    world.display(&json!({ "screen": "mine/desk" }));
    let when = json!({ "value": "timer.state", "is": "running" });
    let rules = json!([{ "id": "runs", "when": when, "page": "three", "for": 0 }]);
    world.screen("desk", "Desk", &rules);
    let mut desk = Desk::new(&world);
    let second = Duration::from_secs(1);
    let tries = |page: &str| Act::Try {
        screen: "mine/desk".into(),
        page: page.into(),
    };
    assert_eq!(desk.act(tries("none")), Err(No::Missing));
    assert_eq!(desk.act(tries("two")), Ok(()));
    assert_eq!(desk.act(Act::Touch), Ok(()));
    world.timer("running");
    let told = desk.at(second * 30, 720);
    assert_eq!(page(&told), "two");
    let note = event(&told, "alert")["show"]["id"]
        .as_str()
        .expect("a note");
    let told = desk.at(second * 32, 720);
    assert_eq!(page(&told), "three");
    assert!(event(&told, "alert").get("show").is_none());

    // A press on what it says ends it too, and that of another time doesn't.
    assert_eq!(desk.act(tries("two")), Ok(()));
    assert_eq!(
        desk.act(Act::Seen(note.replace("tried", "none"))),
        Err(No::Missing)
    );
    let told = desk.at(second * 2, 720);
    let note = event(&told, "alert")["show"]["id"]
        .as_str()
        .expect("a note");
    assert_eq!(desk.act(Act::Seen(note.into())), Ok(()));
    assert_eq!(page(&desk.at(second * 30, 720)), "three");
}

/// A button for it has its mark by this, and the mark goes by itself when the time is up.
#[test]
fn a_display_knows_whether_the_alerts_are_muted() {
    let world = World::new("muted", &timer());
    world.display(&json!({}));
    let mut desk = Desk::new(&world);
    let mut muted = |act: Option<Act>, second| {
        if let Some(act) = act {
            assert_eq!(desk.act(act), Ok(()));
        }
        let told = desk.at(Duration::from_secs(second), 720);
        let own = told.own.iter().find(|(name, _)| *name == "screen.muted");
        own.map(|(_, value)| value.clone())
    };
    assert_eq!(muted(None, 1), Some(json!(false)));
    assert_eq!(muted(Some(Act::TurnMute(None)), 2), Some(json!(true)));
    assert_eq!(muted(Some(Act::TurnMute(None)), 2), Some(json!(false)));
    assert_eq!(muted(Some(Act::Mute(Some(1.0))), 2), Some(json!(true)));
    assert_eq!(muted(None, 62), Some(json!(false)));
}

/// Nobody could get it back from the display otherwise.
#[test]
fn a_touch_lights_a_display_that_is_all_dark() {
    let world = World::new("dark", &timer());
    let second = Duration::from_secs(1);
    let bright = |told: &Told| event(told, "power")["brightness"].as_f64();
    for (own, lit) in [(json!({ "brightness": 60 }), 60.0), (json!({}), 100.0)] {
        world.display(&own);
        let mut desk = Desk::new(&world);
        assert_eq!(desk.act(Act::Dim(0.0)), Ok(()));
        assert_eq!(bright(&desk.at(second, 720)), Some(0.0));
        assert_eq!(desk.act(Act::Touch), Ok(()));
        assert_eq!(bright(&desk.at(second, 720)), Some(lit));
        // One that is only dim stays so.
        assert_eq!(desk.act(Act::Dim(5.0)), Ok(()));
        assert_eq!(desk.act(Act::Touch), Ok(()));
        assert_eq!(bright(&desk.at(second, 720)), Some(5.0));
    }
    world.display(&json!({ "brightness": 0 }));
    let mut desk = Desk::new(&world);
    assert_eq!(bright(&desk.at(second, 720)), Some(0.0));
    assert_eq!(desk.act(Act::Touch), Ok(()));
    assert_eq!(bright(&desk.at(second, 720)), Some(100.0));
    // What the user sets ends what it was made for now.
    world.display(&json!({ "brightness": 30 }));
    assert_eq!(bright(&desk.saved(second)), Some(30.0));
}

/// What only a page knows is not decided by, whoever wrote it: also not when it would hold as long as nothing is known.
#[test]
fn a_rule_that_asks_what_only_a_page_knows_never_holds() {
    let world = World::new("undecided", &timer());
    world.display(&json!({ "screen": "mine/desk" }));
    let rule = |id: &str, when: Value| json!({ "id": id, "when": when, "page": "two", "for": 0 });
    let rules = json!([
        rule("locked", json!("!screen.locked")),
        rule("top", json!({ "value": "cpu.load@max", "missing": true }))
    ]);
    world.screen("desk", "Desk", &rules);
    let when = json!({ "value": "screen.brightness", "missing": true });
    world.alerts(&Value::Null, &json!([alert("dim", &when)]));
    let told = Desk::new(&world).at(Duration::ZERO, 720);
    assert_eq!(page(&told), "one");
    assert!(event(&told, "alert").get("show").is_none());
}

/// The next of a screen is said until it is over, and that it is over once, whatever the screen that is shown meanwhile. Not those that
/// are off or that were over long before.
#[test]
fn an_island_says_what_a_countdown_on_its_screen_says() {
    let world = World::new("countdown", &timer());
    world.display(&json!({ "screen": "mine/desk" }));
    let at = |seconds: u64| clock::iso_here(WALL / 1000 + seconds)[..16].to_string();
    // The first full minute after it began.
    let ends = 60 - WALL / 1000 % 60;
    let card = |id: &str, name: &str, at: &str| {
        let settings = json!({ "name": name, "at": at });
        json!({ "id": id, "widget": "sidegrid/countdown", "at": [0, 0, 1, 1], "settings": settings })
    };
    let mut off = card("off", "Off", &at(ends));
    off["off"] = true.into();
    let cards = json!([
        card("later", "Later", &at(ends + 3600)),
        card("soon", "Soon", &at(ends)),
        card("past", "Past", "2020-01-01T00:00"),
        card("none", "None", ""),
        off,
    ]);
    let rail_off = |id: &str| {
        let mut on_it = card(id, id, &at(ends + 1800));
        on_it.as_object_mut().expect("an object").remove("at");
        json!({ "id": format!("rail-{id}"), "edge": "left", "size": 200, "rail": [on_it], "off": true })
    };
    let rules = json!([
        { "id": "over", "title": "Over", "when": "countdown.over", "show": "{countdown.over}" },
        { "id": "next", "title": "Next", "when": "countdown.next", "show": "{countdown.next}" }
    ]);
    world.put(
        "mine/screens/desk/screen.json",
        &json!({
            "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 },
            "grid": { "columns": 4, "rows": 2 }, "theme": "sidegrid/classic",
            "pages": [{ "id": "one", "title": "One", "cards": cards }], "island": { "rules": rules },
            "pinned": [rail_off("hidden")]
        }),
    );
    let mut desk = Desk::new(&world);
    let mut says = |seconds: u64| {
        let told = desk.at(Duration::from_secs(seconds), 720);
        let show = event(&told, "island")["show"].clone();
        let value = show["text"]["values"][0]["value"].as_str();
        format!(
            "{} {}",
            show["id"].as_str().unwrap_or("-"),
            value.unwrap_or("-")
        )
    };
    assert_eq!(says(0), "next Soon");
    assert_eq!(says(ends - 1), "next Soon");
    assert_eq!(says(ends), "over Soon");
    assert_eq!(says(ends + 29), "over Soon");
    assert_eq!(says(ends + 30), "next Later");
}

/// Runs it all as the server does, and gives what the display is told once this is so.
async fn until(logic: &Logic, what: &str, is_so: impl Fn(&Told) -> bool) -> Arc<Told> {
    let mut told = logic.hear("desk").expect("the display");
    let found = tokio::time::timeout(Duration::from_secs(10), told.wait_for(|t| is_so(t))).await;
    Arc::clone(&found.expect(what).expect("it runs"))
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_decided_before_the_sources_have_said_something() {
    let late: Vec<Arc<dyn Source>> = vec![Arc::new(Late(Duration::from_millis(1500), "running"))];
    let world = World::new("start", &late);
    world.display(&json!({ "screen": "mine/desk" }));
    let missing = json!({ "value": "timer.state", "missing": true });
    let running = json!({ "value": "timer.state", "is": "running" });
    let rule = |id: &str, when: &Value, page: &str| json!({ "id": id, "when": when, "page": page, "for": 0 });
    let rules = json!([
        rule("unknown", &json!("!timer.state"), "two"),
        rule("runs", &running, "three")
    ]);
    world.screen("desk", "Desk", &rules);
    world.alerts(&Value::Null, &json!([alert("missing", &missing)]));

    let (logic, stop) = (Arc::new(Logic::default()), Stop::default());
    let sources = crate::values::run::Sources::start(late, &world.parts.values).expect("started");
    let began = Instant::now();
    let ran = Arc::clone(&logic)
        .begin(world.parts.clone(), stop.clone())
        .await;
    let told = logic.told("desk").expect("it is there at once");
    assert_eq!((shows(&told), page(&told)), ("mine/desk", "one"));
    let first = until(&logic, "a page", |t| page(t) != "one").await;
    assert_eq!(page(&first), "three");
    assert!(
        began.elapsed() < Duration::from_secs(4),
        "it isn't waited for longer"
    );
    assert!(logic.alerts().history.is_empty());
    stop.begin();
    ran.await.expect("it ends");
    tokio::task::spawn_blocking(|| sources.stop())
        .await
        .expect("stopped");
}

/// What was open is over after a restart when it isn't so any more, and comes once when it is. What was said stays, and what can't be
/// read is put aside.
#[tokio::test(flavor = "multi_thread")]
async fn after_a_restart_an_alert_comes_only_when_it_still_holds() {
    let mut world = World::new("restart", &timer());
    let when = |state: &str| json!({ "value": "timer.state", "is": state });
    let alerts = json!([
        alert("runs", &when("running")),
        alert("done", &when("done"))
    ]);
    let shown = |told: &Told| event(told, "alert")["show"]["alert"].clone();
    for (state, comes, rows) in [("running", "runs", 1), ("done", "done", 2)] {
        world.display(&json!({ "island": false }));
        world.alerts(&Value::Null, &alerts);
        world.timer(state);
        let (logic, stop) = (Arc::new(Logic::default()), Stop::default());
        let ran = Arc::clone(&logic)
            .begin(world.parts.clone(), stop.clone())
            .await;
        until(&logic, comes, |told| shown(told) == comes).await;
        let history = logic.alerts().history;
        assert_eq!((history.len(), &history[0]["alert"]), (rows, &json!(comes)));
        if rows == 2 {
            assert_eq!(history[1]["why"], "stopped");
        }
        assert_eq!(logic.alerts().open.len(), 1);
        stop.begin();
        ran.await.expect("it ends");
        // Another server on the same folder.
        let root = std::mem::take(&mut world.root);
        world = World::on(root, &timer());
    }

    let file = world.root.join("state/alert-history.json");
    std::fs::write(&file, "{ \"format\": 1, \"rows\": [").expect("written");
    assert_eq!(
        history::read(&world.parts.store).map(|rows| rows.len()),
        Some(0)
    );
    assert!(!file.exists());
    let aside = world.parts.store.aside();
    assert_eq!(aside[0].file, "state/alert-history.json");
}

/// The task breaks while two alerts are open, one of which somebody has seen. None of it is lost, and nothing comes a second time.
#[tokio::test(flavor = "multi_thread")]
async fn alerts_go_on_when_the_logic_begins_again() {
    let world = World::new("again", &timer());
    world.display(&json!({}));
    let running = json!({ "value": "timer.state", "is": "running" });
    world.alerts(
        &Value::Null,
        &json!([alert("runs", &running), alert("seen", &running)]),
    );
    world.timer("running");
    let (logic, stop) = (Arc::new(Logic::default()), Stop::default());
    let begin = async || {
        let run = Run::begin(Arc::clone(&logic), world.parts.clone()).await;
        run.expect("it begins")
    };
    let first = tokio::spawn(begin().await.until(stop.clone()));
    let row = |alert: &str| {
        let history = logic.alerts().history;
        let mut found = history.iter().filter(|row| row["alert"] == alert);
        let row = found.next().expect("a line").clone();
        assert!(found.next().is_none(), "one line for {alert}");
        row
    };
    until(&logic, "both", |_| logic.alerts().open.len() == 2).await;
    let id = |alert: &str| {
        let open = logic.alerts().open;
        let found = open.iter().find(|open| open["alert"] == alert);
        found.expect("it is open")["id"]
            .as_str()
            .expect("an id")
            .to_string()
    };
    let seen = logic.act(None, Act::Seen(id("seen"))).await;
    assert_eq!(seen, Ok(()));
    let before = [row("runs"), row("seen")];

    // On the disk soon, and not only when the server stops. When it was written just before, on a slow PC, that is five seconds later.
    let file = world.root.join("state/alert-history.json");
    let began = Instant::now();
    let written = || {
        let text = std::fs::read(&file).unwrap_or_default();
        let found: Value = serde_json::from_slice(&text).unwrap_or_default();
        let rows = found["rows"].as_array().cloned().unwrap_or_default();
        rows.iter().any(|row| !row["seen"].is_null())
    };
    while !written() {
        assert!(
            began.elapsed() < Duration::from_secs(9),
            "it is written soon"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    first.abort();
    assert!(first.await.is_err());
    let second = tokio::spawn(begin().await.until(stop.clone()));
    until(&logic, "the open one", |_| logic.alerts().open.len() == 1).await;
    assert_eq!([row("runs"), row("seen")], before);
    assert_eq!(logic.alerts().open[0]["alert"], "runs");

    // It broke again, and what was open was over when it was back.
    second.abort();
    assert!(second.await.is_err());
    world.timer("off");
    let third = tokio::spawn(begin().await.until(stop.clone()));
    assert_eq!(row("runs")["why"], "over");
    assert_eq!(row("seen"), before[1]);
    // From then on it is a new time.
    world.timer("running");
    until(&logic, "both again", |_| logic.alerts().open.len() == 2).await;
    assert_eq!(logic.alerts().history.len(), 4);
    stop.begin();
    third.await.expect("it ends");
}

#[tokio::test(start_paused = true)]
async fn whoever_saved_is_told_when_the_displays_are_not() {
    let logic = Logic::default();
    assert!(!logic.saved().await, "nothing runs that could tell them");
}

#[tokio::test]
async fn the_next_look_at_the_files_counts_from_the_end_of_the_last() {
    let mut reading = super::run::Beside::new();
    let began = Instant::now();
    reading.begin(|| std::thread::sleep(Duration::from_millis(200)));
    assert!(!reading.is_free());
    assert!(reading.done().await.is_some() && reading.is_free());
    assert!(reading.ended.duration_since(began) >= Duration::from_millis(200));
}

/// Each screen of a display has a lock of its own, and another one starts without.
#[test]
fn a_lock_waits_for_its_screen() {
    let world = World::new("locks", &timer());
    for id in ["own", "other"] {
        world.screen(id, id, &json!([]));
    }
    world.display(&json!({ "screen": "mine/own" }));
    let mut desk = Desk::new(&world);
    let second = Duration::from_secs(1);
    let two = Act::Page {
        page: "two".into(),
        key: true,
    };
    let to = |name: &str| Act::Screen(Some(name.into()));
    let is_locked = |told: &Told| event(told, "page")["locked"] == true;
    assert_eq!(desk.act(two.clone()), Ok(()));
    assert_eq!(desk.act(Act::Lock(None)), Ok(()));
    desk.files
        .look(&BTreeSet::from(["mine/other".into()]), true);
    let (time, found) = (desk.time(second, 720), desk.files.found.clone());
    desk.brain.set(found, &desk.known, time);
    assert_eq!(desk.act(to("mine/other")), Ok(()));
    assert!(!is_locked(&desk.at(second * 2, 720)));
    assert_eq!(desk.act(Act::Next), Ok(()));
    assert_eq!(desk.act(to("mine/own")), Ok(()));
    let told = desk.at(second * 3, 720);
    assert_eq!((page(&told), is_locked(&told)), ("two", true));
    let kept = json!({ "desk": { "mine/own": "two" } });
    assert_eq!(json!(desk.brain.locks()), kept);
    assert_eq!(desk.act(two), Err(No::Locked));
    assert_eq!(desk.act(Act::Lock(None)), Ok(()));
    assert!(desk.brain.locks().is_empty());
}

/// A processor that was at 95 degrees twice in the last five minutes, for 20 seconds, and once for only three.
#[test]
fn an_alert_that_is_not_saved_says_when_it_would_have_come() {
    let world = World::new("past", &timer());
    let end = crate::clock::millis() / 1000 * 1000;
    let hot = |ago: u64| matches!(ago, 220..240 | 150..153 | 40..60);
    for ago in (0..=400).rev() {
        let temp = if hot(ago) { 95.0 } else { 60.0 };
        let reading = ("cpu.temp".into(), Some(temp));
        world.readings.record(end - ago * 1000, &[reading]);
    }
    let look = |when: Value| {
        let alert =
            json!({ "id": "hot", "title": "Hot", "severity": "danger", "for": 10, "when": when });
        let alert = serde_json::from_value(alert).expect("an alert");
        past(alert, &Value::Null, &world.parts.values, &world.readings)
    };
    let said = look(json!({ "value": "cpu.temp", "above": 85 }));
    // 10 seconds after each began.
    assert_eq!(said["times"], json!([end - 229_000, end - 49_000]));
    let from = said["to"].as_u64().map(|to| to - 300_000);
    assert_eq!(said["from"].as_u64(), from);
    let said = look(json!({ "value": "timer.state", "is": "running" }));
    assert_eq!(
        (&said["times"], &said["without"]),
        (&Value::Null, &json!(["timer.state"]))
    );
}

/// What somebody tries out, however often, takes no serious alert out of the history.
#[test]
fn trying_out_pushes_no_alert_out_of_the_history() {
    let world = World::new("tests", &timer());
    world.display(&json!({}));
    let running = json!({ "value": "timer.state", "is": "running" });
    world.alerts(&Value::Null, &json!([alert("runs", &running)]));
    world.timer("running");
    let mut desk = Desk::new(&world);
    desk.at(Duration::ZERO, 720);
    let mut kept = history::History::new(Some(Vec::new()));
    let time = desk.time(Duration::from_secs(1), 720);
    kept.follow(desk.brain.history(), time);
    assert_eq!(desk.act(Act::SeenAll), Ok(()));
    for _ in 0..250 {
        assert_eq!(desk.act(Act::Test("runs".into())), Ok(()));
        kept.follow(desk.brain.history(), time);
    }
    let rows = kept.rows();
    let real: Vec<_> = rows.iter().filter(|row| row["test"] == false).collect();
    assert_eq!((rows.len(), real.len()), (11, 1));
    assert!(real[0]["seen"].is_number());
}

/// A card can't write what stands in braces, so a row of it has no text then: neither for a value nor for the time.
#[test]
fn a_row_of_an_alert_has_no_braces_in_it() {
    let world = World::new("braces", &timer());
    world.display(&json!({}));
    let running = json!({ "value": "timer.state", "is": "running" });
    let with = |id: &str, text: &str| {
        let mut one = alert(id, &running);
        one["text"] = text.into();
        one
    };
    let all = [with("time", "Since {now:clock}"), with("plain", "It runs")];
    world.alerts(&Value::Null, &json!(all));
    world.timer("running");
    let mut desk = Desk::new(&world);
    desk.at(Duration::ZERO, 720);
    let mut kept = history::History::new(Some(Vec::new()));
    let time = desk.time(Duration::from_secs(1), 720);
    kept.follow(desk.brain.history(), time);
    for rows in [desk.brain.rows(time), kept.shown()] {
        let mut texts: Vec<_> = rows.iter().filter_map(|row| row["text"].as_str()).collect();
        texts.sort_unstable();
        assert_eq!((rows.len(), texts), (2, vec!["It runs"]));
    }
}

/// The one that is named changes only for one that uses clearly more. Every display with the card is told that one, and may still not read
/// the list; what is on the island names none, and has nothing read.
#[test]
fn a_card_names_the_program_that_uses_the_most() {
    let world = World::new("most", &timer());
    world.display(&json!({ "screen": "mine/bare" }));
    world.screen("bare", "Bare", &json!([]));
    world.screen("island", "Island", &json!([]));
    let file = "mine/screens/island/screen.json";
    let text = std::fs::read_to_string(world.root.join(file)).expect("there");
    let mut screen: Value = serde_json::from_str(&text).expect("JSON");
    screen["island"] = json!({});
    world.put(file, &screen);
    let mut full = alert("full", &json!({ "value": "mem.load", "above": 80 }));
    full["text"] = "My own words".into();
    world.alerts(&Value::Null, &json!([full]));
    let programs = |alpha: f64, beta: f64| {
        let row = |name: &str, memory: f64| json!({ "name": name, "cpu": 1, "memory": memory });
        let rows = vec![row("Alpha", alpha), row("Beta", beta)];
        let load = Reading::new("mem.load", 90);
        let values = &world.parts.values;
        values.publish("timer", vec![load, Reading::new("programs", rows)]);
    };
    programs(5e9, 4e9);
    let mut desk = Desk::new(&world);
    let named = |told: &Told| event(told, "alert")["show"]["most"]["values"][0]["value"].clone();
    let at = |desk: &mut Desk, second| desk.at(Duration::from_secs(second), 720);
    assert_eq!(
        named(&at(&mut desk, 1)),
        Value::Null,
        "nobody reads them yet"
    );
    assert!(desk.brain.asks_programs());
    let names = vec!["mem.load".into(), "programs".into()];
    desk.known.read(names, &world.parts.values);
    assert_eq!(named(&at(&mut desk, 2)), "Alpha");
    programs(5e9, 5.2e9);
    assert_eq!(named(&at(&mut desk, 4)), "Alpha", "about the same");
    programs(5e9, 9e9);
    let told = at(&mut desk, 6);
    assert_eq!(named(&told), "Beta");
    assert_eq!(
        event(&told, "alert")["show"]["text"]["template"],
        "My own words"
    );
    assert!(
        !json!(desk.brain.open(desk.clock.time()))
            .to_string()
            .contains("Beta")
    );

    let sent = event(&told, "alert").to_string();
    assert!(!sent.contains("Alpha"), "only the one name: {sent}");
    assert!(!told.may.value("programs"));
    let list = crate::values::pattern::Pattern::Name("programs".into());
    assert!(!told.may.ask(&list), "the list itself is not for it");

    world.display(&json!({ "screen": "mine/island" }));
    let told = desk.saved(Duration::from_secs(8));
    assert_eq!(shows(&told), "mine/island");
    assert_eq!(event(&told, "island")["show"]["from"], "alert");
    assert!(!json!(told.events).to_string().contains("Beta"));
    assert!(!desk.brain.asks_programs());
}
