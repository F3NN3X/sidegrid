//! `game.*`, from the frame-rate plugins that Rust Panel and InfoPanel bring: one with PresentMon and one with RTSS each. They say the
//! same by other names.
use super::frames::{EACH, Frames, SPANS};
use super::units::Said;
use super::wire::{Answer, Sensor};
use crate::reading::Reading;
use serde_json::Value;
use std::time::{Duration, Instant};

/// The containers a plugin's readings are in. PresentMon's is believed first: it says more.
const CONTAINERS: [&str; 2] = [".fps.", ".rtss."];
/// The plugins in the order they are believed, by the word in their key.
const PLUGINS: [&str; 2] = ["rustpanel", "infopanel"];
/// What each reading is called: Rust Panel's name, then InfoPanel's.
const FRAMETIME: [&str; 3] = ["frametime", "current frame time", "frame time"];
const LOW: [&str; 3] = ["fps-low-1", "1% low fps", "1% low"];
const WORST: [&str; 2] = ["fps-low-0.1", "0.1% low"];
/// RTSS knows the game's own name.
/// A window's title can change all the time while the game goes on.
const NAME: &str = "game";
const TITLE: [&str; 2] = ["window-title", "windowtitle"];
const LIMIT: [&str; 2] = ["gpu-limit", "gpu limit"];
const MEAN: [&str; 2] = ["fps-avg", "avg-fps"];
const LOWEST: [&str; 2] = ["fps-min", "min-fps"];
const HIGHEST: [&str; 2] = ["fps-max", "max-fps"];
const LATENCY: [&str; 2] = ["display-latency", "display latency"];
/// Only one of the plugins knows these two, so they are taken from any. What the PresentMon ones call `resolution` is the display's.
const API: &str = "graphics-api";
const RESOLUTION: &str = "game-resolution";
const HISTORY: &str = "frametime-history";
const CARD: &str = "gpu-name";
const POWER_LIMIT: [&str; 2] = ["gpu-power-limit", "gpu power limit"];

/// A game that is back within this time was never left: a loading screen, or another window for a moment.
const BREAK: Duration = Duration::from_secs(300);
/// The start of a game was seen when there was none this long before.
const SEEN: Duration = Duration::from_secs(10);

/// What is kept of the game from one answer to the next.
#[derive(Debug, Default)]
pub struct Game {
    name: Option<String>,
    /// Milliseconds since 1970. None: it ran already when it was first looked at.
    since: Option<i64>,
    /// When it was last seen running, and when nothing was.
    running: Option<Instant>,
    idle: Option<Instant>,
    frames: Frames,
    /// One reading a second, for a program that doesn't give every frame.
    seconds: Frames,
    rates: Rates,
}

/// The frame rates of this game since it was first seen, for a plugin that doesn't keep them itself.
#[derive(Debug, Default)]
struct Rates {
    sum: f64,
    count: u32,
    ends: Option<(f64, f64)>,
}

impl Rates {
    fn add(&mut self, rate: f64) {
        self.sum += rate;
        self.count += 1;
        let (low, high) = self.ends.unwrap_or((rate, rate));
        self.ends = Some((low.min(rate), high.max(rate)));
    }

    fn mean(&self) -> Option<f64> {
        (self.count > 0).then(|| (self.sum / f64::from(self.count) * 10.0).round() / 10.0)
    }
}

/// When an answer came, by both clocks.
#[derive(Clone, Copy)]
pub struct Now {
    pub at: Instant,
    /// Milliseconds since 1970.
    pub unix: i64,
}

