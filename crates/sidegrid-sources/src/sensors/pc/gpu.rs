//! The graphics cards, and which of them does the work.
use super::auto::{AHEAD, LONG_LEAD, Memory};
use super::{Heat, Out, Pc, id_of_key, mean, number, row, trimmed};
use crate::reading::finite;
use crate::sensors::wire::Sensor;
use serde_json::{Value, json};
use std::time::Instant;

pub(super) const LOAD: &str = "_gpu_core_load";
/// The parts of a card that work by themselves, as they are called here and as Windows calls them in a sensor's key.
const ENGINES: [(&str, &str); 5] = [
    ("3d", "_d3d_3d"),
    ("copy", "_d3d_copy"),
    ("compute", "_d3d_compute"),
    ("decode", "_d3d_video_decode"),
    ("encode", "_d3d_video_encode"),
];

/// What one graphics card says.
struct Gpu {
    id: String,
    name: Option<String>,
    /// It has memory of its own, or is not one of those that sit in the processor.
    dedicated: bool,
    /// By its name it sits in the processor. Such a one can say that it has memory.
    inside: bool,
    load: Option<f64>,
    temp: Option<f64>,
    hotspot: Option<f64>,
    memtemp: Option<f64>,
    power: Option<f64>,
    limit: Option<f64>,
    /// How much of its power limit it takes.
    share: Option<f64>,
    clock: Option<f64>,
    memclock: Option<f64>,
    fan: Option<f64>,
    /// What its fans are told to do, in percent.
    duty: Option<f64>,
    vram: Option<f64>,
    total: Option<f64>,
    vram_load: Option<f64>,
    free: Option<f64>,
    /// What goes over PCIe to the card and from it, in bytes a second.
    bus: [Option<f64>; 2],
    /// How busy each part of it is, in the order of `ENGINES`.
    engines: [Option<f64>; ENGINES.len()],
}

impl<'a> Pc<'a> {
    pub(super) fn gpu(&self, out: &mut Out, memory: &mut Memory, now: Instant) -> Vec<Heat> {
        let found = self.ending(LOAD, "%");
        let mut all: Vec<Gpu> = found.iter().map(|load| self.one_gpu(load)).collect();
        self.limits(&mut all);
        let at = self.shown_gpu(&found, &all, memory, now);
        let shown = at.and_then(|at| all.get(at));
        let of = |field: fn(&Gpu) -> Option<f64>| shown.and_then(field);
        out.text("gpu.id", shown.map(|g| g.id.clone()));
        out.text("gpu.name", shown.and_then(|g| g.name.clone()));
        out.number("gpu.load", of(|g| g.load));
        out.number("gpu.temp", of(|g| g.temp));
        out.number("gpu.hotspot", of(|g| g.hotspot));
        out.number("gpu.memtemp", of(|g| g.memtemp));
        out.number("gpu.power", of(|g| g.power));
        out.number("gpu.power.limit", of(|g| g.limit));
        out.number("gpu.power.share", of(|g| g.share));
        out.number("gpu.clock", of(|g| g.clock));
        out.number("gpu.memclock", of(|g| g.memclock));
        out.number("gpu.fan", of(|g| g.fan));
        out.number("gpu.fan.duty", of(|g| g.duty));
        out.number("gpu.vram", of(|g| g.vram));
        out.number("gpu.vram.total", of(|g| g.total));
        out.number("gpu.vram.load", of(|g| g.vram_load));
        out.number("gpu.vram.free", of(|g| g.free));
        out.number("gpu.bus.to", of(|g| g.bus[0]));
        out.number("gpu.bus.from", of(|g| g.bus[1]));
        for (i, (name, _)) in ENGINES.iter().enumerate() {
            let load = shown.and_then(|g| g.engines[i]);
            out.number(&format!("gpu.engine.{name}"), load);
        }
        out.list("gpus", all.iter().map(Gpu::row).collect());
        // What sits in the processor is in the processor's heat and power already, unless there is nothing else.
        let heat = |(i, g): (usize, Gpu)| {
            (!g.inside || at == Some(i)).then(|| Heat {
                name: g.name.unwrap_or(g.id),
                temp: g.temp,
                limit: None,
                power: g.power,
                power_limit: g.limit,
                is_inside: g.inside,
            })
        };
        all.into_iter().enumerate().filter_map(heat).collect()
    }

