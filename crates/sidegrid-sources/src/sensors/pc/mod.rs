//! `pc.*`: what the sensor API says about this PC, and which device is which. The keys are LibreHardwareMonitor's: a slug of the
//! hardware's name and then of the sensor's, so a reading is found by how its key ends and what its unit is.
mod auto;
mod cpu;
mod drives;
mod gpu;
mod network;
#[cfg(test)]
mod tests;

use super::generic::id_of;
use super::units::Said;
use super::wire::Sensor;
use crate::reading::{Reading, finite};
pub use auto::Memory;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::time::Instant;

/// The device that the user named: by the name that is shown, by its id in the lists, or by the part of its key behind `libre.`, such
/// as `acme_core_8`.
#[derive(Debug, Default, Clone)]
pub struct Picks {
    pub cpu: Option<String>,
    pub gpu: Option<String>,
    pub adapter: Option<String>,
}

/// What a sensor's name has behind the device's.
const NAMED_LIKE: [&str; 4] = [
    " CPU Total",
    " GPU Core Load",
    " GPU Core",
    " Download Speed",
];

/// What is in the key of a temperature or a power that a part should stay under.
const LIMITS: [&str; 4] = ["distance_to", "_limit", "_critical", "_warning"];
/// The most readings in the list of all that were found.
const MOST_FOUND: usize = 200;

/// `watched` is the graphics card that the frame-rate plugin watches, and that card's power limit.
pub fn readings(
    sensors: &[Sensor],
    picks: &Picks,
    watched: Option<(String, f64)>,
    memory: &mut Memory,
    now: Instant,
    said: &Said,
) -> Vec<Reading> {
    let pc = Pc {
        by_key: sensors.iter().map(|s| (s.key.as_str(), s)).collect(),
        libre: sensors
            .iter()
            .filter(|s| s.key.starts_with("libre."))
            .collect(),
        picks,
        watched,
        said,
    };
    let mut out = Out(Vec::new());
    out.text("pc.name", std::env::var("COMPUTERNAME").ok());
    let cpu = pc.cpu(&mut out);
    let gpu = pc.gpu(&mut out, memory, now);
    pc.memory(&mut out);
    pc.network(&mut out, memory, now);
    let drives = pc.drives(&mut out);
    pc.fans(&mut out);
    pc.heat_and_power(&mut out, cpu, gpu, drives);
    pc.found(&mut out);
    out.0
}

struct Pc<'a> {
    by_key: HashMap<&'a str, &'a Sensor>,
    libre: Vec<&'a Sensor>,
    picks: &'a Picks,
    watched: Option<(String, f64)>,
    said: &'a Said,
}

/// What the lists that are made from several parts need to know about one of them.
struct Heat {
    name: String,
    temp: Option<f64>,
    /// The temperature it should stay under, as its own sensor says.
    limit: Option<f64>,
    power: Option<f64>,
    power_limit: Option<f64>,
    /// It sits in the processor, whose package takes its power too.
    is_inside: bool,
}

struct Out(Vec<Reading>);

impl Out {
    fn number(&mut self, name: &str, value: Option<f64>) {
        self.0
            .push(value.map_or_else(|| Reading::empty(name), |v| Reading::number(name, v)));
    }

    fn text(&mut self, name: &str, value: Option<String>) {
        self.0
            .push(value.map_or_else(|| Reading::empty(name), |v| Reading::new(name, v)));
    }

    fn list(&mut self, name: &str, rows: Vec<Value>) {
        self.0.push(if rows.is_empty() {
            Reading::empty(name)
        } else {
            Reading::new(name, rows)
        });
    }
}

impl<'a> Pc<'a> {
    /// A sensor, when its unit is of the base unit that the value is declared in ("" for a count). Another unit says so, once, and
    /// the value is empty.
    fn fits(&self, sensor: &'a Sensor, dimension: &str) -> Option<&'a Sensor> {
        if sensor.dimension() == Some(dimension) {
            return Some(sensor);
        }
        self.said.add(&sensor.unit);
        None
    }

    fn get(&self, key: &str, dimension: &str) -> Option<&'a Sensor> {
        self.by_key.get(key).and_then(|s| self.fits(s, dimension))
    }

