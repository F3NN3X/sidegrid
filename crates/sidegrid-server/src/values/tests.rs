//! What a page hears of values that change, grow old and come back.
use super::*;
use crate::displays::Caller;
use crate::displays::may::May;
use crate::http::Writing;
use crate::live;
use crate::logic::told::Told;
use crate::stop::Stop;
use pattern::Asked;
use serde_json::Map;
use sidegrid_formats::screen::{Shown, Uses};
use sidegrid_formats::types::{WireLiveSources, WireLiveValues};
use tokio::sync::watch;

const AT: u64 = 1_000_000;

fn held() -> (Held, Instant) {
    let now = Instant::now();
    let about = Arc::new(About::default());
    (Held::new(about, &["sensor-api", "audio"], now), now)
}

fn listener(held: &Held, names: &[&str]) -> Listener {
    let mut listener = Listener::default();
    let names = Pattern::read_all(names.iter().copied()).expect("names");
    listener.ask(held, Arc::new(names.into()));
    listener
}

fn json(message: Value) -> Value {
    let _: WireLiveValues = serde_json::from_value(message.clone()).expect("as the schema has it");
    message
}

fn ok() -> State {
    State::Ok { note: None }
}

#[test]
fn only_what_is_new_is_told_and_an_old_value_is_empty() {
    let (mut held, now) = held();
    let mut page = listener(&held, &["cpu.*", "mem.load"]);
    let second = Duration::from_secs(1);
    let readings = |load: i64| {
        let one = |name: &str, n: i64| Reading::new(name, n);
        vec![
            one("cpu.load", load),
            one("mem.load", 40),
            one("gpu.load", 3),
        ]
    };
    held.state("sensor-api", ok(), now);
    held.publish("sensor-api", readings(12), now);
    let first = json(page.all(&held, AT, now).values().expect("all"));
    assert_eq!(
        first,
        json!({ "at": AT, "full": true, "set": { "cpu.load": 12, "mem.load": 40 } })
    );
    held.publish("sensor-api", readings(12), now + second);
    assert!(
        page.next(&held, false, AT, now).values().is_none(),
        "the same again is nothing new"
    );
    held.publish("sensor-api", readings(13), now + second);
    let next = json(page.next(&held, false, AT, now).values().expect("news"));
    assert_eq!(next, json!({ "at": AT, "set": { "cpu.load": 13 } }));

    // It stops: the values keep their time, and are empty once they are past it.
    let gone = State::Stopped {
        code: "gone".into(),
        say: "It is gone.".into(),
    };
    held.state("sensor-api", gone, now + second);
    held.age(now + second * 4);
    let late = json(
        page.next(&held, false, AT, now + second * 4)
            .values()
            .expect("news"),
    );
    assert_eq!(
        late,
        json!({ "at": AT, "late": { "cpu.load": AT - 3000, "mem.load": AT - 3000 } })
    );
    held.age(now + second * 12);
    assert!(
        page.next(&held, false, AT, now).values().is_none(),
        "not yet"
    );
    held.age(now + second * 13);
    let empty = json(page.next(&held, false, AT, now).values().expect("news"));
    assert_eq!(empty["set"], json!({ "cpu.load": null, "mem.load": null }));

    // Back with what it had. A value that was only late has to be told again too.
    held.publish("sensor-api", readings(13), now + second * 20);
    page.next(&held, false, AT, now).values();
    held.age(now + second * 24);
    page.next(&held, false, AT, now).values();
    held.fresh("sensor-api", now + second * 25);
    let again = json(page.next(&held, false, AT, now).values().expect("news"));
    assert_eq!(again["set"], json!({ "cpu.load": 13, "mem.load": 40 }));

    // Another name comes whole, and what it had doesn't come again.
    page.ask(
        &held,
        Arc::new(
            Pattern::read_all(["cpu.load", "gpu.load"].into_iter())
                .expect("names")
                .into(),
        ),
    );
    let new = json(page.next(&held, false, AT, now).values().expect("news"));
    assert_eq!(new["set"], json!({ "gpu.load": 3 }));
}