    fn one_gpu(&self, load: &Sensor) -> Gpu {
        let base = load.key.trim_end_matches(LOAD);
        let at =
            |tail: &str, dimension: &str| self.of(base, tail, dimension).and_then(|s| s.live());
        // A fan that stands still reads 0, and that is a reading. A card with one fan gives it no number.
        let fans = |tail: &str, dimension: &str| -> Vec<f64> {
            let is_fan = |s: &&&Sensor| {
                let rest = s.key.strip_prefix(&format!("{base}_gpu_fan"));
                let rest = rest.and_then(|rest| rest.strip_suffix(tail));
                rest.is_some_and(|n| n.is_empty() || n.strip_prefix('_').and_then(number).is_some())
            };
            let all = self.libre.iter().filter(is_fan);
            let all = all.filter(|s| s.dimension() == Some(dimension));
            all.filter_map(|s| s.base()).collect()
        };
        let total = self
            .number(&format!("{base}_gpu_memory_total"), "iB")
            .filter(|m| *m > 0.0);
        let used = self.number(&format!("{base}_gpu_memory_used"), "iB");
        // On an AMD card the short name is the temperature of the memory, and its load has a longer one.
        let vram_load = self
            .first(base, &["_gpu_memory", "_gpu_memory_load"], "%")
            .and_then(Sensor::base)
            .or_else(|| Some(used? / total? * 100.0));
        Gpu {
            id: id_of_key(base),
            name: trimmed(&load.name, &[" GPU Core", " GPU Core Load"]),
            dedicated: total.is_some() || !integrated(&load.name),
            inside: integrated(&load.name),
            load: load.base(),
            temp: at("_gpu_core", "°C"),
            hotspot: at("_gpu_hot_spot", "°C"),
            memtemp: self
                .first(base, &["_gpu_memory_junction", "_gpu_memory"], "°C")
                .and_then(Sensor::live),
            power: at("_gpu_package", "W"),
            limit: None,
            share: at("_gpu_power", "%"),
            clock: at("_gpu_core_clock", "Hz"),
            memclock: at("_gpu_memory_clock", "Hz"),
            fan: mean(&fans("", "rpm")),
            duty: mean(&fans("_control", "%")),
            vram: used,
            total,
            vram_load,
            free: self.number(&format!("{base}_gpu_memory_free"), "iB"),
            bus: ["_gpu_pcie_rx", "_gpu_pcie_tx"].map(|tail| {
                // Nothing going over it is a reading.
                self.of(base, tail, "B/s").and_then(Sensor::base)
            }),
            engines: ENGINES.map(|(_, tail)| self.engine(base, tail)),
        }
    }

    /// The load of one engine. A card can have several of a kind, with a number behind each: then it is the busiest one's.
    fn engine(&self, base: &str, tail: &str) -> Option<f64> {
        let is_one = |s: &&&Sensor| {
            let rest = s.key.strip_prefix(base);
            let rest = rest.and_then(|rest| rest.strip_prefix(tail));
            rest.is_some_and(|n| {
                n.is_empty()
                    || n.trim_start_matches('_')
                        .bytes()
                        .all(|b| b.is_ascii_digit())
            })
        };
        let all = self.libre.iter().filter(is_one);
        let all = all.filter(|s| s.dimension() == Some("%"));
        all.filter_map(|s| s.base()).reduce(f64::max)
    }

    /// The frame-rate plugin knows the power limit of the card it watches, by the card's name. With two of that name nobody can say
    /// which it is.
    fn limits(&self, all: &mut [Gpu]) {
        let Some((name, limit)) = &self.watched else {
            return;
        };
        let is_it = |g: &Gpu| {
            let own = g.name.as_deref().unwrap_or_default();
            // The second of two is called "… #2".
            let one = own.rsplit_once(" #").filter(|(_, n)| number(n).is_some());
            one.map_or(own, |(one, _)| one).eq_ignore_ascii_case(name)
        };
        if all.iter().filter(|g| is_it(g)).count() != 1 {
            return;
        }
        for gpu in all.iter_mut().filter(|g| is_it(g)) {
            gpu.limit = Some(*limit);
            gpu.share = gpu.share.or_else(|| Some(gpu.power? / limit * 100.0));
        }
    }

