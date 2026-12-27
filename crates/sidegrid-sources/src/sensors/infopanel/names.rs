//! What a sensor of InfoPanel 2 is called here. It is what Rust Panel calls the same one, so that a screen goes on when somebody changes
//! from one program to the other: `libre:/gpu-nvidia/0/load/0` of "Acme X1", "GPU Core" is `libre.acme_x1_gpu_core_load`.
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

/// One entry of its list.
#[derive(Debug, Clone, Default)]
pub struct Entry {
    pub key: String,
    /// The device it belongs to.
    pub group: String,
    pub name: String,
}

/// The kinds of LibreHardwareMonitor, as its identifiers have them. Several sensors of a device can have one name ("GPU Core" is a
/// temperature, a load and a clock): the first of these keeps it, and the others have their kind behind it.
const KINDS: [&str; 21] = [
    "temperature",
    "load",
    "power",
    "clock",
    "fan",
    "control",
    "voltage",
    "current",
    "throughput",
    "data",
    "smalldata",
    // Of these none comes before another.
    "frequency",
    "flow",
    "level",
    "factor",
    "timespan",
    "timing",
    "energy",
    "noise",
    "conductivity",
    "humidity",
];
const RANKED: usize = 11;

/// What InfoPanel's own plugins were in 1.x is a part of InfoPanel 2.
const WAS_A_PLUGIN: [(&str, &str); 6] = [
    ("clock/", "clock-plugin.clock."),
    ("drives/", "drive-info-plugin."),
    ("system-info/", "system-info-plugin."),
    ("volume/", "volume-plugin."),
    ("network/public/", "network-info-plugin.public-ip."),
    ("network/", "network-info-plugin."),
];

/// The key and the name of each, in the same order. None for one that has no name at all.
pub fn all(entries: &[Entry]) -> Vec<Option<(String, String)>> {
    let mut found = vec![None; entries.len()];
    libre(entries, &mut found);
    hwinfo(entries, &mut found);
    let connected: HashSet<&str> = { entries.iter() }
        .filter(|entry| entry.key.contains("/ipv"))
        .filter_map(|entry| adapter(&entry.key))
        .collect();
    let is_idle = |entry: &Entry| adapter(&entry.key).is_some_and(|id| !connected.contains(id));
    for (entry, found) in entries.iter().zip(&mut found) {
        if is_idle(entry) {
            continue;
        }
        if let Some(rest) = entry.key.strip_prefix("plugin:/") {
            *found = Some((format!("plugins.{}", dotted(rest)), clean(&entry.name)));
        } else if let Some(rest) = entry.key.strip_prefix("infopanel:/") {
            let mut were = WAS_A_PLUGIN.iter();
            let was = were.find_map(|(now, was)| Some((was, rest.strip_prefix(now)?)));
            let key = match was {
                Some((was, rest)) => format!("plugins.{was}{}", dotted(rest)),
                None => format!("infopanel.{}", dotted(rest)),
            };
            // "Load" alone says nothing: the device is told too.
            let name = clean(&format!("{} {}", entry.group, entry.name));
            *found = Some((key, name));
        }
    }
    found
}

/// The network adapter that something is said of. Windows has dozens that are parts of others, and those have no address of their own:
/// nobody looks for them in a list.
fn adapter(key: &str) -> Option<&str> {
    let (id, _) = key.strip_prefix("infopanel:/network/")?.split_once('/')?;
    (id != "public").then_some(id)
}

fn dotted(path: &str) -> String {
    path.replace('/', ".")
}

