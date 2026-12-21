//! `pc.*`: what the sensor API says about this PC, and which device is which. The keys are LibreHardwareMonitor's: a slug of the
//! hardware's name and then of the sensor's, so a reading is found by how its key ends and what its unit is.
use super::units::Said;
use super::wire::Sensor;
use crate::reading::{Reading, finite};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// The device that the user named: by the name that is shown, or by the part of its key behind `libre.`, such as `acme_core_8`.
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
/// How long a graphics card's load counts when two are asked which does the work.
const WORK: Duration = Duration::from_secs(60);
/// How long another network card has to lead before it is the one that is shown.
const LEAD: Duration = Duration::from_secs(10);

/// What is kept from one answer to the next.
#[derive(Debug, Default)]
pub struct Memory {
    loads: HashMap<String, VecDeque<(Instant, f64)>>,
    shown: Option<String>,
    challenger: Option<(String, Instant)>,
}

impl Memory {
    /// The card that is shown: the one that was, until another has had the most bytes for `LEAD`.
    fn follow(&mut self, leader: &str, among: &[&str], now: Instant) -> String {
        let keeps = self.shown.as_deref().filter(|s| among.contains(s));
        let Some(shown) = keeps.map(str::to_string) else {
            self.challenger = None;
            return self.shown.insert(leader.to_string()).clone();
        };
        if shown == leader {
            self.challenger = None;
            return shown;
        }
        match &self.challenger {
            Some((id, since)) if id == leader && now.duration_since(*since) >= LEAD => {
                self.challenger = None;
                self.shown.insert(leader.to_string()).clone()
            }
            Some((id, _)) if id == leader => shown,
            _ => {
                self.challenger = Some((leader.to_string(), now));
                shown
            }
        }
    }

    /// The mean load of a card over the last minute.
    fn work(&mut self, key: &str, load: Option<f64>, now: Instant) -> f64 {
        let seen = self.loads.entry(key.to_string()).or_default();
        if let Some(load) = load {
            seen.push_back((now, load));
        }
        while seen
            .front()
            .is_some_and(|(at, _)| now.duration_since(*at) > WORK)
        {
            seen.pop_front();
        }
        mean(&seen.iter().map(|(_, l)| *l).collect::<Vec<_>>()).unwrap_or(0.0)
    }
}

pub fn readings(
    sensors: &[Sensor],
    picks: &Picks,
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
    pc.heat_and_power(&mut out, &cpu, &gpu, &drives);
    out.0
}

struct Pc<'a> {
    by_key: HashMap<&'a str, &'a Sensor>,
    libre: Vec<&'a Sensor>,
    picks: &'a Picks,
    said: &'a Said,
}

/// What the lists that are made from several parts need to know about the CPU and the graphics card.
#[derive(Default)]
struct Part {
    temp: Option<f64>,
    power: Option<f64>,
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

