//! How long something has been there, in days this server has seen. A clock that jumps years ahead counts as one day, so it takes
//! nothing away.
use super::disk;
use crate::clock;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const FILE: &str = "state/days.json";
/// What is thrown away or put aside is there for this many days.
const KEPT: u64 = 30;
/// Within one run, a day is at least this long, whatever the clock says.
const SHORTEST: Duration = Duration::from_secs(20 * 3600);

#[derive(Default, Serialize, Deserialize)]
struct Days {
    /// The date of the last one, such as 20260131.
    date: String,
    count: u64,
    /// What is waiting to go, by its path: the day it was first seen, and when it was written.
    seen: BTreeMap<String, (u64, u64)>,
}

/// In seconds since 1970. 0: nobody can say.
pub fn written(path: &Path) -> u64 {
    let modified = std::fs::metadata(path).and_then(|m| m.modified());
    let since = modified
        .ok()
        .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok());
    since.map_or(0, |d| d.as_secs())
}

/// Goes on to `date` when it is another day.
fn turn(days: &mut Days, date: &str) {
    if days.date.as_str() < date {
        days.count += 1;
    }
    days.date = date.to_string();
}

/// Those of these files and folders that have been there for 30 days. One that was written again counts from then on.
pub fn over(root: &Path, all: Vec<PathBuf>) -> Vec<PathBuf> {
    static TURNED: Mutex<Option<Instant>> = Mutex::new(None);
    let file = root.join(FILE);
    let read = disk::read(root, &file).ok().flatten();
    let mut days: Days = read
        .and_then(|json| serde_json::from_slice(&json).ok())
        .unwrap_or_default();
    {
        let mut turned = TURNED.lock().unwrap_or_else(PoisonError::into_inner);
        if turned.is_none_or(|t| t.elapsed() >= SHORTEST) {
            turn(&mut days, &clock::stamp(clock::now())[..8]);
            *turned = Some(Instant::now());
        }
    }
    let over = sort(root, &mut days, all);
    let kept = serde_json::to_vec(&days).map(|json| disk::write(root, &file, &json));
    // Days that can't be counted don't pass.
    if matches!(kept, Ok(Ok(()))) {
        over
    } else {
        Vec::new()
    }
}

fn sort(root: &Path, days: &mut Days, all: Vec<PathBuf>) -> Vec<PathBuf> {
    let before = std::mem::take(&mut days.seen);
    let mut over = Vec::new();
    for path in all {
        let name = path.strip_prefix(root).unwrap_or(&path);
        let name = name.to_string_lossy().replace('\\', "/");
        let now = written(&path);
        let seen = before.get(&name).filter(|(_, at)| *at == now);
        let day = seen.map_or(days.count, |(day, _)| *day);
        days.seen.insert(name, (day, now));
        if days.count.saturating_sub(day) >= KEPT {
            over.push(path);
        }
    }
    over
}

#[test]
fn a_clock_that_jumps_takes_nothing_away() {
    let root = std::env::temp_dir().join(format!("sidegrid-days-{}", std::process::id()));
    let path = root.join("state/trash/one");
    let mut days = Days::default();
    let mut look = |date: &str| {
        turn(&mut days, date);
        sort(&root, &mut days, vec![path.clone()]).len()
    };
    for date in ["20260101", "20990101", "20260101", "19700101", "20991231"] {
        assert_eq!(look(date), 0, "{date}");
    }
    for day in 1..=27 {
        assert_eq!(look(&format!("210001{day:02}")), 0, "day {day}");
    }
    assert_eq!(
        look("21000128"),
        1,
        "thirty days later: two of the jumps were days too"
    );
}