/// Those of a live connection are only told when they change, and its source goes on when it is lost.
#[test]
fn what_nobody_said_anything_new_of_is_still_so_until_it_is_lost() {
    let (mut held, now) = held();
    let second = Duration::from_secs(1);
    let value = |held: &Held| {
        let slot = held.find("sensor-api.temp").expect("a name");
        (slot.value(), slot.late(now).is_some())
    };
    let names = ["temp".to_string()].into_iter().collect();
    let readings = vec![Reading::new("sensor-api.temp", 21)];
    held.state("sensor-api", ok(), now);
    held.publish_for("sensor-api", readings, Some(second * 60), now);
    held.publish_for("sensor-api", Vec::new(), None, now + second);
    held.still("sensor-api", &names, now + second * 50);
    held.age(now + second * 70);
    assert_eq!(value(&held), (json!(21), false));
    held.lose("sensor-api", &names, second * 10, now + second * 71);
    held.age(now + second * 72);
    assert_eq!(
        value(&held),
        (json!(21), false),
        "it may be back in a moment"
    );
    held.age(now + second * 73);
    assert_eq!(value(&held), (json!(21), true));
    held.age(now + second * 81);
    assert_eq!(value(&held), (Value::Null, false));
}

/// As `live.ts` puts them together.
fn put_rows(have: &mut Vec<Value>, change: &Value) {
    let key = change["key"].as_str().expect("a key");
    let none = Map::new();
    let set = change["set"].as_object().unwrap_or(&none);
    let gone = change["gone"].as_array().cloned().unwrap_or_default();
    have.retain(|row| !gone.contains(&row[key]));
    for (name, row) in set {
        match have.iter_mut().find(|r| r[key] == **name) {
            Some(own) => *own = row.clone(),
            None => have.push(row.clone()),
        }
    }
    if let Some(order) = change["order"].as_array() {
        let place = |row: &Value| order.iter().position(|key_of| *key_of == row[key]);
        have.sort_by_key(place);
    }
}

#[test]
fn rows_that_were_missed_make_the_same_list() {
    let (mut held, now) = held();
    let mut often = listener(&held, &["drives"]);
    let mut seldom = listener(&held, &["drives"]);
    let lists: [&[(&str, i64)]; 7] = [
        &[("c", 1), ("d", 2), ("e", 3)],
        &[("c", 1), ("d", 5), ("e", 3)],
        &[("c", 1), ("e", 3)],
        &[("e", 3), ("c", 1), ("f", 9)],
        &[("d", 2), ("f", 9), ("e", 4)],
        &[],
        &[("a", 1), ("f", 9)],
    ];
    let (mut one, mut other) = (Vec::new(), Vec::new());
    for (n, rows) in lists.iter().enumerate() {
        let rows: Vec<Value> = rows
            .iter()
            .map(|(name, load)| json!({ "name": name, "load": load }))
            .collect();
        held.publish(
            "sensor-api",
            vec![Reading::new("drives", rows.clone())],
            now,
        );
        let hear = |page: &mut Listener, have: &mut Vec<Value>| {
            let news = json(page.next(&held, false, AT, now).values().expect("news"));
            match news["set"].get("drives") {
                Some(whole) => *have = whole.as_array().expect("rows").clone(),
                None => put_rows(have, &news["rows"]["drives"]),
            }
            assert_eq!(*have, rows, "{n}");
        };
        hear(&mut often, &mut one);
        if n % 3 == 0 {
            hear(&mut seldom, &mut other);
        }
    }
}