    /// The device that the user named, by its whole name, or else the first.
    fn chosen(found: &[&'a Sensor], tail: &str, pick: Option<&str>) -> Option<&'a Sensor> {
        let named = pick.and_then(|name| {
            let whole = format!("libre.{}", name.trim_start_matches("libre."));
            found.iter().find(|s| {
                let shown = trimmed(&s.name, &NAMED_LIKE);
                s.key.strip_suffix(tail) == Some(whole.as_str())
                    || shown.is_some_and(|shown| shown.eq_ignore_ascii_case(name))
            })
        });
        named.or(found.first()).copied()
    }

    fn cpu(&self, out: &mut Out) -> Part {
        let found = self.ending("_cpu_total", "%");
        let Some(total) = Self::chosen(&found, "_cpu_total", self.picks.cpu.as_deref()) else {
            for name in [
                "cpu.name",
                "cpu.temp",
                "cpu.power",
                "cpu.clock",
                "cpu.peak",
                "cpu.cores",
            ] {
                out.number(name, None);
            }
            out.number("cpu.load", self.number("system.cpu.load", "%"));
            return Part::default();
        };
        let base = total.key.trim_end_matches("_cpu_total");
        let temp = [
            "_core__tctl_tdie",
            "_core__tctl",
            "_cpu_package",
            "_core_max",
        ]
        .iter()
        .find_map(|tail| self.of(base, tail, "°C").and_then(|s| s.live()));
        let power = ["_cpu_package_power", "_package"]
            .iter()
            .find_map(|tail| self.of(base, tail, "W").and_then(|s| s.live()));
        let clock = ["_cores__average_effective", "_cores__average"]
            .iter()
            .find_map(|tail| self.of(base, tail, "Hz").and_then(|s| s.live()))
            .or_else(|| {
                let clocks: Vec<f64> = self
                    .libre
                    .iter()
                    .filter_map(|s| {
                        let rest = s.key.strip_prefix(&format!("{base}_core__"))?;
                        number(rest.trim_end_matches("_clock"))?;
                        self.fits(s, "Hz")?.live()
                    })
                    .collect();
                mean(&clocks)
            });
        let mut cores: Vec<(u32, u32, &Sensor)> = self
            .libre
            .iter()
            .filter_map(|s| {
                let rest = s.key.strip_prefix(&format!("{base}_cpu_core__"))?;
                let (core, thread) = core_and_thread(rest)?;
                Some((core, thread, self.fits(s, "%")?))
            })
            .collect();
        cores.sort_by_key(|(core, thread, _)| (*core, *thread));
        let rows: Vec<Value> = cores
            .iter()
            .filter_map(|(core, thread, s)| {
                let id = if *thread > 0 {
                    format!("{core}-{thread}")
                } else {
                    core.to_string()
                };
                Some(json!({ "id": id, "load": finite(s.base()?) }))
            })
            .collect();
        let peak = cores
            .iter()
            .filter_map(|(_, _, s)| s.base())
            .reduce(f64::max);
        out.text("cpu.name", trimmed(&total.name, &[" CPU Total"]));
        out.number(
            "cpu.load",
            self.number("system.cpu.load", "%").or(total.base()),
        );
        out.number("cpu.temp", temp);
        out.number("cpu.power", power);
        out.number("cpu.clock", clock);
        out.number("cpu.peak", peak);
        out.list("cpu.cores", rows);
        Part { temp, power }
    }

    fn gpu(&self, out: &mut Out, memory: &mut Memory, now: Instant) -> Part {
        let found = self.ending("_gpu_core_load", "%");
        let total_of = |s: &Sensor| {
            let base = s.key.trim_end_matches("_gpu_core_load");
            self.number(&format!("{base}_gpu_memory_total"), "iB")
                .filter(|m| *m > 0.0)
        };
        memory
            .loads
            .retain(|key, _| found.iter().any(|s| &s.key == key));
        // The card that does the work, a dedicated one before one that sits in the processor.
        let mut ranked: Vec<(&Sensor, bool, f64, f64)> = found
            .iter()
            .map(|s| {
                let total = total_of(s);
                let dedicated = total.is_some() || !integrated(&s.name);
                (
                    *s,
                    dedicated,
                    memory.work(&s.key, s.base(), now),
                    total.unwrap_or(0.0),
                )
            })
            .collect();
        ranked.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then(b.2.total_cmp(&a.2))
                .then(b.3.total_cmp(&a.3))
                .then_with(|| a.0.key.cmp(&b.0.key))
        });
        let ranked: Vec<&Sensor> = ranked.into_iter().map(|r| r.0).collect();
        let Some(load) = Self::chosen(&ranked, "_gpu_core_load", self.picks.gpu.as_deref()) else {
            for name in [
                "gpu.name",
                "gpu.load",
                "gpu.temp",
                "gpu.memtemp",
                "gpu.power",
                "gpu.clock",
                "gpu.fan",
                "gpu.vram",
                "gpu.vram.total",
                "gpu.vram.load",
                "gpu.vram.free",
            ] {
                out.number(name, None);
            }
            return Part::default();
        };
        let base = load.key.trim_end_matches("_gpu_core_load");
        let at =
            |tail: &str, dimension: &str| self.of(base, tail, dimension).and_then(|s| s.live());
        // A fan that stands still reads 0, and that is a reading.
        let fans: Vec<f64> = self
            .libre
            .iter()
            .filter(|s| {
                s.key
                    .strip_prefix(&format!("{base}_gpu_fan_"))
                    .and_then(number)
                    .is_some()
            })
            .filter_map(|s| self.fits(s, "rpm")?.base())
            .collect();
        let total = total_of(load);
        let used = self.number(&format!("{base}_gpu_memory_used"), "iB");
        let free = self.number(&format!("{base}_gpu_memory_free"), "iB");
        let share =
            self.of(base, "_gpu_memory", "%")
                .and_then(|s| s.base())
                .or(match (used, total) {
                    (Some(used), Some(total)) => Some(used / total * 100.0),
                    _ => None,
                });
        let temp = at("_gpu_core", "°C");
        let power = at("_gpu_package", "W");
        out.text(
            "gpu.name",
            trimmed(&load.name, &[" GPU Core", " GPU Core Load"]),
        );
        out.number("gpu.load", load.base());
        out.number("gpu.temp", temp);
        out.number("gpu.memtemp", at("_gpu_memory_junction", "°C"));
        out.number("gpu.power", power);
        out.number("gpu.clock", at("_gpu_core_clock", "Hz"));
        out.number("gpu.fan", mean(&fans));
        out.number("gpu.vram", used);
        out.number("gpu.vram.total", total);
        out.number("gpu.vram.load", share);
        out.number("gpu.vram.free", free);
        Part { temp, power }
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

    fn network(&self, out: &mut Out, memory: &mut Memory, now: Instant) {
        let found = self.ending("_download_speed", "B/s");
        let names = unique(
            found
                .iter()
                .map(|s| trimmed(&s.name, &[" Download Speed"]).unwrap_or_else(|| s.key.clone())),
        );
        let base_of = |s: &Sensor| s.key.trim_end_matches("_download_speed").to_string();
        let mut rows = Vec::new();
        for (sensor, name) in found.iter().zip(&names) {
            let up = self.number(&format!("{}_upload_speed", base_of(sensor)), "B/s");
            rows.push(row([
                ("name", Some(json!(name))),
                ("down", sensor.base().map(finite)),
                ("up", up.map(finite)),
            ]));
        }
        // The bytes a card has moved since the start say which is the one in use; a virtual one only when nothing else moves.
        let bytes = |s: &Sensor| {
            let base = base_of(s);
            let part = |tail: &str| self.number(&format!("{base}{tail}"), "iB");
            match (part("_data_downloaded"), part("_data_uploaded")) {
                (None, None) => None,
                (down, up) => Some(down.unwrap_or(0.0) + up.unwrap_or(0.0)),
            }
        };
        let moved = |s: &&&Sensor| bytes(s).or(s.base()).unwrap_or(0.0) > 0.0;
        let real: Vec<&Sensor> = found
            .iter()
            .filter(|s| !is_virtual(s))
            .filter(moved)
            .copied()
            .collect();
        let among: Vec<&Sensor> = match self.picks.adapter.as_deref() {
            Some(_) => Self::chosen(&found, "_download_speed", self.picks.adapter.as_deref())
                .into_iter()
                .collect(),
            None if !real.is_empty() => real,
            None => {
                let virtuals: Vec<&Sensor> = found.iter().filter(moved).copied().collect();
                if virtuals.is_empty() {
                    found.clone()
                } else {
                    virtuals
                }
            }
        };
        let leader = among.iter().max_by(|a, b| {
            let score = |s: &Sensor| bytes(s).or(s.base()).unwrap_or(0.0);
            score(a)
                .total_cmp(&score(b))
                .then_with(|| b.key.cmp(&a.key))
        });
        let shown = leader.map(|leader| {
            let keys: Vec<&str> = among.iter().map(|s| s.key.as_str()).collect();
            let key = memory.follow(&leader.key, &keys, now);
            found
                .iter()
                .find(|s| s.key == key)
                .copied()
                .unwrap_or(leader)
        });
        let at = |tail: &str, dimension: &str| {
            shown.and_then(|s| self.number(&format!("{}{tail}", base_of(s)), dimension))
        };
        out.text(
            "net.name",
            shown.and_then(|s| {
                names
                    .get(found.iter().position(|f| f.key == s.key)?)
                    .cloned()
            }),
        );
        out.number("net.down", shown.and_then(|s| s.base()));
        out.number("net.up", at("_upload_speed", "B/s"));
        out.number("net.down.total", at("_data_downloaded", "iB"));
        out.number("net.up.total", at("_data_uploaded", "iB"));
        out.number("net.use", at("_network_utilization", "%"));
        out.list("net.adapters", rows);
    }

    /// The drives, as the rows of `drives`, and the temperature of each that has one for the lists that join parts.
    fn drives(&self, out: &mut Out) -> Vec<(String, f64)> {
        let found = self.ending("_used_space", "%");
        let names = unique(
            found
                .iter()
                .map(|s| trimmed(&s.name, &[" Used Space"]).unwrap_or_else(|| s.key.clone())),
        );
        let (mut rows, mut temps) = (Vec::new(), Vec::new());
        let (mut reads, mut writes) = (Vec::new(), Vec::new());
        for (sensor, name) in found.iter().zip(&names) {
            let base = sensor.key.trim_end_matches("_used_space");
            let at =
                |tail: &str, dimension: &str| self.of(base, tail, dimension).and_then(|s| s.base());
            // The drive's own sensor, "Temperature #N", then the composite one that NVMe drives have, then a lone one.
            let temp = self
                .libre
                .iter()
                .find(|s| {
                    s.key
                        .strip_prefix(&format!("{base}_temperature__"))
                        .and_then(number)
                        .is_some()
                })
                .and_then(|s| self.fits(s, "°C")?.live())
                .or_else(|| {
                    ["_composite_temperature", "_temperature"]
                        .iter()
                        .find_map(|t| self.of(base, t, "°C").and_then(|s| s.live()))
                });
            let (free, total) = (at("_free_space", "iB"), at("_total_space", "iB"));
            let (read, write) = (at("_read_rate", "B/s"), at("_write_rate", "B/s"));
            // Some drives say that they have been on for seventeen years.
            let hours = at("_power_on_hours", "")
                .filter(|h| (1.0..100_000.0).contains(h))
                .map(|h| h * 3600.0);
            rows.push(row([
                ("name", Some(json!(name))),
                (
                    "model",
                    trimmed(&sensor.name, &[" Used Space"]).map(Value::from),
                ),
                ("load", sensor.base().map(finite)),
                (
                    "used",
                    free.zip(total).map(|(free, total)| finite(total - free)),
                ),
                ("free", free.map(finite)),
                ("total", total.filter(|t| *t > 0.0).map(finite)),
                ("temp", temp.map(finite)),
                ("life", at("_life", "%").map(finite)),
                ("read", read.map(finite)),
                ("write", write.map(finite)),
                ("busy", at("_total_activity", "%").map(finite)),
                ("written", at("_data_written", "iB").map(finite)),
                ("hours", hours.map(finite)),
                ("spare", at("_available_spare", "%").map(finite)),
                (
                    "limit",
                    self.of(base, "_warning_temperature", "°C")
                        .and_then(|s| s.live())
                        .map(finite),
                ),
            ]));
            if let Some(temp) = temp {
                temps.push((name.clone(), temp));
            }
            reads.extend(read);
            writes.extend(write);
        }
        out.list("drives", rows);
        out.number(
            "drives.read",
            (!reads.is_empty()).then(|| reads.iter().sum()),
        );
        out.number(
            "drives.write",
            (!writes.is_empty()).then(|| writes.iter().sum()),
        );
        out.number(
            "drives.hottest",
            temps.iter().map(|(_, t)| *t).reduce(f64::max),
        );
        temps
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

    fn heat_and_power(&self, out: &mut Out, cpu: &Part, gpu: &Part, drives: &[(String, f64)]) {
        let mut temps = Vec::new();
        let mut add = |name: &str, temp: Option<f64>, kind: &str| {
            if let Some(temp) = temp {
                temps.push(row([
                    ("name", Some(json!(name))),
                    ("temp", Some(finite(temp))),
                    ("kind", Some(json!(kind))),
                ]));
            }
        };
        add("Processor", cpu.temp, "cpu");
        add("Graphics card", gpu.temp, "gpu");
        for (name, temp) in drives {
            add(name, Some(*temp), "disk");
        }
        out.list("temps", temps);
        let watts: Vec<f64> = [cpu.power, gpu.power].into_iter().flatten().collect();
        out.number(
            "power.total",
            (!watts.is_empty()).then(|| watts.iter().sum()),
        );
        let parts = [("Processor", cpu), ("Graphics card", gpu)]
            .into_iter()
            .filter_map(|(name, part)| {
                Some(row([
                    ("name", Some(json!(name))),
                    ("power", Some(finite(part.power?))),
                ]))
            })
            .collect();
        out.list("power.parts", parts);
    }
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

/// The core and thread of what follows `cpu_core__`: `3`, `3_thread__1` and `3_load`.
fn core_and_thread(rest: &str) -> Option<(u32, u32)> {
    if let Some((core, thread)) = rest.split_once("_thread__") {
        return Some((number(core)?, number(thread)?));
    }
    Some((number(rest.strip_suffix("_load").unwrap_or(rest))?, 0))
}

/// The graphics that sit in the processor, by the name they have ("Radeon 780M Graphics", "Intel UHD Graphics 770", "Intel Iris Xe
/// Graphics", "Intel Arc Graphics"). It only counts for one that has no memory of its own.
fn integrated(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let words: Vec<&str> = name.split_whitespace().collect();
    let radeon = name.contains("radeon(tm) graphics")
        || words.windows(2).any(|w| {
            w[1] == "graphics"
                && w[0]
                    .strip_suffix('m')
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        });
    let intel = name.contains("intel")
        && ["uhd", "iris", "arc", "hd graphics"]
            .iter()
            .any(|w| name.contains(w));
    radeon || intel
}

/// A card that is not one of the PC's own: loopback, Hyper-V, a VPN or Bluetooth.
fn is_virtual(sensor: &Sensor) -> bool {
    let name = format!("{} {}", sensor.key, sensor.name).to_ascii_lowercase();
    ["loopback", "vethernet", "vpn", "bluetooth"]
        .iter()
        .any(|w| name.contains(w))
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
fn unique(names: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    names
        .map(|name| {
            let n = seen.entry(name.clone()).or_insert(0);
            *n += 1;
            if *n == 1 {
                name
            } else {
                format!("{name} ({n})")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sensor(key: &str, name: &str, unit: &str, number: f64) -> Sensor {
        Sensor {
            key: format!("libre.{key}"),
            name: name.into(),
            number: Some(number),
            text: None,
            unit: unit.into(),
        }
    }

    fn value(readings: &[Reading], name: &str) -> Value {
        readings
            .iter()
            .find(|r| r.name == name)
            .map_or(Value::Null, |r| r.value.clone())
    }

    fn read(sensors: &[Sensor], memory: &mut Memory, now: Instant, said: &Said) -> Vec<Reading> {
        readings(sensors, &Picks::default(), memory, now, said)
    }

    #[test]
    fn a_unit_of_another_kind_is_empty_and_said() {
        let sensors = [
            sensor("a_cpu_total", "A CPU Total", "%", 10.0),
            sensor("a_core__tctl_tdie", "A Core", "W", 55.0),
        ];
        let said = Said::default();
        let out = read(&sensors, &mut Memory::default(), Instant::now(), &said);
        assert_eq!(value(&out, "cpu.temp"), Value::Null);
        assert_eq!(said.list(), ["W"]);
    }

    #[test]
    fn the_network_card_is_the_one_with_most_bytes_until_another_has_led_for_ten_seconds() {
        let card = |id: &str, gb: f64| {
            [
                sensor(
                    &format!("{id}_download_speed"),
                    &format!("{id} Download Speed"),
                    "KB/s",
                    1.0,
                ),
                sensor(&format!("{id}_data_downloaded"), "Data", "GB", gb),
            ]
        };
        let (start, said) = (Instant::now(), Said::default());
        let name = |cards: &[Sensor], at: u64, memory: &mut Memory| {
            value(
                &read(cards, memory, start + Duration::from_secs(at), &said),
                "net.name",
            )
        };
        let mut memory = Memory::default();
        assert_eq!(
            name(
                &[card("one", 5.0), card("two", 1.0)].concat(),
                0,
                &mut memory
            ),
            json!("one")
        );
        let later = [card("one", 5.0), card("two", 9.0)].concat();
        assert_eq!(name(&later, 1, &mut memory), json!("one"));
        assert_eq!(name(&later, 8, &mut memory), json!("one"));
        assert_eq!(name(&later, 12, &mut memory), json!("two"));
        // A virtual card is shown only when nothing else moves.
        let cards = [card("vpn_tunnel", 50.0), card("three", 1.0)].concat();
        assert_eq!(name(&cards, 0, &mut Memory::default()), json!("three"));
        assert_eq!(
            name(&cards[..2], 0, &mut Memory::default()),
            json!("vpn_tunnel")
        );
    }

    #[test]
    fn the_card_that_does_the_work_is_shown_and_a_fan_that_stands_still_is_a_reading() {
        let sensors = [
            sensor("big_gpu_core_load", "Big GPU Core", "%", 5.0),
            sensor("big_gpu_memory_total", "Big Total", "MB", 8192.0),
            sensor("big_gpu_fan_1", "Fan", "RPM", 0.0),
            sensor("small_gpu_core_load", "Small GPU Core", "%", 80.0),
            sensor("small_gpu_memory_total", "Small Total", "MB", 4096.0),
        ];
        let said = Said::default();
        let out = read(&sensors, &mut Memory::default(), Instant::now(), &said);
        assert_eq!(value(&out, "gpu.name"), json!("Small"));
        let out = read(&sensors[..3], &mut Memory::default(), Instant::now(), &said);
        assert_eq!(value(&out, "gpu.fan"), json!(0));
    }
}
