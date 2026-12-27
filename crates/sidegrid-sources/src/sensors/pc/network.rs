//! The network cards, and which of them is in use.
use super::auto::{LEAD, Memory};
use super::{Out, Pc, id_of_key, row, trimmed, unique};
use crate::reading::finite;
use crate::sensors::wire::Sensor;
use serde_json::json;
use std::time::Instant;

impl Pc<'_> {
    pub(super) fn network(&self, out: &mut Out, memory: &mut Memory, now: Instant) {
        let found = self.ending("_download_speed", "B/s");
        let names = unique(
            found
                .iter()
                .map(|s| trimmed(&s.name, &[" Download Speed"]).unwrap_or_else(|| s.key.clone())),
        );
        let base_of = |s: &Sensor| s.key.trim_end_matches("_download_speed").to_string();
        let mut rows = Vec::new();
        for (sensor, name) in found.iter().zip(&names) {
            let base = base_of(sensor);
            let at = |tail: &str, dimension: &str| {
                self.number(&format!("{base}{tail}"), dimension).map(finite)
            };
            rows.push(row([
                ("id", Some(json!(id_of_key(&base)))),
                ("name", Some(json!(name))),
                ("down", sensor.base().map(finite)),
                ("up", at("_upload_speed", "B/s")),
                ("down-total", at("_data_downloaded", "iB")),
                ("up-total", at("_data_uploaded", "iB")),
                ("use", at("_network_utilization", "%")),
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
        // By the name the list has, where the second of two alike has a number. One that is gone leaves it to Auto.
        let pick = self.picks.adapter.as_deref();
        let listed = names
            .iter()
            .position(|name| pick.is_some_and(|pick| name.eq_ignore_ascii_case(pick)));
        let named = listed.map(|at| found[at]);
        let among: Vec<&Sensor> = match named.or(Self::named(&found, "_download_speed", pick)) {
            Some(named) => vec![named],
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
            let key = memory.net.follow(&leader.key, &keys, now, LEAD);
            found
                .iter()
                .find(|s| s.key == key)
                .copied()
                .unwrap_or(leader)
        });
        let at = |tail: &str, dimension: &str| {
            shown.and_then(|s| self.number(&format!("{}{tail}", base_of(s)), dimension))
        };
        out.text("net.id", shown.map(|s| id_of_key(&base_of(s))));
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
}

/// A card that is not one of the PC's own: loopback, Hyper-V, a VPN or Bluetooth.
fn is_virtual(sensor: &Sensor) -> bool {
    let name = format!("{} {}", sensor.key, sensor.name).to_ascii_lowercase();
    ["loopback", "vethernet", "vpn", "bluetooth"]
        .iter()
        .any(|w| name.contains(w))
}
