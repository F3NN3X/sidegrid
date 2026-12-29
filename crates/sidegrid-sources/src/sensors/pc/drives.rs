//! The drives.
use super::{Heat, Out, Pc, number, row, trimmed, unique};
use crate::reading::finite;
use serde_json::{Value, json};

impl Pc<'_> {
    /// The drives, as the rows of `drives`, and what each says for the lists that join parts.
    pub(super) fn drives(&self, out: &mut Out) -> Vec<Heat> {
        let found = self.ending("_used_space", "%");
        let names = unique(
            found
                .iter()
                .map(|s| trimmed(&s.name, &[" Used Space"]).unwrap_or_else(|| s.key.clone())),
        );
        let volumes = self.volumes();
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
            let limit = self
                .of(base, "_warning_temperature", "°C")
                .and_then(|s| s.live());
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
                ("read-total", at("_data_read", "iB").map(finite)),
                ("cycles", at("_power_on_count", "").map(finite)),
                (
                    "format",
                    total
                        .and_then(|total| format_of(&volumes, total))
                        .map(Value::from),
                ),
                ("hours", hours.map(finite)),
                ("spare", at("_available_spare", "%").map(finite)),
                ("limit", limit.map(finite)),
            ]));
            temps.push(Heat {
                name: name.clone(),
                temp,
                limit,
                power: None,
                power_limit: None,
                is_inside: false,
            });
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
            temps.iter().filter_map(|d| d.temp).reduce(f64::max),
        );
        temps
    }

    /// The volumes that InfoPanel's own plugin knows, each with its size and how it is formatted. They have letters, and no drive.
    fn volumes(&self) -> Vec<(f64, String)> {
        let all = self.by_key.keys();
        let ids = all.filter_map(|key| {
            key.strip_prefix(VOLUMES)?
                .strip_suffix(".format")
                .filter(|id| !id.contains('.'))
        });
        let one = |id: &str| {
            let of = |what: &str| self.by_key.get(format!("{VOLUMES}{id}.{what}").as_str());
            let format = of("format")?.text.as_deref()?.trim();
            let size = of("total_size")?.base().filter(|size| *size > 0.0)?;
            (!format.is_empty() && format != "-").then(|| (size, format.to_string()))
        };
        ids.filter_map(one).collect()
    }
}

const VOLUMES: &str = "plugins.drive-info-plugin.";

/// How the drive of this size is formatted: when one volume is as large as it, or several that are all formatted the same. Sizes are
/// rounded, so a hundredth is no difference.
fn format_of(volumes: &[(f64, String)], total: f64) -> Option<String> {
    let is_as_large = |(size, _): &&(f64, String)| (size / total - 1.0).abs() < 0.01;
    let mut own = volumes.iter().filter(is_as_large).map(|(_, format)| format);
    let first = own.next()?;
    own.all(|other| other == first).then(|| first.clone())
}