impl Game {
    /// A game runs, by this name. `is_title`: that is only what its window says.
    fn runs(&mut self, name: Option<&String>, is_title: bool, now: Now) {
        let within = |at: Option<Instant>, time| at.is_some_and(|at| now.at - at < time);
        let was_left = self.idle > self.running;
        let is_named_so = name.is_none()
            || self.name.is_none()
            || self.name.as_ref() == name
            || (is_title
                && (!was_left
                    || self
                        .name
                        .as_deref()
                        .zip(name)
                        .is_some_and(|(a, b)| is_like(a, b))));
        let is_same =
            self.running.is_some() && is_named_so && (!was_left || within(self.running, BREAK));
        if !is_same {
            // Another one, whose start was seen when it was looked at right before.
            let is_seen = within(self.idle, SEEN) || within(self.running, SEEN);
            self.since = is_seen.then_some(now.unix);
            self.name = None;
            self.frames.clear();
            self.seconds.clear();
            self.rates = Rates::default();
        }
        self.name = name.or(self.name.as_ref()).cloned();
        self.running = Some(now.at);
    }
}

/// Two titles of one window: at least half of the shorter one is the same, from the start or from the end ("Name", "Name | 60 FPS").
fn is_like(one: &str, other: &str) -> bool {
    let alike = one.chars().zip(other.chars()).take_while(|(a, b)| a == b);
    let ends = one.chars().rev().zip(other.chars().rev());
    let most = alike.count().max(ends.take_while(|(a, b)| a == b).count());
    most * 2 >= one.chars().count().min(other.chars().count())
}