/// Without control characters, and with one space where there were more.
fn clean(name: &str) -> String {
    let shown: String = name.chars().filter(|c| !c.is_control()).collect();
    shown.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Small letters and digits, and an underline for each other character, but none at the ends.
fn slug(name: &str) -> String {
    let letter = |c: char| {
        let mut small = c.to_lowercase();
        let one = small.next().filter(|_| small.next().is_none()).unwrap_or(c);
        if one.is_alphabetic() || one.is_ascii_digit() {
            one
        } else {
            '_'
        }
    };
    let whole: String = name.chars().map(letter).collect();
    whole.trim_matches('_').to_string()
}

/// One that waits for its key.
struct Waiting<Order> {
    at: usize,
    slug: String,
    name: String,
    order: Order,
    /// What is put behind the slug when another one has it, one after the other until nobody does.
    more: [String; 2],
}

/// Of those with one slug the first in their order has it, and the others get more behind it.
fn tell_apart<Order: Ord>(
    source: &str,
    waiting: Vec<Waiting<Order>>,
    found: &mut [Option<(String, String)>],
) {
    let mut groups: Vec<Vec<Waiting<Order>>> = Vec::new();
    let mut places = HashMap::<String, usize>::new();
    for one in waiting.into_iter().filter(|one| !one.slug.is_empty()) {
        let at = *places.entry(one.slug.clone()).or_insert(groups.len());
        if at == groups.len() {
            groups.push(Vec::new());
        }
        groups[at].push(one);
    }
    let mut taken = HashSet::<String>::new();
    for mut group in groups {
        group.sort_by(|a, b| a.order.cmp(&b.order));
        for (n, one) in group.into_iter().enumerate() {
            let mut key = one.slug;
            for more in one.more.iter().filter(|_| n > 0) {
                if !more.is_empty() {
                    key = format!("{key}_{more}");
                }
                if !taken.contains(&key) {
                    break;
                }
            }
            taken.insert(key.clone());
            found[one.at] = Some((format!("{source}.{key}"), one.name));
        }
    }
}

/// The device, the kind and the number in an identifier such as `/lpc/nct6799d/0/fan/1`. One of two that share it has a name behind it.
fn parts(id: &str) -> Option<(&str, usize, &str)> {
    let mut start = 0;
    let mut segments = id.split('/').peekable();
    while let Some(segment) = segments.next() {
        let next = segments.peek().copied().unwrap_or_default();
        let is_number = !next.is_empty() && next.bytes().all(|b| b.is_ascii_digit());
        if start > 1
            && is_number
            && let Some(kind) = KINDS.iter().position(|kind| *kind == segment)
        {
            return Some((&id[..start - 1], kind, next));
        }
        start += segment.len() + 1;
    }
    None
}

/// Numbers in an identifier count as numbers: `/nvme/2` is before `/nvme/10`.
fn compare(one: &str, other: &str) -> Ordering {
    let each = one.split('/').zip(other.split('/'));
    let by_part = each.map(|(a, b)| match (a.parse::<u32>(), b.parse::<u32>()) {
        (Ok(a), Ok(b)) => a.cmp(&b),
        _ => a.cmp(b),
    });
    let first = { by_part }.find(|order| order.is_ne());
    first.unwrap_or_else(|| one.split('/').count().cmp(&other.split('/').count()))
}

fn libre(entries: &[Entry], found: &mut [Option<(String, String)>]) {
    let all: Vec<_> = entries
        .iter()
        .enumerate()
        .filter_map(|(at, entry)| {
            let id = entry.key.strip_prefix("libre:")?;
            Some((at, id, parts(id)?, entry))
        })
        .collect();
    // Two devices of one name: the first has it, and the next is "… #2".
    let mut known = HashSet::new();
    let each = all
        .iter()
        .map(|(_, _, (device, ..), entry)| (*device, entry));
    let mut devices: Vec<(String, &str)> = each
        .filter(|(device, _)| known.insert(*device))
        .map(|(device, entry)| (clean(&entry.group), device))
        .collect();
    devices.sort_by(|(_, a), (_, b)| compare(a, b));
    let mut seen = HashMap::<String, usize>::new();
    let names: HashMap<&str, String> = devices
        .into_iter()
        .map(|(name, id)| {
            let count = seen.entry(name.to_lowercase()).or_default();
            *count += 1;
            let own = match *count {
                1 => name,
                n => format!("{name} #{n}"),
            };
            (id, own)
        })
        .collect();
    let waiting = all.iter().map(|(at, id, (device, kind, number), entry)| {
        let name = clean(&format!("{} {}", names[device], entry.name));
        // Rust Panel has a load by this name too, which comes first. Not every InfoPanel has that.
        let is_second = KINDS[*kind] == "clock" && entry.name == "GPU Memory";
        let slug = slug(&name);
        Waiting {
            at: *at,
            slug: if is_second { slug + "_clock" } else { slug },
            name,
            order: ((*kind).min(RANKED), *id),
            more: [KINDS[*kind].to_string(), (*number).to_string()],
        }
    });
    tell_apart("libre", waiting.collect(), found);
}

/// `hwinfo:<remote>:<sensor>:<instance>:<reading>`, in HWiNFO's own order. A name that is there twice gets that of its device behind it.
fn hwinfo(entries: &[Entry], found: &mut [Option<(String, String)>]) {
    let waiting = entries.iter().enumerate().filter_map(|(at, entry)| {
        let mut parts = entry.key.strip_prefix("hwinfo:")?.split(':');
        let remote = parts.next()?;
        let instance = parts.nth(1)?.to_string();
        let name = clean(&entry.name);
        let own = slug(&name);
        // -1 is this PC.
        let is_far = !remote.starts_with('-') && !own.is_empty();
        let (slug_of, name) = match is_far {
            true => (
                format!("r{remote}_{own}"),
                format!("Remote {remote}: {name}"),
            ),
            false => (own, name),
        };
        Some(Waiting {
            at,
            slug: slug_of,
            name,
            order: at,
            more: [slug(&clean(&entry.group)), instance],
        })
    });
    tell_apart("hwinfo", waiting.collect(), found);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(entries: &[(&str, &str, &str)]) -> Vec<String> {
        let entry = |(key, group, name): &(&str, &str, &str)| Entry {
            key: key.to_string(),
            group: group.to_string(),
            name: name.to_string(),
        };
        let entries: Vec<_> = entries.iter().map(entry).collect();
        let found = all(&entries).into_iter();
        found.flatten().map(|(key, _)| key).collect()
    }

    /// A screen names these: another key here, and it is empty after somebody changed to InfoPanel 2.
    #[test]
    fn a_sensor_is_called_what_rust_panel_calls_it() {
        assert_eq!(
            keys(&[
                ("libre:/gpu-nvidia/0/clock/0", "Acme X1", "GPU Core"),
                ("libre:/gpu-nvidia/0/load/0", "Acme X1", "GPU Core"),
                ("libre:/gpu-nvidia/0/temperature/0", "Acme X1", "GPU Core"),
                (
                    "libre:/amdcpu/0/temperature/2",
                    "Acme Core 8",
                    "Core (Tctl/Tdie)"
                ),
                ("libre:/nvme/10/load/30", "Acme SSD", "Used Space"),
                ("libre:/nvme/2/load/30", "Acme SSD", "Used Space"),
                (
                    "libre:/gpu-nvidia/0/load/3/GPU Memory",
                    "Acme X1",
                    "GPU Memory"
                ),
                ("libre:/gpu-nvidia/1/clock/4", "Acme X2", "GPU Memory"),
                ("infopanel:/network/a1/ipv4-0", "Ethernet", "IPv4 Address"),
                ("infopanel:/network/b2/name", "A part of another", "Name"),
                ("hwinfo:-1:5:0:1", "Drive: Acme [C:]", "Read Activity"),
                ("hwinfo:-1:6:0:1", "Drive: Other", "Read Activity"),
                ("hwinfo:2:6:0:9", "Drive: Other", "Read Activity"),
                ("plugin:/Acme.FPS/fps/fps", "FPS", "Frames"),
                ("infopanel:/drives/c/format", "C:", "Format"),
                ("infopanel:/engine/cpu", "InfoPanel engine", "CPU"),
            ]),
            [
                "libre.acme_x1_gpu_core_clock",
                "libre.acme_x1_gpu_core_load",
                "libre.acme_x1_gpu_core",
                "libre.acme_core_8_core__tctl_tdie",
                "libre.acme_ssd__2_used_space",
                "libre.acme_ssd_used_space",
                "libre.acme_x1_gpu_memory",
                "libre.acme_x2_gpu_memory_clock",
                "plugins.network-info-plugin.a1.ipv4-0",
                "hwinfo.read_activity",
                "hwinfo.read_activity_drive__other",
                "hwinfo.r2_read_activity",
                "plugins.Acme.FPS.fps.fps",
                "plugins.drive-info-plugin.c.format",
                "infopanel.engine.cpu",
            ]
        );
    }
}