    /// The sensor that `tail` makes of a device's key.
    fn of(&self, base: &str, tail: &str, dimension: &str) -> Option<&'a Sensor> {
        self.get(&format!("{base}{tail}"), dimension)
    }

    /// The first of these that is of this unit. For names that stand for something else on another device, so that is not said.
    fn first(&self, base: &str, tails: &[&str], dimension: &str) -> Option<&'a Sensor> {
        let mut found = tails
            .iter()
            .filter_map(|tail| self.by_key.get(format!("{base}{tail}").as_str()));
        found.find(|s| s.dimension() == Some(dimension)).copied()
    }

    fn ending(&self, tail: &str, dimension: &str) -> Vec<&'a Sensor> {
        self.libre
            .iter()
            .copied()
            .filter(|s| s.key.ends_with(tail))
            .filter_map(|s| self.fits(s, dimension))
            .collect()
    }

    fn number(&self, key: &str, dimension: &str) -> Option<f64> {
        self.get(key, dimension).and_then(|s| s.base())
    }

    /// The device that the user named, by its whole name.
    fn named(found: &[&'a Sensor], tail: &str, pick: Option<&str>) -> Option<&'a Sensor> {
        let name = pick?;
        let whole = format!("libre.{}", name.trim_start_matches("libre."));
        let is_it = |s: &&&Sensor| {
            let shown = trimmed(&s.name, &NAMED_LIKE);
            let base = s.key.strip_suffix(tail);
            base.is_some_and(|base| base == whole || id_of_key(base) == name)
                || shown.is_some_and(|shown| shown.eq_ignore_ascii_case(name))
        };
        found.iter().find(is_it).copied()
    }

    /// The same, or else the first.
    fn chosen(found: &[&'a Sensor], tail: &str, pick: Option<&str>) -> Option<&'a Sensor> {
        Self::named(found, tail, pick).or(found.first().copied())
    }

    fn memory(&self, out: &mut Out) {
        for (head, prefix) in [
            ("mem", "libre.total_memory_memory"),
            ("page", "libre.virtual_memory_memory"),
        ] {
            let used = self.number(&format!("{prefix}_used"), "iB");
            let free = self.number(&format!("{prefix}_available"), "iB");
            let total = used.zip(free).map(|(used, free)| used + free);
            let load = self.number(prefix, "%");
            let system = if head == "mem" {
                self.number("system.ram.load", "%")
            } else {
                None
            };
            out.number(
                &format!("{head}.load"),
                system
                    .or(load)
                    .or(used.zip(total).map(|(used, total)| used / total * 100.0)),
            );
            out.number(&format!("{head}.used"), used);
            if head == "mem" {
                out.number("mem.free", free);
            }
            out.number(&format!("{head}.total"), total);
        }
    }

    fn fans(&self, out: &mut Out) {
        let found: Vec<&Sensor> = self
            .libre
            .iter()
            .copied()
            .filter(|s| s.dimension() == Some("rpm"))
            .collect();
        let names = unique(found.iter().map(|s| s.name.clone()));
        let rows = found
            .iter()
            .zip(&names)
            .map(|(s, name)| {
                let duty = self.of(&s.key, "_control", "%").and_then(|d| d.base());
                row([
                    ("name", Some(json!(name))),
                    ("speed", s.base().map(finite)),
                    ("duty", duty.map(finite)),
                ])
            })
            .collect();
        out.list("fans", rows);
    }

    /// Every temperature, fan and power there is, by its own name. What a part may reach at most is no reading.
    fn found(&self, out: &mut Out) {
        let is_limit = |s: &Sensor| LIMITS.iter().any(|word| s.key.contains(word));
        // Those of a part that is known say so: none of them can be the whole PC.
        let bases = |tail: &str| -> Vec<&str> {
            let all = self.ending(tail, "%").into_iter();
            all.map(|own| own.key.trim_end_matches(tail)).collect()
        };
        let known = [("cpu", bases("_cpu_total")), ("gpu", bases(gpu::LOAD))];
        let part = |sensor: &Sensor| {
            let is_its = |base: &&str| {
                let rest = sensor.key.strip_prefix(*base);
                rest.is_some_and(|rest| rest.starts_with('_'))
            };
            let own = known.iter().find(|(_, bases)| bases.iter().any(is_its));
            own.map(|(part, _)| json!(part))
        };
        let mut rows = Vec::new();
        for (kind, dimension) in [("temp", "°C"), ("fan", "rpm"), ("power", "W")] {
            let of_kind = |s: &&&Sensor| s.dimension() == Some(dimension) && !is_limit(s);
            for sensor in self.libre.iter().filter(of_kind) {
                // A sensor that can't be read says 0 degrees. A fan that stands still says 0 too, and that is a reading.
                let number = match kind {
                    "temp" => sensor.live(),
                    _ => sensor.base(),
                };
                let Some(number) = number else { continue };
                rows.push(row([
                    ("id", Some(json!(id_of_key(&sensor.key)))),
                    ("name", Some(json!(sensor.name))),
                    ("kind", Some(json!(kind))),
                    ("part", part(sensor)),
                    (kind, Some(finite(number))),
                ]));
            }
        }
        rows.truncate(MOST_FOUND);
        out.list("pc.sensors", rows);
    }

    fn heat_and_power(
        &self,
        out: &mut Out,
        cpus: Vec<Heat>,
        mut gpus: Vec<Heat>,
        drives: Vec<Heat>,
    ) {
        // What the processor's own graphics take is in the power of the processor.
        if cpus.iter().any(|cpu| cpu.power.is_some()) {
            for own in gpus.iter_mut().filter(|own| own.is_inside) {
                own.power = None;
            }
        }
        let cpus = called(cpus, "Processor");
        let gpus = called(gpus, "Graphics card");
        let kinds = [("cpu", &cpus), ("gpu", &gpus), ("disk", &drives)];
        let all = kinds
            .iter()
            .flat_map(|(kind, all)| all.iter().map(move |one| (*kind, one)));
        let all: Vec<(&str, &Heat)> = all.collect();
        // A name is a row's key, and a drive can be called as a card is.
        let names = unique(all.iter().map(|(_, one)| one.name.clone()));
        let named = || all.iter().zip(&names);
        let temps = named().filter_map(|((kind, one), name)| {
            Some(row([
                ("name", Some(json!(name))),
                ("temp", Some(finite(one.temp?))),
                ("limit", one.limit.map(finite)),
                ("kind", Some(json!(kind))),
            ]))
        });
        out.list("temps", temps.collect());
        let watts: Vec<f64> = all.iter().filter_map(|(_, one)| one.power).collect();
        out.number(
            "power.total",
            (!watts.is_empty()).then(|| watts.iter().sum()),
        );
        let parts = named().filter_map(|((kind, one), name)| {
            Some(row([
                ("name", Some(json!(name))),
                ("kind", Some(json!(kind))),
                ("power", Some(finite(one.power?))),
                ("limit", one.power_limit.map(finite)),
            ]))
        });
        out.list("power.parts", parts.collect());
    }
}

/// The only one of its kind goes by what it is, and several by their own names.
fn called(mut all: Vec<Heat>, what: &str) -> Vec<Heat> {
    if let [only] = all.as_mut_slice() {
        only.name = what.into();
    }
    all
}

/// What a device is called in a name and as the key of its row: the same each time the PC starts, because it is made from the name of the
/// hardware. `base` is its key with `libre.` in front.
fn id_of_key(base: &str) -> String {
    id_of(base.trim_start_matches("libre."), 48)
}

/// An object of the fields that have something.
fn row<const N: usize>(fields: [(&str, Option<Value>); N]) -> Value {
    let mut map = Map::new();
    for (key, value) in fields {
        if let Some(value) = value {
            map.insert(key.to_string(), value);
        }
    }
    Value::Object(map)
}

fn mean(values: &[f64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

/// All digits: `12`.
fn number(text: &str) -> Option<u32> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// The name without what the sensor adds to it ("… CPU Total").
fn trimmed(name: &str, tails: &[&str]) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    let cut = tails
        .iter()
        .find(|tail| lower.ends_with(&tail.to_ascii_lowercase()))
        .map_or(name.len(), |tail| name.len() - tail.len());
    let name = name[..cut].trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// Names that are the same get a number, so a list can keep its rows apart.
pub fn unique(names: impl Iterator<Item = String>) -> Vec<String> {
    let mut all = Vec::<String>::new();
    for name in names {
        let mut own = name.clone();
        let mut n = 1;
        while all.contains(&own) {
            n += 1;
            own = format!("{name} ({n})");
        }
        all.push(own);
    }
    all
}