/// `wants` says whether anybody looks at a name.
pub fn readings(
    answer: &Answer,
    game: &mut Game,
    now: Now,
    wants: impl Fn(&str) -> bool,
    said: &Said,
) -> Vec<Reading> {
    let sensors = &answer.sensors;
    let prefix = prefix(sensors);
    let find = |names: &[&str]| {
        let prefix = prefix.as_ref()?;
        let mut keys = names.iter().map(|name| format!("{prefix}{name}"));
        keys.find_map(|key| sensors.iter().find(|s| s.key == key))
    };
    // A number of another unit than its value is declared in is empty, and its unit is said once.
    let get = |names: &[&str], dimension: &str| {
        find(names).filter(|s| {
            let fits = s.dimension() == Some(dimension);
            if !fits {
                said.add(&s.unit);
            }
            fits
        })
    };
    let fps = |names: &[&str]| get(names, "fps").and_then(Sensor::base);
    let text = |names: &[&str]| {
        names
            .iter()
            .filter_map(|name| find(&[*name])?.text.clone())
            .find(|t| !t.trim().is_empty() && t != "-")
    };
    let rate = fps(&["fps"]);
    let running = rate.is_some();
    let own = text(&[NAME]);
    let is_title = own.is_none();
    let name = own.or_else(|| text(&TITLE)).filter(|_| running);
    // The frame time stays in milliseconds, as its value declares.
    let frametime = get(&FRAMETIME, "s")
        .and_then(|s| s.number)
        .filter(|ms| *ms > 0.0);
    let wanted: Vec<_> = SPANS.iter().filter(|(name, _)| wants(name)).collect();
    if running {
        game.runs(name.as_ref(), is_title, now);
    } else if prefix.is_some() {
        game.idle = Some(now.at);
    }
    let wants_each = wants(EACH);
    let key = prefix.as_ref().map(|prefix| format!("{prefix}{HISTORY}"));
    let mut tables = answer.tables.iter();
    let table = tables.find(|(of, _)| Some(of) == key.as_ref());
    match table {
        Some((_, table)) if running && (wants_each || !wanted.is_empty()) => {
            // A game that stands still has an empty one, and goes on from the last.
            if !table.is_empty() {
                game.frames.table(table, now.at);
            }
        }
        _ => game.frames.rest(),
    }
    // Without the table each second counts as its one reading says.
    if let (true, None, Some(took)) = (running, table, frametime.or(rate.map(|fps| 1000.0 / fps))) {
        game.seconds.reading(took, now.at);
    }
    if let Some(rate) = rate {
        game.rates.add(rate);
    }
    let own = |kept: Option<f64>| kept.filter(|_| running);
    let session = |names: &[&str], kept: Option<f64>| own(fps(names).or(kept));
    let any = |name: &str| {
        let ends = CONTAINERS.map(|container| format!("{container}{name}"));
        let is_it = |s: &&Sensor| {
            ends.iter()
                .any(|end| s.key.to_ascii_lowercase().ends_with(end))
        };
        let said = |s: &Sensor| Some(s.text.as_deref()?.trim().to_string());
        let mut all = sensors.iter().filter(is_it).filter_map(said);
        let is_empty = |t: &String| {
            ["", "-", "unknown", "n/a", "0 x 0", "0x0"].contains(&t.to_ascii_lowercase().as_str())
        };
        all.find(|text| !is_empty(text)).filter(|_| running)
    };
    let limit = text(&LIMIT).filter(|_| running);
    let number = |name: &str, number: Option<f64>| {
        number.map_or_else(|| Reading::empty(name), |n| Reading::number(name, n))
    };
    let word = |limit: &String| Value::from(limit_word(limit));
    let mut out = vec![
        if prefix.is_some() {
            Reading::new("game.running", running)
        } else {
            Reading::empty("game.running")
        },
        Reading::new("game.name", name),
        Reading::new("game.since", game.since.filter(|_| running)),
        number("game.fps", rate),
        number("game.fps.mean", session(&MEAN, game.rates.mean())),
        number(
            "game.fps.min",
            session(&LOWEST, game.rates.ends.map(|(low, _)| low)),
        ),
        number(
            "game.fps.max",
            session(&HIGHEST, game.rates.ends.map(|(_, high)| high)),
        ),
        number("game.low", fps(&LOW)),
        number("game.worst", fps(&WORST)),
        number("game.frametime", frametime),
        number(
            "game.latency",
            own(get(&LATENCY, "s")
                .and_then(|s| s.number)
                .filter(|ms| *ms > 0.0)),
        ),
        Reading::new("game.api", any(API)),
        Reading::new(
            "game.resolution",
            any(RESOLUTION).map(|size| size.replace(' ', "")),
        ),
        Reading::new("game.limit", limit.as_ref().map(word)),
        Reading::new("game.why", limit),
        Reading::new("game.every", prefix.as_ref().map(|_| table.is_some())),
    ];
    let has_each = table.is_some();
    let each = (running && has_each && wants_each).then(|| game.frames.each(now.at));
    out.push(Reading::new(EACH, each.filter(|all| !all.is_empty())));
    for (name, span) in SPANS {
        let is_wanted = wanted.iter().any(|(wanted, _)| *wanted == name);
        let from = if has_each {
            &game.frames
        } else {
            &game.seconds
        };
        let rows = (running && is_wanted).then(|| from.spread(span, now.at));
        let rows = rows.filter(|rows| !rows.is_empty());
        out.push(Reading::new(name, rows));
    }
    out
}

/// The graphics card that a frame-rate plugin watches, and its power limit in W.
pub fn power_limit(sensors: &[Sensor]) -> Option<(String, f64)> {
    let named = |prefix: &str, name: &str| {
        let key = format!("{prefix}{name}");
        sensors.iter().find(|s| s.key == key)
    };
    sensors.iter().find_map(|sensor| {
        let mut names = POWER_LIMIT.iter();
        let prefix = names.find_map(|name| sensor.key.strip_suffix(name))?;
        let limit = sensor.live().filter(|_| sensor.dimension() == Some("W"))?;
        let card = named(prefix, CARD)?.text.clone()?;
        Some((card.trim().to_string(), limit))
    })
}

