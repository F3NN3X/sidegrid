//! The history with a clock of its own: a day goes by in a moment.
use super::*;
use serde_json::Value;
use sidegrid_formats::types::WireHistory;
use std::cell::Cell;
use std::fs;

/// The first of March 2026, at midnight.
const START: u64 = 1_772_323_200_000;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;
const KEEP: Option<Duration> = Some(Duration::from_secs(12));

fn folder(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("sidegrid-history-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    root
}

/// The history, and a clock that nobody can set.
struct Run {
    history: History,
    went: Cell<Duration>,
}

impl std::ops::Deref for Run {
    type Target = History;

    fn deref(&self) -> &History {
        &self.history
    }
}

impl Run {
    fn write(&self, at: u64, end: bool) {
        self.history.write(at, self.went.get(), end);
    }
}

fn open(root: &std::path::Path) -> Run {
    Run {
        history: History::open(Arc::new(Store::open(root, "2.0.0"))),
        went: Cell::default(),
    }
}

fn load(at: u64, history: &Run, number: Option<f64>) {
    history.record(at, &[("cpu.load".into(), number)]);
}

/// A reading a second, 10 in the first half of each ten seconds and 30 in the second.
fn run(history: &Run, from: u64, to: u64) {
    for at in (from..to).step_by(SECOND as usize) {
        history
            .went
            .set(history.went.get() + Duration::from_secs(1));
        if at % MINUTE == SECOND {
            history.write(at, false);
        }
        let number = if at % STEP < STEP / 2 { 10.0 } else { 30.0 };
        load(at + 7, history, Some(number));
    }
}

fn read(history: &Run, minutes: u64, now: u64) -> WireHistory {
    let read = history.read_at("cpu.load", minutes * MINUTE, now, KEEP);
    let read: Value = serde_json::to_value(read).expect("JSON");
    let times = read["points"].as_array().expect("points");
    let times: Vec<_> = times
        .iter()
        .map(|p| p[0].as_u64().expect("a time"))
        .collect();
    assert!(times.is_sorted_by(|a, b| a < b), "never a time twice");
    assert!(times.len() <= 600, "{}", times.len());
    serde_json::from_value(read).expect("as the schema has it")
}

fn gaps(read: &WireHistory) -> usize {
    read.points.iter().filter(|p| p[2].is_none()).count()
}

#[test]
fn each_span_has_its_points_and_a_new_start_goes_on() {
    let root = folder("tiers");
    let history = open(&root);
    let end = START + 26 * HOUR + 30 * SECOND;
    run(&history, START, end);

    let quarter = read(&history, 15, end);
    assert!((590..=600).contains(&quarter.points.len()));
    let day = read(&history, 24 * 60, end);
    assert!(day.points.len() > 500);
    assert_eq!(day.points[9][1..], [Some(10.0), Some(20.0), Some(30.0)]);
    let month = read(&history, 30 * 24 * 60, end);
    assert_eq!(
        (month.min, month.mean, month.max),
        (Some(10.0), Some(20.0), Some(30.0))
    );
    for span in [&quarter, &day, &month] {
        assert_eq!(gaps(span), 0);
    }

    history.write(end, true);
    drop(history);
    let history = open(&root);
    assert!((590..=600).contains(&read(&history, 15, end).points.len()));
    // Off for an hour: a gap, and the minute it stopped in has both halves.
    run(&history, end + 10 * SECOND, end + 20 * SECOND);
    run(&history, end + HOUR, end + HOUR + 5 * MINUTE);
    let day = read(&history, 120, end + HOUR + 5 * MINUTE);
    assert_eq!(gaps(&day), 1);

    history.clear().expect("cleared");
    let nothing = read(&history, 120, end + HOUR + 5 * MINUTE);
    assert_eq!((nothing.points.len(), nothing.max), (0, None));
    history.close();
    let _ = fs::remove_dir_all(&root);
}

/// Readings from elsewhere go before what was measured and never over it, what is missing in them stays missing, and nobody else's change.
#[test]
fn older_readings_go_only_before_the_first_own_one() {
    let root = folder("earlier");
    let history = open(&root);
    let now = START + 40 * DAY;
    // Another value has the whole time, and this one begins ten minutes ago.
    let other = |at: u64| history.record(at, &[("gpu.load".into(), Some(70.0))]);
    (now - 2 * HOUR..now - 10 * MINUTE)
        .step_by(STEP as usize)
        .for_each(other);
    history.write(now - 10 * MINUTE, false);
    run(&history, now - 10 * MINUTE, now);
    history.write(now, false);
    let own = read(&history, 9, now);
    let others = |history: &Run| {
        let read = history.read_at("gpu.load", DAY, now, KEEP);
        serde_json::to_value(read).expect("JSON")
    };
    let before = others(&history);

    // Every five minutes for 35 days, also where there are own ones, but for an hour that nobody knows and a time that is said to be none.
    let hole = now - 6 * HOUR..now - 5 * HOUR;
    let none = now - 3 * HOUR;
    let times = (now - 35 * DAY..now).step_by(FIVE as usize);
    let times = times.filter(|at| !hole.contains(at));
    let earlier = |names: &[&str]| -> Vec<Earlier> {
        let readings = times
            .clone()
            .map(|at| (at, (at != none).then_some(50.0_f32)));
        let readings: Vec<_> = readings.collect();
        let one = |name: &&str| Earlier {
            name: (*name).into(),
            readings: readings.clone(),
        };
        names.iter().map(one).collect()
    };
    let give = |names: &[&str], may: bool| {
        let holds = Duration::from_millis(FIVE);
        history.hand_over_at("cpu", &earlier(names), holds, (now, &|| may))
    };
    assert!(give(&["cpu.load"], false).is_err());
    assert_eq!(read(&history, 24 * 60, now).max, own.max);
    // One that nothing is measured of gets none.
    let handed = give(&["cpu.load", "cpu.gone"], true).expect("kept");
    assert_eq!((handed.known, handed.left.len()), (1, 1));
    assert!(
        history
            .read_at("cpu.gone", DAY, now, KEEP)
            .points
            .is_empty()
    );
    assert_eq!(others(&history), before);
    assert_eq!(read(&history, 9, now).points, own.points);
    let day = read(&history, 24 * 60, now);
    assert_eq!((gaps(&day), day.min, day.max), (2, Some(10.0), Some(50.0)));
    assert!(day.points.len() > 500);
    let month = read(&history, 30 * 24 * 60, now);
    assert_eq!((gaps(&month), month.max), (0, Some(50.0)));
    assert!(month.points.len() > 500);

    // A second time changes nothing, and taking the value's history away takes these too.
    let again = give(&["cpu.load"], true).expect("kept");
    assert_eq!((again.known, again.left.len()), (1, 1));
    assert_eq!(read(&history, 24 * 60, now).points, day.points);
    history
        .forget(&|name| name == "cpu.load")
        .expect("forgotten");
    assert!(read(&history, 24 * 60, now).points.is_empty());
    assert_eq!(others(&history), before);
    history.close();
    let _ = fs::remove_dir_all(&root);
}

/// The five minutes that a value began in are written as one step soon after, and older readings still go up to the first own one.
#[test]
fn older_readings_go_up_to_the_first_own_one_also_when_that_is_written() {
    let root = folder("joined");
    let history = open(&root);
    let first = START + 4 * MINUTE + 50 * SECOND;
    let now = START + 5 * MINUTE + 20 * SECOND;
    run(&history, first, now);
    history.write(now, false);
    let all = [Earlier {
        name: "cpu.load".into(),
        readings: vec![(START - 20 * MINUTE, Some(50.0))],
    }];
    let handed = history.hand_over_at("cpu", &all, Duration::from_secs(3600), (now, &|| true));
    assert_eq!(handed.expect("kept").known, 1);
    let steps = history.tens("cpu.load", START, first);
    assert_eq!(steps.iter().filter(|step| step.mean == 50.0).count(), 29);
    history.close();
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn one_value_is_forgotten_and_the_others_keep_theirs() {
    let root = folder("forget");
    let history = open(&root);
    let end = START + 12 * MINUTE;
    let both = |history: &Run, from: u64, to: u64| {
        for at in (from..to).step_by(SECOND as usize) {
            history.record(
                at,
                &[
                    ("cpu.load".into(), Some(10.0)),
                    ("gpu.load".into(), Some(70.0)),
                ],
            );
        }
    };
    let max = |history: &Run, name: &str, now: u64| {
        let read = history.read_at(name, DAY, now, KEEP);
        serde_json::to_value(read).expect("JSON")["max"].clone()
    };
    both(&history, START, end);
    history.write(end, true);
    drop(history);

    // Some of it is on the disk now, and some only in memory.
    let history = open(&root);
    both(&history, end, end + MINUTE);
    let now = end + MINUTE;
    let kept = history.read_at("gpu.load", DAY, now, KEEP);
    history
        .forget(&|name| name == "cpu.load")
        .expect("forgotten");
    assert_eq!(max(&history, "cpu.load", now), Value::Null);
    let still = history.read_at("gpu.load", DAY, now, KEEP);
    let json = |read| serde_json::to_value(read).expect("JSON");
    assert_eq!(json(still), json(kept));

    // Its number is free for another one, which has nothing of it. And it comes back from nowhere.
    history.record(now, &[("mem.load".into(), Some(30.0))]);
    history.write(now + MINUTE, true);
    drop(history);
    let history = open(&root);
    let now = now + MINUTE;
    assert_eq!(max(&history, "cpu.load", now), Value::Null);
    assert_eq!(max(&history, "gpu.load", now), 70.0);
    assert_eq!(max(&history, "mem.load", now), 30.0);
    history.close();
    let _ = fs::remove_dir_all(&root);
}

/// The readings of a time, as they are told while the clock is right.
fn told(history: &Run, minutes: u64, now: u64) -> Vec<Vec<Option<f64>>> {
    let points = read(history, minutes, now).points;
    points.iter().map(|p| p.to_vec()).collect()
}

/// How many rows a table has that are of this time.
fn rows(root: &std::path::Path, table: &str, from: u64, to: u64) -> u64 {
    let db = rusqlite::Connection::open(root.join(FILE)).expect("open");
    let count = format!("SELECT count(*) FROM {table} WHERE start >= ? AND start < ?");
    let count = db.query_row(&count, [from as i64, to as i64], |row| row.get::<_, i64>(0));
    count.expect("a number") as u64
}

#[test]
fn a_clock_that_is_wrong_for_a_while_takes_nothing_away() {
    let root = folder("clock");
    let history = open(&root);
    let now = START + 26 * HOUR;
    run(&history, START, now);
    let (day, month) = (
        told(&history, 24 * 60, now),
        told(&history, 30 * 24 * 60, now),
    );
    let real = || rows(&root, "tens", START, now) + rows(&root, "fives", START, now);
    let before = real();

    // A year ahead for ten minutes, and back in January for an hour.
    let year = now + 365 * DAY;
    run(&history, year, year + 10 * MINUTE);
    assert!(
        before - real() <= 20,
        "only the oldest go, as they would have"
    );
    let back = now + 10 * MINUTE;
    run(&history, back, back + MINUTE);
    let quarter = read(&history, 15, back + MINUTE);
    assert_eq!(gaps(&quarter), 1);
    assert!(
        quarter.points.len() > 180,
        "the readings from before are there"
    );
    let january = START - 50 * DAY;
    run(&history, january, january + HOUR);
    assert!(before - real() <= 20);
    let later = back + 61 * MINUTE;
    run(&history, later, later + MINUTE);

    // What was told then is told now, but for what is past the span by now.
    let after = told(&history, 24 * 60, later + MINUTE);
    let still: Vec<_> = day.iter().filter(|p| p[0] >= after[1][0]).collect();
    assert!(still.len() > 500);
    assert!(
        still
            .iter()
            .all(|p| after.contains(p) || p[0] == day.last().expect("some")[0])
    );
    let after = told(&history, 30 * 24 * 60, later + MINUTE);
    assert!(month[1..month.len() - 1].iter().all(|p| after.contains(p)));
    assert!(after.iter().all(|p| p[0] <= Some((later + MINUTE) as f64)));

    // Months behind for more than a day, evenly: nothing real goes, however right that clock looks.
    let end = later + 25 * HOUR;
    run(&history, later + MINUTE, end);
    let real = |table| rows(&root, table, START, end);
    let before = (real("tens"), real("fives"));
    run(&history, january + 2 * HOUR, january + 28 * HOUR);
    assert_eq!((real("tens"), real("fives")), before);

    // What lies less than a day ahead goes once the clock went on evenly for a day. What lies a year ahead is hidden, and bounded.
    let ahead = end + 30 * HOUR;
    run(&history, ahead, ahead + 10 * MINUTE);
    assert!(rows(&root, "tens", ahead, year) > 0);
    run(&history, end + MINUTE, end + 26 * HOUR);
    assert_eq!(rows(&root, "tens", ahead, year), 0);
    assert!(rows(&root, "tens", year, u64::MAX / 4) <= 11);
    assert!(
        rows(&root, "tens", 0, u64::MAX / 4) <= 2 * (24 * 60 + 11),
        "it is bounded"
    );
    history.close();
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_new_start_within_ten_seconds_keeps_what_is_read_after_it() {
    let root = folder("quick");
    let history = open(&root);
    load(START + SECOND, &history, Some(10.0));
    history.write(START + 2 * SECOND, true);
    drop(history);
    let history = open(&root);
    load(START + 7 * SECOND, &history, Some(90.0));
    // Before it is written, and after.
    let now = START + 2 * MINUTE;
    for _ in 0..2 {
        let hour = read(&history, 60, now);
        assert_eq!(
            (hour.min, hour.mean, hour.max),
            (Some(10.0), Some(50.0), Some(90.0))
        );
        history.write(now, false);
    }
    history.close();
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_clock_that_is_put_back_never_says_a_time_twice() {
    let root = folder("back");
    let history = open(&root);
    let now = START + 2 * HOUR;
    run(&history, START, now);
    // A little: nothing until it is past where it was.
    run(&history, now - 5 * MINUTE, now + MINUTE);
    assert_eq!(gaps(&read(&history, 180, now + MINUTE)), 0);
    // An hour: what was written first stays, and what lies ahead isn't told.
    let back = START + HOUR + 30 * SECOND;
    for at in (back..back + 10 * MINUTE).step_by(SECOND as usize) {
        load(at, &history, Some(99.0));
    }
    history.write(back + 10 * MINUTE, false);
    let after = read(&history, 180, back + 10 * MINUTE);
    assert_eq!((after.max, gaps(&after)), (Some(30.0), 0));
    let last = after.points.last().expect("points")[0].expect("a time");
    assert!(last <= (back + 10 * MINUTE) as f64);
    // Not set at all: nothing is kept.
    load(1000, &history, Some(99.0));
    history.write(1000, false);
    assert_eq!(read(&history, 180, back + 10 * MINUTE).max, Some(30.0));
    history.close();
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_broken_database_makes_room_and_one_that_cannot_be_written_only_says_so() {
    let root = folder("broken");
    fs::create_dir_all(root.join("state")).expect("made");
    for _ in 0..5 {
        fs::write(root.join(FILE), [b'x'; 9000]).expect("written");
        let history = open(&root);
        assert_eq!(history.store.aside()[0].file, FILE);
        assert!(history.store.notes().is_empty());
        history.close();
    }
    let history = open(&root);
    assert_eq!(history.store.aside().len(), 3);
    drop(history);

    // A folder is where the file should be.
    fs::remove_file(root.join(FILE)).expect("closed");
    fs::create_dir(root.join(FILE)).expect("made");
    let history = open(&root);
    run(&history, START, START + 5 * MINUTE);
    assert_eq!(history.store.notes().len(), 1);
    assert!(history.clear().is_err());
    assert_eq!(read(&history, 15, START + 5 * MINUTE).max, Some(30.0));
    // It goes on by itself, with what waited.
    fs::remove_dir(root.join(FILE)).expect("away");
    run(&history, START + 5 * MINUTE, START + 7 * MINUTE);
    assert!(history.store.notes().is_empty());
    assert_eq!(gaps(&read(&history, 60, START + 7 * MINUTE)), 0);

    // Another program holds it: reading goes on, and an end doesn't wait for it.
    let other = rusqlite::Connection::open(root.join(FILE)).expect("open");
    other.execute_batch("BEGIN IMMEDIATE").expect("held");
    let began = Instant::now();
    assert_eq!(read(&history, 60, START + 7 * MINUTE).max, Some(30.0));
    history.write(START + 7 * MINUTE, true);
    history.close();
    assert!(
        began.elapsed() < Duration::from_secs(1),
        "{:?}",
        began.elapsed()
    );
    assert_eq!(history.store.notes().len(), 1);
    drop(other);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_broken_database_that_cannot_be_moved_is_tried_once_an_hour() {
    use std::os::windows::fs::OpenOptionsExt;
    let root = folder("stuck");
    fs::create_dir_all(root.join("state")).expect("made");
    fs::write(root.join(FILE), [b'x'; 9000]).expect("written");
    // It can be read by everybody, and moved by nobody.
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(3)
        .open(root.join(FILE));
    let held = held.expect("held");
    let history = open(&root);
    assert_eq!(history.store.notes().len(), 1);
    drop(held);
    run(&history, START, START + 30 * MINUTE);
    assert_eq!(history.store.notes().len(), 1);
    run(&history, START + 30 * MINUTE, START + 62 * MINUTE);
    assert!(history.store.notes().is_empty());
    history.close();
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_name_that_says_nothing_leaves_and_there_is_an_end_to_them() {
    let root = folder("names");
    let history = open(&root);
    let many = |from: usize| {
        let names = (from..from + 2001).map(|n| (format!("cpu.load{n}").into(), Some(1.0)));
        names.collect::<Vec<(Arc<str>, _)>>()
    };
    history.record(START, &many(0));
    history.write(START + MINUTE, false);
    assert_eq!(lock(&history.recent).tracks().count(), 2000);
    assert_eq!(history.store.notes().len(), 1);
    for minute in 2..20 {
        history.write(START + minute * MINUTE, false);
    }
    assert_eq!(lock(&history.recent).tracks().count(), 0);
    assert!(history.store.notes().is_empty());
    // Their numbers are free once no row has them.
    let mut kept = lock(&history.kept);
    let db = kept.db.as_mut().expect("open");
    db.tidy_names().expect("tidied");
    assert_eq!(db.names(), 2000);
    db.tidy(START - DAY, true).expect("all of it is ahead");
    db.tidy_names().expect("tidied");
    assert_eq!(db.names(), 0);
    kept.db = None;
    drop(kept);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn the_time_above_a_limit_leaves_out_what_nobody_read() {
    let root = folder("above");
    let history = open(&root);
    assert_eq!(history.above_at("cpu.load", (DAY, START), KEEP, 50.0), None);
    let write = |from: u64, minutes: u64, number: f64| {
        for at in (from..from + minutes * MINUTE).step_by(SECOND as usize) {
            load(at, &history, Some(number));
        }
        history.write(from + minutes * MINUTE, false);
    };
    // Ten minutes high, an hour in which the PC was off, and ten minutes low.
    write(START, 10, 90.0);
    write(START + 70 * MINUTE, 10, 20.0);
    let now = START + 80 * MINUTE;
    let above = |span, limit| history.above_at("cpu.load", (span, now), KEEP, limit);
    // The last reading is believed for two seconds more than its step.
    assert_eq!(above(DAY, 50.0), Some(602));
    assert_eq!(above(5 * MINUTE, 50.0), Some(0));
    assert_eq!(above(DAY + 1, 50.0), None);
}