    /// The card that the user named, or else the one that does the work, a dedicated one before one that sits in the processor. It
    /// stays that one until another has worked clearly more for some minutes.
    fn shown_gpu(
        &self,
        found: &[&'a Sensor],
        all: &[Gpu],
        memory: &mut Memory,
        now: Instant,
    ) -> Option<usize> {
        let keys: Vec<&str> = found.iter().map(|s| s.key.as_str()).collect();
        memory.only(&keys);
        let mut ranked: Vec<(usize, f64)> = all
            .iter()
            .zip(&keys)
            .map(|(gpu, key)| memory.work(key, gpu.load, now))
            .enumerate()
            .collect();
        ranked.sort_by(|(a, work_a), (b, work_b)| {
            let total = |i: usize| all[i].total.unwrap_or(0.0);
            (all[*b].dedicated.cmp(&all[*a].dedicated))
                .then(work_b.total_cmp(work_a))
                .then(total(*b).total_cmp(&total(*a)))
                .then_with(|| keys[*a].cmp(keys[*b]))
        });
        if let Some(named) = Self::named(found, LOAD, self.picks.gpu.as_deref()) {
            return keys.iter().position(|key| *key == named.key);
        }
        if memory.gpu.is_awaited(&keys, now) {
            return None;
        }
        let (first, work) = *ranked.first()?;
        let was = memory.gpu.key().map(str::to_string);
        let was = ranked
            .iter()
            .find(|(i, _)| Some(keys[*i]) == was.as_deref());
        let leader = match was {
            Some((i, _)) if all[first].dedicated && !all[*i].dedicated => {
                memory.gpu.take(keys[first]);
                first
            }
            Some((i, own)) if work < own + AHEAD => *i,
            _ => first,
        };
        let shown = memory.gpu.follow(keys[leader], &keys, now, LONG_LEAD);
        keys.iter().position(|key| *key == shown)
    }
}

impl Gpu {
    fn row(&self) -> Value {
        let mut own = row([
            ("id", Some(json!(self.id))),
            ("name", self.name.as_deref().map(Value::from)),
            ("load", self.load.map(finite)),
            ("temp", self.temp.map(finite)),
            ("hotspot", self.hotspot.map(finite)),
            ("memtemp", self.memtemp.map(finite)),
            ("power", self.power.map(finite)),
            ("power-limit", self.limit.map(finite)),
            ("power-share", self.share.map(finite)),
            ("clock", self.clock.map(finite)),
            ("memclock", self.memclock.map(finite)),
            ("fan", self.fan.map(finite)),
            ("fan-duty", self.duty.map(finite)),
            ("vram", self.vram.map(finite)),
            ("vram-total", self.total.map(finite)),
            ("vram-load", self.vram_load.map(finite)),
            ("vram-free", self.free.map(finite)),
            ("bus-to", self.bus[0].map(finite)),
            ("bus-from", self.bus[1].map(finite)),
        ]);
        for ((name, _), load) in ENGINES.iter().zip(self.engines) {
            if let Some(load) = load {
                own[format!("engine-{name}")] = finite(load);
            }
        }
        own
    }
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
    // An Arc card has a number with a letter ("Arc A770", "Arc Pro B50"). In a processor it has none, or another one ("Arc 140V"),
    // and there are two that look like a card's ("Arc B370", "Arc B390").
    let is_card = name.contains("arc")
        && !name.contains("b370")
        && !name.contains("b390")
        && words.iter().any(|w| {
            w.strip_prefix(['a', 'b'])
                .is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()))
        });
    let intel = name.contains("intel")
        && !is_card
        && ["uhd", "iris", "arc", "hd graphics"]
            .iter()
            .any(|w| name.contains(w));
    radeon || intel
}

#[test]
fn an_arc_card_is_not_in_the_processor() {
    let all = |names: [&str; 3]| names.map(integrated);
    let cards = [
        "Intel(R) Arc(TM) A770 Graphics",
        "Intel Arc B580",
        "Intel(R) Arc(TM) Pro A40",
    ];
    assert_eq!(all(cards), [false; 3]);
    let inside = [
        "Intel(R) Arc(TM) Graphics",
        "Intel(R) Arc(TM) 140V GPU",
        "Intel(R) Arc(TM) B390 GPU",
    ];
    assert_eq!(all(inside), [true; 3]);
}