/// The plugin's key up to and with its last dot, such as `plugins.Acme.FPS.fps.`: one that sees a game now, before one that doesn't.
fn prefix(sensors: &[Sensor]) -> Option<String> {
    let rank = |sensor: &Sensor| {
        let prefix = sensor.key.strip_suffix("fps")?;
        let key = prefix.to_ascii_lowercase();
        let container = CONTAINERS.iter().position(|c| key.ends_with(c))?;
        let plugin = PLUGINS.iter().position(|word| key.contains(word));
        let order = (
            sensor.base().is_none(),
            container,
            plugin.unwrap_or(PLUGINS.len()),
        );
        Some((order, prefix.to_string()))
    };
    let all = sensors
        .iter()
        .filter(|s| s.unit.eq_ignore_ascii_case("fps"));
    // The first of those that are alike.
    let best = all.filter_map(rank).min_by_key(|(order, _)| *order);
    best.map(|(_, prefix)| prefix)
}

/// What the plugin says holds the game back, as one of the words `game.limit` has.
fn limit_word(text: &str) -> &'static str {
    let text = text.to_ascii_lowercase();
    match () {
        () if text.contains("gpu") || text.contains("graphics") => "gpu",
        () if text.contains("cpu") || text.contains("processor") => "cpu",
        () if text.contains("memory") || text.contains("vram") => "memory",
        () if text.contains("therm") || text.contains("heat") || text.contains("temp") => "heat",
        () if text.contains("power") || text.contains("volt") => "power",
        () => "none",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::BTreeMap;

    fn sensor(key: &str, unit: &str, number: Option<f64>, text: Option<&str>) -> Sensor {
        Sensor {
            key: format!("plugins.{key}"),
            name: key.into(),
            number,
            text: text.map(str::to_string),
            unit: unit.into(),
        }
    }

    /// What an answer after so many seconds says.
    fn after(seconds: u64, answer: &Answer, game: &mut Game) -> BTreeMap<String, Value> {
        thread_local!(static START: Instant = Instant::now());
        let now = Now {
            at: START.with(|start| *start) + Duration::from_secs(seconds),
            unix: seconds as i64 * 1000,
        };
        let all = readings(answer, game, now, |_| true, &Said::default());
        all.into_iter().map(|r| (r.name, r.value)).collect()
    }

    #[test]
    fn both_plugins_say_the_same_by_their_own_names() {
        let rust_panel = [
            sensor("RustPanel.FPS.fps.fps", "FPS", Some(144.0), None),
            sensor("RustPanel.FPS.fps.fps-low-1", "FPS", Some(90.0), None),
            sensor("RustPanel.FPS.fps.fps-low-0.1", "FPS", Some(60.0), None),
            sensor("RustPanel.FPS.fps.frametime", "ms", Some(6.9), None),
            sensor("RustPanel.FPS.fps.window-title", "", None, Some("Game")),
            sensor("RustPanel.FPS.fps.gpu-limit", "", None, Some("GPU bound")),
            sensor("RustPanel.FPS.fps.fps-avg", "FPS", Some(120.0), None),
            sensor("RustPanel.FPS.fps.display-latency", "ms", Some(21.5), None),
            sensor("RustPanel.FPS.fps.graphics-api", "", None, Some("-")),
            sensor("RustPanel.RTSS.rtss.graphics-api", "", None, Some("Vulkan")),
            sensor("RustPanel.FPS.fps.resolution", "", None, Some("1 x 1")),
            sensor(
                "RustPanel.RTSS.rtss.game-resolution",
                "",
                None,
                Some("1920 x 1080"),
            ),
        ];
        let infopanel = [
            sensor("fps-plugin.fps.fps", "FPS", Some(144.0), None),
            sensor("fps-plugin.fps.1% low fps", "FPS", Some(90.0), None),
            sensor("fps-plugin.fps.0.1% low", "FPS", Some(60.0), None),
            sensor("fps-plugin.fps.current frame time", "ms", Some(6.9), None),
            sensor("fps-plugin.fps.windowtitle", "", None, Some("Game")),
            sensor("fps-plugin.fps.gpu limit", "", None, Some("GPU bound")),
            sensor("fps-plugin.fps.avg-fps", "FPS", Some(120.0), None),
            sensor("fps-plugin.fps.display latency", "ms", Some(21.5), None),
            sensor("fps-plugin.fps.graphics-api", "", None, Some("Vulkan")),
            sensor(
                "InfoPanel.RTSS.rtss.game-resolution",
                "",
                None,
                Some("1920 x 1080"),
            ),
        ];
        for sensors in [rust_panel.to_vec(), infopanel.to_vec()] {
            let answer = Answer {
                sensors,
                ..Answer::default()
            };
            let v = after(0, &answer, &mut Game::default());
            assert_eq!(v["game.running"], json!(true));
            assert_eq!(v["game.name"], json!("Game"));
            assert_eq!((&v["game.low"], &v["game.worst"]), (&json!(90), &json!(60)));
            assert_eq!(v["game.limit"], json!("gpu"));
            assert_eq!(v["game.frametime"], json!(6.9));
            // Only the mean is the plugin's here, and the others are what was read.
            let session = ["mean", "min", "max"].map(|end| v[&format!("game.fps.{end}")].clone());
            assert_eq!(session, [120, 144, 144].map(|fps| json!(fps)));
            assert_eq!(v["game.latency"], json!(21.5));
            assert_eq!(v["game.api"], json!("Vulkan"));
            assert_eq!(v["game.resolution"], json!("1920x1080"));
            // It has no table of every frame: each second counts as its one reading.
            assert_eq!(v["game.spread"], json!([{ "from": 6.0, "share": 100.0 }]));
            assert_eq!(
                (&v["game.every"], &v["game.frames"]),
                (&json!(false), &json!(null))
            );
        }
    }

    #[test]
    fn a_game_that_stands_still_is_no_program_without_every_frame() {
        let history = "plugins.RustPanel.FPS.fps.frametime-history";
        let with = |table: &[f64]| Answer {
            sensors: vec![sensor("RustPanel.FPS.fps.fps", "FPS", Some(100.0), None)],
            tables: vec![(history.into(), table.to_vec())],
            ..Answer::default()
        };
        let mut game = Game::default();
        // Nothing was drawn yet, and then ten frames.
        let v = after(0, &with(&[]), &mut game);
        assert_eq!(
            (&v["game.every"], &v["game.frames"]),
            (&json!(true), &json!(null))
        );
        let v = after(1, &with(&[10.0; 10]), &mut game);
        assert!(v["game.frames"].is_array() && v["game.spread"].is_array());
        let v = after(400, &with(&[]), &mut game);
        assert_eq!(
            (&v["game.every"], &v["game.frames"]),
            (&json!(true), &json!(null))
        );
    }

    #[test]
    fn the_start_of_a_game_is_known_when_it_was_seen() {
        let with = |fps: f64, title: &str| Answer {
            sensors: vec![
                sensor("RustPanel.FPS.fps.fps", "FPS", Some(fps), None),
                sensor("RustPanel.FPS.fps.window-title", "", None, Some(title)),
            ],
            ..Answer::default()
        };
        let mut game = Game::default();
        let mut since =
            |at, fps, title| after(at, &with(fps, title), &mut game)["game.since"].clone();
        // It ran already: nobody here knows since when.
        assert_eq!(since(0, 60.0, "One"), json!(null));
        assert_eq!(since(1, 0.0, "-"), json!(null));
        assert_eq!(since(2, 60.0, "Two"), json!(2000));
        // A window can say something else every second.
        assert_eq!(since(3, 60.0, "Two | 60 FPS"), json!(2000));
        assert_eq!(since(4, 60.0, "Two"), json!(2000));
        // A loading screen is no end, and ten minutes without it are.
        assert_eq!(since(60, 0.0, "-"), json!(null));
        assert_eq!(since(90, 60.0, "Two"), json!(2000));
        assert_eq!(since(95, 0.0, "-"), json!(null));
        assert_eq!(since(99, 60.0, "Two | 45 FPS"), json!(2000));
        assert_eq!(since(699, 0.0, "-"), json!(null));
        assert_eq!(since(700, 60.0, "Two"), json!(700_000));
    }
}
