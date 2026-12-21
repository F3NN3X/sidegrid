//! Runs every source for some seconds (the first argument, 10 when left out) and prints what each published.
//!   cargo run -p sidegrid-sources --example run -- 60
//! The sensor API is asked at the addresses of Rust Panel and InfoPanel, with GET only.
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
    let running: Vec<_> = all()
        .into_iter()
        .map(|source| start(source, host.clone()))
        .collect();
    tokio::time::sleep(Duration::from_secs(seconds)).await;
    let values = host.values();
    for running in running {
        running.stop().await;
    }

    for (source, (readings, calls)) in host.counts() {
        println!("{source}: {readings} readings in {calls} calls");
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