pub(super) fn server(name: &str) -> (Arc<Values>, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("sidegrid-values-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let store = Arc::new(Store::open(&root, "2.0.0"));
    let history = Arc::new(History::open(Arc::clone(&store)));
    (Values::new(store, history, &sidegrid_sources::all()), root)
}

/// The data of the events of this name in what was said.
fn events(said: &[u8], name: &str) -> Vec<Value> {
    let said = String::from_utf8_lossy(said).into_owned();
    let start = format!("event: {name}\ndata: ");
    let of_name = said
        .split("\n\n")
        .filter_map(|e| e.strip_prefix(start.as_str()));
    of_name
        .map(|data| serde_json::from_str(data).expect("JSON"))
        .collect()
}

#[tokio::test(start_paused = true)]
async fn whoever_reads_slowly_gets_one_message_with_all_it_missed() {
    let (values, root) = server("slow");
    let (writing, stop) = (Arc::new(Writing::default()), Stop::default());
    let names = Pattern::read_all(["cpu.load", "audio.spectrum"].into_iter()).expect("names");
    let mut feed = live::connect(
        &values,
        names,
        (Caller::App, None),
        false,
        None,
        (Arc::clone(&writing), 1),
        stop.clone(),
    )
    .expect("room");
    let open = feed.next().await.expect("open");
    let connection = events(&open, "open")[0]["connection"]
        .as_str()
        .expect("an id")
        .to_string();
    let states = events(&open, "sources").remove(0);
    let _: WireLiveSources = serde_json::from_value(states).expect("as the schema has it");
    assert!(values.wanted("audio", "audio.spectrum") && !values.wanted("audio", "audio.devices"));

    let load = |n: i64| values.publish("sensor-api", vec![Reading::new("cpu.load", n)]);
    writing.set(true);
    let reading = tokio::spawn(async move {
        let said = feed.next().await;
        (feed, said)
    });
    for n in 0..50 {
        load(n);
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    assert!(
        !reading.is_finished(),
        "nothing is made for who takes nothing"
    );
    writing.set(false);
    let (mut feed, said) = reading.await.expect("read");
    let said = events(&said.expect("news"), "values");
    assert_eq!(
        (said.len(), &said[0]["set"]),
        (1, &json!({ "cpu.load": 49 }))
    );

    // The meters go out 20 times a second, and the rest 4 times.
    let began = tokio::time::Instant::now();
    let busy = Arc::clone(&values);
    let busy = tokio::spawn(async move {
        for n in 0..i64::MAX {
            let bands: Vec<i64> = vec![n % 100; 32];
            busy.publish("audio", vec![Reading::new("audio.spectrum", bands)]);
            busy.publish("sensor-api", vec![Reading::new("cpu.load", n)]);
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });
    let (mut fast, mut slow) = (0, 0);
    while began.elapsed() < Duration::from_secs(10) {
        for said in events(&feed.next().await.expect("news"), "values") {
            fast += usize::from(said["set"].get("audio.spectrum").is_some());
            slow += usize::from(said["set"].get("cpu.load").is_some());
        }
    }
    busy.abort();
    assert!((150..=205).contains(&fast), "{fast}");
    assert!((30..=42).contains(&slow), "{slow}");

    // Silence: a heartbeat, also while other values change that it doesn't listen to.
    while began.elapsed() < Duration::from_secs(11) {
        let _ = tokio::time::timeout(Duration::from_secs(1), feed.next()).await;
    }
    let (began, other) = (tokio::time::Instant::now(), Arc::clone(&values));
    let other = tokio::spawn(async move {
        for n in 0..i64::MAX {
            other.publish("clock", vec![Reading::new("now", n)]);
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    });
    let beat = events(&feed.next().await.expect("a heartbeat"), "values");
    assert_eq!(beat[0].as_object().expect("an object").len(), 1);
    assert!(began.elapsed() <= Duration::from_secs(10));
    other.abort();

    values
        .connections
        .ask(&connection, &Caller::App, Some(1), Vec::new())
        .ok()
        .expect("taken");
    assert!(!values.wanted("audio", "audio.spectrum"), "at once");
    assert!(
        values
            .connections
            .ask(&connection, &Caller::App, Some(1), Vec::new())
            .is_err()
    );
    stop.begin();
    assert!(feed.next().await.is_none());
    drop(feed);
    assert!(
        values
            .connections
            .ask(&connection, &Caller::App, Some(2), Vec::new())
            .is_err()
    );
    values.history.close();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test(start_paused = true)]
async fn a_dark_display_is_told_the_values_seldom_and_everything_else_at_once() {
    let (values, root) = server("dark");
    let uses = Uses {
        values: ["cpu.load".to_string()].into(),
        ..Uses::default()
    };
    let shown = Shown {
        screen: Value::Null,
        uses,
        widgets: Default::default(),
        themes: Default::default(),
        gone: Default::default(),
        lacks: Default::default(),
    };
    let may = Arc::new(May::of(&shown, &Map::new()));
    let lit = |brightness: u8, page: &str| {
        Arc::new(Told {
            may: Arc::clone(&may),
            events: vec![
                ("page", json!({ "page": page })),
                ("power", json!({ "brightness": brightness })),
            ],
            ..Told::default()
        })
    };
    let (told, hears) = watch::channel(lit(0, "one"));
    let caller = Caller::Display {
        id: "desk".into(),
        key: "key".into(),
    };
    let names = Pattern::read_all(["cpu.load"].into_iter()).expect("names");
    let line = (Arc::new(Writing::default()), 1);
    let stop = Stop::default();
    let mut feed = live::connect(
        &values,
        names,
        (caller, Some(hears)),
        false,
        None,
        line,
        stop,
    )
    .expect("room");
    feed.next().await.expect("open");
    let load = |n: i64| values.publish("sensor-api", vec![Reading::new("cpu.load", n)]);
    let began = tokio::time::Instant::now();

    load(1);
    let said = feed.next().await.expect("news");
    assert_eq!(events(&said, "values")[0]["set"]["cpu.load"], 1);
    assert_eq!(began.elapsed(), Duration::from_secs(4));

    load(2);
    told.send_replace(lit(0, "two"));
    let said = feed.next().await.expect("an event");
    assert_eq!(events(&said, "page")[0]["page"], "two");
    assert!(events(&said, "values").is_empty());
    assert_eq!(began.elapsed(), Duration::from_secs(4), "at once");

    told.send_replace(lit(100, "two"));
    let said = feed.next().await.expect("lit");
    assert_eq!(events(&said, "power")[0]["brightness"], 100);
    assert_eq!(events(&said, "values")[0]["set"]["cpu.load"], 2);
    assert_eq!(began.elapsed(), Duration::from_secs(4), "with it");
    values.history.close();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_services_are_what_they_are_declared_to_be() {
    let (values, root) = server("services");
    let stopped = |code: &str| State::Stopped {
        code: code.into(),
        say: "It says why.".into(),
    };
    values.state("clock", ok());
    values.state("sensor-api", stopped("not-found"));
    values.state("audio", stopped("thread"));
    let now = values.now(
        vec![
            Pattern::Name("services".into()),
            Pattern::Name("services.ok".into()),
        ],
        None,
    );
    let now = json(serde_json::from_slice(&now).expect("JSON"))["set"].clone();
    assert_eq!(now["services.ok"], 1);
    let rows = now["services"].as_array().expect("rows");
    let word = |id: &str| {
        rows.iter()
            .find(|r| r["id"] == id)
            .map(|r| r["state"].clone())
    };
    for (id, state) in [
        ("clock", "ok"),
        ("sensor-api", "off"),
        ("audio", "danger"),
        ("media", "info"),
    ] {
        assert_eq!(word(id), Some(state.into()), "{id}");
    }
    let list = values.list();
    let def = list["values"]
        .as_array()
        .expect("values")
        .iter()
        .find(|v| v["id"] == "services");
    let fields = def.expect("declared")["fields"]
        .as_object()
        .expect("fields")
        .clone();
    for row in rows {
        assert!(
            row.as_object()
                .expect("a row")
                .keys()
                .all(|k| fields.contains_key(k))
        );
    }
    values.history.close();
    let _ = std::fs::remove_dir_all(&root);
}

/// Never comes back to who runs it.
struct Hangs;

impl Source for Hangs {
    fn id(&self) -> &'static str {
        "timer"
    }

    fn declares(&self) -> &'static [&'static str] {
        &["timer"]
    }

    fn run<'a>(&'a self, context: &'a sidegrid_sources::Context) -> sidegrid_sources::Run<'a> {
        Box::pin(async move {
            context.state(ok());
            std::thread::sleep(Duration::from_secs(30));
            Ok(())
        })
    }
}

#[test]
fn a_source_that_hangs_holds_up_no_end() {
    let (values, root) = server("hangs");
    let running = run::Sources::start(vec![Arc::new(Hangs)], &values).expect("started");
    let hangs =
        || values.look(|held, _, _| held.states(0).any(|(id, s)| **id == *"timer" && *s == ok()));
    let began = Instant::now();
    while !hangs() {
        assert!(began.elapsed() < Duration::from_secs(10), "it runs");
        std::thread::sleep(Duration::from_millis(5));
    }
    let began = Instant::now();
    running.stop();
    assert!(
        began.elapsed() < Duration::from_secs(2),
        "{:?}",
        began.elapsed()
    );
    values.history.close();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_source_has_the_name_the_user_gave_it_and_says_when_it_is_hidden() {
    let (values, root) = server("sources");
    let own = json!({ "format": 1, "sources": { "names": { "pc": "My tower" }, "hidden": ["pc", "gone"] } });
    std::fs::create_dir_all(root.join("state")).expect("a folder");
    std::fs::write(root.join("state/settings.json"), own.to_string()).expect("written");
    values.read_settings();
    let list = values.list();
    let source = |id: &str| {
        let all = list["sources"].as_array().expect("sources").iter();
        all.clone().find(|one| one["id"] == id).expect("it").clone()
    };
    assert_eq!(source("pc")["title"], "My tower");
    assert_eq!(source("pc")["given"], "This PC");
    assert_eq!(source("pc")["hidden"], true);
    assert_eq!(source("clock").get("hidden"), None);
    assert_eq!(values.title("pc"), "My tower");
    // What it brings is all there: it is only not offered.
    let values_of = list["values"].as_array().expect("values").iter();
    assert!(values_of.clone().any(|one| one["id"] == "cpu.load"));
    values.history.close();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn only_a_name_or_a_prefix_asks_for_meters() {
    let asked =
        |names: &[&str]| Asked::from(Pattern::read_all(names.iter().copied()).expect("names"));
    let wants = |names: &[&str], pattern: &str| {
        asked(names).names_some(&Pattern::read(pattern).expect("a pattern"))
    };
    assert!(asked(&["*"]).fits("audio.devices") && !wants(&["*"], "audio.devices"));
    assert!(wants(&["*", "audio.devices"], "audio.devices"));
    assert!(wants(&["audio.*"], "audio.devices") && wants(&["audio.devices"], "audio.*"));
    assert!(!wants(&["audio.*", "audio.device"], "audios.devices"));
    for wrong in ["sensors*", "a.*.b", "**", "a b", ""] {
        assert!(Pattern::read(wrong).is_none(), "{wrong}");
    }

    // They come to who asks for all there are, but no more often than the rest.
    let (mut held, now) = held();
    let (mut all, mut one) = (
        listener(&held, &["*"]),
        listener(&held, &["audio.spectrum"]),
    );
    held.publish(
        "audio",
        vec![Reading::new("audio.spectrum", vec![1; 32])],
        now,
    );
    assert!(all.next(&held, true, AT, now).values().is_none() && !all.is_fast());
    assert!(all.next(&held, false, AT, now).values().is_some());
    assert!(one.next(&held, true, AT, now).values().is_some() && one.is_fast());
}

#[test]
fn a_name_that_nobody_needs_makes_room() {
    let (mut held, now) = held();
    held.state("sensor-api", ok(), now);
    let one = |name: String| Reading::new(name, 1);
    let many = (0..20_001).map(|n| one(format!("sensors.a.b{n}")));
    held.publish("sensor-api", many.collect(), now);
    assert!(held.is_full && held.slots().len() == 20_000);
    let mut page = listener(&held, &["sensors.a.b7", "sensors.a.b9"]);
    page.next(&held, false, AT, now);
    let hour = now + Duration::from_secs(3601);
    held.publish("sensor-api", vec![one("sensors.a.b9".into())], hour);
    held.age(hour);
    held.let_go(hour, |name| name == "sensors.a.b7");
    assert!(!held.is_full);
    let names: Vec<&str> = held.slots().iter().map(|s| &*s.name).collect();
    assert_eq!(names, ["sensors.a.b7", "sensors.a.b9"]);
    // A page finds its own again, and the source its last.
    held.fresh("sensor-api", hour);
    let news = json(page.next(&held, false, AT, hour).values().expect("news"));
    assert_eq!(news["set"], json!({ "sensors.a.b7": null }));
}

/// The highest of the last minute, as a page asks for it.
fn highest(values: &Values, name: &str) -> Value {
    assert!(values.has_history(name), "{name}");
    let read = values
        .history
        .read(name, Duration::from_secs(60), values.keep(name), None);
    serde_json::to_value(read).expect("JSON")["max"].clone()
}

#[test]
fn a_row_has_a_history_that_a_new_start_and_a_time_away_leave_alone() {
    let (values, root) = server("rows");
    let drives = |values: &Values, all: &[(&str, i64)]| {
        let row = |(name, load): &(&str, i64)| json!({ "name": name, "load": load, "life": 9 });
        let rows: Vec<Value> = all.iter().map(row).collect();
        values.publish("sensor-api", vec![Reading::new("drives", rows)]);
        // The next reading is of a later millisecond, or it would be the same one.
        let at = clock::millis();
        while clock::millis() == at {
            std::thread::yield_now();
        }
    };
    drives(&values, &[("Disk (C:)", 70), ("Backup", 5)]);
    drives(&values, &[("Backup", 6)]);
    drives(&values, &[("Disk (C:)", 20), ("Backup", 7)]);
    assert_eq!(highest(&values, "drives.disk-c.load"), 70.0);
    assert!(!values.has_history("drives.disk-c.life"));
    assert!(values.has_history("cpu.load") && !values.has_history("cpu.one.cores.a.load"));

    crate::history::Writer::start(Arc::clone(&values.history)).stop();
    drop(values);
    let store = Arc::new(Store::open(&root, "2.0.0"));
    let history = Arc::new(History::open(Arc::clone(&store)));
    let values = Values::new(store, history, &sidegrid_sources::all());
    assert_eq!(highest(&values, "drives.disk-c.load"), 70.0);
    drives(&values, &[("Disk (C:)", 90)]);
    assert_eq!(highest(&values, "drives.disk-c.load"), 90.0);
    assert_eq!(highest(&values, "drives.backup.load"), 7.0);
    // An alert finds the row by the same name as a page.
    let mut known = known::Known::default();
    known.read(vec!["drives.disk-c.load".into()], &values);
    assert_eq!(known.get("drives.disk-c.load"), Some(&json!(90)));
    values.history.close();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn there_is_an_end_to_the_rows_with_a_history() {
    let about = Arc::new(About::default());
    let list = json!({ "type": "list", "key": "id", "fields": {
        "id": { "type": "id" }, "load": { "history": true }, "on": { "type": "bool", "history": true }, "name": { "type": "text" }
    } });
    let values = (0..6).map(|n| (format!("list{n}"), list.clone()));
    let plugin = json!({ "values": values.collect::<Map<_, _>>() });
    let packages = ["acme.one".to_string(), "acme.two".to_string()];
    about.brings(packages.iter().map(|id| (id, &plugin)));
    let now = Instant::now();
    let mut held = Held::new(about, &["sensor-api"], now);
    let mut publish = |source: &str, list: &str, from: usize, count: usize, now: Instant| {
        if !held.has_source(source) {
            held.come(source, now);
        }
        let row = |n: usize| json!({ "id": format!("k{n}"), "load": n, "on": true, "name": "x" });
        let rows: Vec<Value> = (from..from + count).map(row).collect();
        let list = if source == "sensor-api" {
            list.to_string()
        } else {
            format!("{source}.{list}")
        };
        let told = held.publish(source, vec![Reading::new(list, rows)], now);
        let (kept, went): (Vec<_>, Vec<_>) = told.keep.iter().partition(|(_, n)| n.is_some());
        (kept.len(), went.len(), held.pasts.is_full())
    };
    // Two fields of 32 rows, whatever the list has.
    assert_eq!(
        publish("pkg.acme.one.a", "list0", 0, 500, now),
        (64, 0, true)
    );
    // Keys that change all the time: the rows that went have a gap, and their places are taken for a day.
    assert_eq!(
        publish("pkg.acme.one.a", "list0", 500, 500, now),
        (0, 64, true)
    );
    for n in 1..200 {
        assert_eq!(
            publish("pkg.acme.one.a", "list0", n * 1000, 500, now).0,
            0,
            "{n}"
        );
    }
    assert_eq!(
        publish("pkg.acme.one.a", "list0", 0, 9, now),
        (18, 0, false)
    );
    // One plugin has an end, all of them have one, and this PC has its own room beside them.
    assert_eq!(publish("pkg.acme.one.a", "list1", 0, 500, now).0, 64);
    assert_eq!(publish("pkg.acme.one.a", "list2", 0, 500, now).0, 0);
    assert_eq!(publish("pkg.acme.two.a", "list0", 0, 500, now).0, 64);
    assert_eq!(publish("pkg.acme.two.a", "list1", 0, 500, now).0, 0);
    assert_eq!(publish("sensor-api", "gpus", 0, 500, now).0, 32);
    let later = now + Duration::from_secs(24 * 3600);
    assert_eq!(publish("pkg.acme.one.a", "list0", 7000, 500, later).0, 46);
}

#[test]
fn a_plugin_leaves_room_for_the_others_and_for_what_is_read_here() {
    let (mut held, now) = held();
    let mut fill = |source: &str, n: usize| {
        held.come(source, now);
        let names = (0..n).map(|n| Reading::new(format!("{source}.{n}"), 1));
        held.publish_for(source, names.collect(), None, now);
        let own = held.slots().iter().filter(|s| s.name.starts_with(source));
        own.count()
    };
    assert_eq!(fill("pkg.acme.one.a", 3000), 3000);
    assert_eq!(fill("pkg.acme.one.b", 3000), 1000, "it is one plugin");
    let others = ["two", "three", "four"].map(|id| fill(&format!("pkg.acme.{id}.a"), 9000));
    assert_eq!(others, [4000, 2000, 0]);
    let own = (0..9000).map(|n| Reading::new(format!("sensors.{n}"), 1));
    held.publish("sensor-api", own.collect(), now);
    assert_eq!(held.slots().len(), 19_000);
    // What is taken away makes room again.
    held.go("pkg.acme.two.a");
    held.let_go(now, |_| false);
    assert_eq!(held.slots().len(), 15_000);
}

#[test]
fn other_pcs_take_no_place_from_this_one() {
    let (mut held, now) = held();
    held.come("sensors-pc", now);
    let names = |of: &str, n: usize| -> Vec<Reading> {
        let names = (0..n).map(|n| Reading::new(format!("{of}.{n}"), 1));
        names.collect()
    };
    held.publish("sensors-pc", names("sensors-pc.one.x", 9000), now);
    assert!(held.is_full && held.slots().len() == 8000);
    held.publish("sensor-api", names("sensors.x", 20_000), now);
    assert_eq!(held.slots().len(), 28_000);
}

#[test]
fn what_a_value_goes_to_is_read_with_it() {
    let (values, root) = server("tops");
    let plugin =
        json!({ "values": { "done": { "max": "this.all" }, "all": {}, "share": { "max": 100 } } });
    let mut known = known::Known::default();
    let names = [
        "media.position",
        "pkg.acme.box.home.done",
        "pkg.acme.box.home.share",
    ];
    let all: Vec<String> = names.map(String::from).into();
    assert!(known.read_with(all.clone(), &all, &values));
    assert_eq!(known.top(names[1]), None);
    // The package comes only now.
    values
        .about
        .brings([(&"acme.box".to_string(), &plugin)].into_iter());
    assert!(known.read_with(all.clone(), &all, &values));
    assert!(!known.read_with(all.clone(), &all, &values));
    let tops = names.map(|name| known.top(name));
    assert_eq!(
        tops,
        [Some("media.length"), Some("pkg.acme.box.home.all"), None]
    );
    values.publish("media", vec![Reading::new("media.length", 200)]);
    known.look(&values);
    assert_eq!(known.get("media.length"), Some(&json!(200)));
    values.history.close();
    let _ = std::fs::remove_dir_all(&root);
}

/// An update opens a value that was private. What was read before that stays private, also what the old script says after it.
#[test]
fn what_was_private_when_it_was_read_never_reaches_a_remote() {
    const SOURCE: &str = "pkg.acme.box.home";
    let (values, root) = server("opened");
    let brings = |is_private: bool| {
        let def = json!({ "type": "text", "private": is_private });
        let plugin = json!({ "values": { "diary": def, "later": def, "mail.*": def } });
        let own = sidegrid_formats::installed::Brought {
            folder: is_private.to_string(),
            plugin,
            script: String::new(),
        };
        values.brings(&[("acme.box".to_string(), Arc::new(own))].into());
    };
    let says = |name: &str, text: &str| {
        let reading = Reading::new(format!("{SOURCE}.{name}"), text);
        values.publish_for(SOURCE, vec![reading], Duration::from_secs(60));
    };
    let names = ["diary", "later"].map(|name| format!("{SOURCE}.{name}"));
    let asked = Pattern::read_all(names.iter().map(String::as_str)).expect("names");
    let asked = Asked::from(asked);
    let mut reading = live::Reading::default();
    let mut hears = || reading.next(&values, &asked, true);
    let told = |first: Value, second: Value| {
        Some(json!({ "values": { (names[0].clone()): first, (names[1].clone()): second } }))
    };

    let listed = |name: &str| {
        let list = values.list_for_remotes();
        let all = list["values"].as_array().expect("a list");
        let name = format!("{SOURCE}.{name}");
        all.iter().any(|value| value["name"] == *name)
    };

    brings(true);
    values.come(SOURCE, "Home");
    says("diary", "old");
    says("mail.dr-smith", "old");
    assert_eq!(hears(), told(Value::Null, Value::Null));
    brings(false);
    says("diary", "older still");
    says("later", "old");
    assert_eq!(hears(), None);
    values.go(SOURCE);
    assert!(!listed("mail.dr-smith"));
    values.come(SOURCE, "Home");
    assert_eq!(hears(), None);
    assert!(!listed("mail.dr-smith"), "a name can be private too");
    says("mail.team", "new");
    assert!(listed("mail.team") && !listed("mail.dr-smith"));
    says("diary", "new");
    says("later", "new");
    assert_eq!(hears(), told("new".into(), "new".into()));
    values.history.close();
    let _ = std::fs::remove_dir_all(&root);
}

/// A microphone is opened by this, so nothing but a page that names the very one counts.
#[tokio::test]
async fn only_a_page_that_names_the_very_microphone_has_it_seen() {
    const NAME: &str = "audio.microphone.input-a";
    let (values, root) = server("seen");
    let read = |names: &[&str]| Pattern::read_all(names.iter().copied()).expect("names");
    values.stand(Stands::Logic, read(&[NAME]));
    let (writing, stop) = (Arc::new(Writing::default()), Stop::default());
    let who = (Caller::App, None);
    let feed = live::connect(&values, read(&["*"]), who, false, None, (writing, 1), stop);
    let mut feed = feed.expect("room");
    let open = events(&feed.next().await.expect("open"), "open").remove(0);
    let id = open["connection"].as_str().expect("an id");
    for (names, is_seen) in [
        (vec!["*"], false),
        (vec!["audio.*", "audio.microphone.*"], false),
        (vec!["audio.spectrum", "audio.microphone.input-b"], false),
        (vec![NAME], true),
        (vec![], false),
    ] {
        let asked = values.connections.ask(id, &Caller::App, None, read(&names));
        assert!(asked.is_ok());
        assert_eq!(values.seen("audio", NAME), is_seen, "{names:?}");
    }
    values
        .connections
        .ask(id, &Caller::App, None, read(&[NAME]))
        .ok();
    drop(feed);
    assert!(!values.seen("audio", NAME), "the page is gone");
    values.history.close();
    let _ = std::fs::remove_dir_all(&root);
}
