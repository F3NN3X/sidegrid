//! Runs every source for some seconds (the first argument, 10 when left out) and prints what each published. The first half
//! has nothing wanted, in the second every page wants everything, so the meters and the spectrum are read; the second argument
//! `wanted` makes it all wanted from the start. Counts, CPU and memory only, never what a value says.
//!   cargo run -p sidegrid-sources --example run -- 60
//! The third argument is a list of source ids to run, such as `audio,media`, and all of them when left out.
//! With a fourth, such as `audio.spectrum`, pages want only these values in the second half.
//! The sensor API is asked at the addresses of Rust Panel and InfoPanel, with GET only. Nothing is ever sent to this PC's sound,
//! its media or Wave Link.
use serde_json::Value;
use sidegrid_sources::{Recorder, State, all, start};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let seconds: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(10);
    let host = Arc::new(Recorder::new());
    host.set_wanted(std::env::args().nth(2).as_deref() == Some("wanted"));
    let running: Vec<_> = all()
        .into_iter()
        .filter(|source| {
            std::env::args()
                .nth(3)
                .is_none_or(|only| only.split(',').any(|id| id == source.id()))
        })
        .map(|source| start(source, host.clone()))
        .collect();
    tokio::time::sleep(Duration::from_secs(seconds / 2)).await;
    let (first, first_use) = (host.counts(), usage());
    match std::env::args().nth(4) {
        Some(names) => host.want_only(&names.split(',').collect::<Vec<_>>()),
        None => host.set_wanted(true),
    }
    tokio::time::sleep(Duration::from_secs(seconds - seconds / 2)).await;
    let (second_use, counts) = (usage(), host.counts());
    println!("first half, nothing wanted: {first_use}");
    println!("second half, everything wanted: {second_use}");
    for (source, (readings, _)) in &first {
        let after = counts.get(source).map_or(0, |c| c.0);
        println!(
            "{source}: {readings} readings in the first half, {} in the second",
            after - readings
        );
    }
    let values = host.values();
    for running in running {
        running.stop().await;
    }

    for (source, (readings, calls)) in counts {
        println!("{source}: {readings} readings in {calls} calls");
    }
    for prefix in [
        "audio.",
        "media.",
        "wavelink.",
        "timer.",
        "programs",
        "net.cards",
        "display.",
        "pc.uptime",
    ] {
        let of: Vec<_> = values
            .iter()
            .filter(|(n, _)| n.starts_with(prefix))
            .collect();
        let rows: usize = of
            .iter()
            .filter_map(|(_, v)| v.as_array())
            .map(Vec::len)
            .sum();
        let known = of.iter().filter(|(_, v)| !v.is_null()).count();
        println!(
            "{prefix} {} values, {known} not empty, {rows} rows in its lists",
            of.len()
        );
    }
    let described = host.described();
    let sensors: Vec<_> = values
        .keys()
        .filter(|n| n.starts_with("sensors."))
        .collect();
    let complete = described
        .values()
        .filter(|d| !d.label.is_empty() && (d.unit.is_some() || d.suffix.is_none()))
        .count();
    let known: BTreeSet<_> = described.values().filter_map(|d| d.unit).collect();
    println!(
        "sensors: {} readings, {} described, {} with a label, a type and a base unit",
        sensors.len(),
        described.len(),
        complete
    );
    println!(
        "base units seen: {}",
        known.into_iter().collect::<Vec<_>>().join(" ")
    );
    println!(
        "empty: {} of {} values",
        values.values().filter(|v| **v == Value::Null).count(),
        values.len()
    );
    let mut last = std::collections::BTreeMap::new();
    last.extend(host.states());
    for (source, state) in last {
        match state {
            State::Ok { note: Some(note) } => println!("{source}: ok, {note}"),
            State::Stopped { code, say } => println!("{source}: stopped, {code}: {say}"),
            other => println!("{source}: {other:?}"),
        }
    }
    for line in host.log() {
        println!("log: {line}");
    }
}

/// This process's CPU seconds so far and its memory, as PowerShell reads them.
fn usage() -> String {
    let command = format!(
        "$p = Get-Process -Id {}; '{{0:N2}} cpu seconds so far, {{1:N0}} MB' -f $p.CPU, ($p.WorkingSet64 / 1MB)",
        std::process::id()
    );
    std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", &command])
        .output()
        .map_or_else(
            |e| e.to_string(),
            |o| String::from_utf8_lossy(&o.stdout).trim().to_string(),
        )
}
