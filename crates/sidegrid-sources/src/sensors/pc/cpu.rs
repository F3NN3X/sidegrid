//! The processors, with their cores.
use super::{Heat, Out, Pc, id_of_key, mean, number, row, trimmed};
use crate::reading::finite;
use crate::sensors::wire::Sensor;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// What one processor says.
struct Cpu {
    id: String,
    name: Option<String>,
    load: Option<f64>,
    temp: Option<f64>,
    /// Where it slows itself down.
    limit: Option<f64>,
    power: Option<f64>,
    clock: Option<f64>,
    peak: Option<f64>,
    cores: Vec<Value>,
}

/// What is told of a core, and not of each of its threads.
#[derive(Default, Clone, Copy)]
struct Core {
    /// There is a sensor for it, whether or not it could be read.
    is_there: bool,
    clock: Option<f64>,
    power: Option<f64>,
    voltage: Option<f64>,
}

impl Pc<'_> {
    pub(super) fn cpu(&self, out: &mut Out) -> Vec<Heat> {
        let found = self.ending("_cpu_total", "%");
        let auto = Self::chosen(&found, "_cpu_total", self.picks.cpu.as_deref());
        let whole = self.number("system.cpu.load", "%");
        let mut all: Vec<Cpu> = found.iter().map(|total| self.one_cpu(total)).collect();
        // The load of the whole PC is that of its processor when it has one.
        if let [only] = all.as_mut_slice() {
            only.load = whole.or(only.load);
        }
        let shown = auto.and_then(|auto| {
            let at = found.iter().position(|total| total.key == auto.key)?;
            all.get(at)
        });
        let of = |field: fn(&Cpu) -> Option<f64>| shown.and_then(field);
        out.text("cpu.id", shown.map(|c| c.id.clone()));
        out.text("cpu.name", shown.and_then(|c| c.name.clone()));
        out.number("cpu.load", whole.or(of(|c| c.load)));
        out.number("cpu.temp", of(|c| c.temp));
        out.number("cpu.power", of(|c| c.power));
        out.number("cpu.clock", of(|c| c.clock));
        out.number("cpu.peak", of(|c| c.peak));
        out.list(
            "cpu.cores",
            shown.map(|c| c.cores.clone()).unwrap_or_default(),
        );
        for cpu in &all {
            out.list(&format!("cpu.{}.cores", cpu.id), cpu.cores.clone());
        }
        out.list(
            "cpus",
            all.iter()
                .map(|c| {
                    row([
                        ("id", Some(json!(c.id))),
                        ("name", c.name.as_deref().map(Value::from)),
                        ("load", c.load.map(finite)),
                        ("temp", c.temp.map(finite)),
                        ("power", c.power.map(finite)),
                        ("clock", c.clock.map(finite)),
                        ("peak", c.peak.map(finite)),
                    ])
                })
                .collect(),
        );
        let heat = |c: Cpu| Heat {
            name: c.name.unwrap_or(c.id),
            temp: c.temp,
            limit: c.limit,
            power: c.power,
            power_limit: None,
            is_inside: false,
        };
        all.into_iter().map(heat).collect()
    }

    fn one_cpu(&self, total: &Sensor) -> Cpu {
        let base = total.key.trim_end_matches("_cpu_total");
        // AMD says Tctl, Intel its package. Without a temperature Intel's power has the short name, so its unit is not wrong there.
        let temp = ["_core__tctl_tdie", "_core__tctl"]
            .iter()
            .find_map(|tail| self.of(base, tail, "°C")?.live())
            .or_else(|| {
                self.first(base, &["_cpu_package", "_core_max"], "°C")?
                    .live()
            });
        let power = ["_cpu_package_power", "_package"]
            .iter()
            .find_map(|tail| self.of(base, tail, "W")?.live())
            .or_else(|| self.first(base, &["_cpu_package"], "W")?.live());
        let (cores, each) = self.cores(base);
        let clock = ["_cores__average_effective", "_cores__average"]
            .iter()
            .find_map(|tail| self.of(base, tail, "Hz")?.live())
            .or_else(|| mean(&each.values().filter_map(|c| c.clock).collect::<Vec<_>>()));
        Cpu {
            id: id_of_key(base),
            name: trimmed(&total.name, &[" CPU Total"]),
            load: total.base(),
            temp,
            limit: self.throttles_at(base),
            power,
            clock,
            peak: cores
                .iter()
                .filter_map(|c| c["load"].as_f64())
                .reduce(f64::max),
            cores,
        }
    }

    /// The rows of the threads, and what is told of each core by its number.
    fn cores(&self, base: &str) -> (Vec<Value>, BTreeMap<u32, Core>) {
        let head = format!("{base}_cpu_core__");
        // Intel's cores have a temperature by the same name, and that is another reading, not a wrong one.
        let mut loads: Vec<(u32, u32, &Sensor)> = self
            .libre
            .iter()
            .filter(|s| s.dimension() == Some("%"))
            .filter_map(|s| {
                let (core, thread) = core_and_thread(s.key.strip_prefix(&head)?)?;
                Some((core, thread, *s))
            })
            .collect();
        loads.sort_by_key(|(core, thread, _)| (*core, *thread));
        let each: BTreeMap<u32, Core> = loads
            .iter()
            .map(|(n, ..)| (*n, self.core(base, *n)))
            .filter(|(_, core)| core.is_there)
            .collect();
        // Where the threads are not told apart, two neighbours are one core: there are twice as many loads as cores then. Any other
        // number of them says nothing of which is which, and the core's readings stay out.
        let has_threads = loads.iter().any(|(_, thread, _)| *thread > 0);
        let is_row_a_core = has_threads || loads.len() == each.len();
        let core_of = |n: u32| match () {
            () if is_row_a_core => each.get(&n),
            () if loads.len() == each.len() * 2 => each.get(&n.div_ceil(2)),
            () => None,
        };
        let rows = loads
            .iter()
            .map(|(n, thread, load)| {
                let id = if *thread > 0 {
                    format!("{n}-{thread}")
                } else {
                    n.to_string()
                };
                let core = core_of(*n).copied().unwrap_or_default();
                row([
                    ("id", Some(json!(id))),
                    ("load", load.base().map(finite)),
                    ("clock", core.clock.map(finite)),
                    ("power", core.power.map(finite)),
                    ("voltage", core.voltage.map(finite)),
                ])
            })
            .collect();
        (rows, each)
    }

    /// AMD's cores are `core__3`, Intel's `cpu_core__3`. Only AMD tells a core's power, and the speed it has with the time it slept.
    fn core(&self, base: &str, n: u32) -> Core {
        let find = |tails: [String; 3], dimension: &str| {
            self.first(base, &tails.each_ref().map(String::as_str), dimension)
        };
        let clock = find(
            [
                format!("_core__{n}__effective"),
                format!("_core__{n}"),
                format!("_cpu_core__{n}_clock"),
            ],
            "Hz",
        )
        .or_else(|| self.first(base, &[&format!("_cpu_core__{n}")], "Hz"));
        let power = self.first(
            base,
            &[&format!("_core__{n}__smu"), &format!("_core__{n}_power")],
            "W",
        );
        let voltage = find(
            [
                format!("_core__{n}_vid"),
                format!("_cpu_core__{n}_voltage"),
                format!("_cpu_core__{n}"),
            ],
            "V",
        );
        Core {
            is_there: clock.or(power).or(voltage).is_some(),
            clock: clock.and_then(Sensor::live),
            power: power.and_then(Sensor::live),
            voltage: voltage.and_then(Sensor::live),
        }
    }

    /// Intel says how far each core is from its limit. AMD says nothing of one.
    fn throttles_at(&self, base: &str) -> Option<f64> {
        let tail = "_distance_to_tjmax";
        self.libre.iter().find_map(|s| {
            let core = s.key.strip_suffix(tail)?;
            number(core.strip_prefix(&format!("{base}_cpu_core__"))?)?;
            let temp = self.first(core, &[""], "°C")?.live()?;
            Some(temp + self.fits(s, "°C")?.base()?)
        })
    }
}

/// The core and thread of what follows `cpu_core__`: `3`, `3_thread__1` and `3_load`.
fn core_and_thread(rest: &str) -> Option<(u32, u32)> {
    if let Some((core, thread)) = rest.split_once("_thread__") {
        return Some((number(core)?, number(thread)?));
    }
    Some((number(rest.strip_suffix("_load").unwrap_or(rest))?, 0))
}
