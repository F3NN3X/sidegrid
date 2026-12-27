//! The programs with the sensors of a PC: which there are, and whether one answers at an address.
use super::answer::{Answer, json};
use super::{Shared, said};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::{Value, json as value};
use sidegrid_formats::types::{WireSensorTry, WireTried};
use sidegrid_sources::{Host, SensorProgram, infopanel, rust_panel, sensor_programs, try_sensors};
use std::sync::Arc;

type App = State<Arc<Shared>>;

pub async fn programs(State(shared): App) -> Answer {
    let chosen = shared.values.setting("network.data.address");
    let connected = shared.values.saved.of(infopanel::ID);
    let chosen = chosen.as_ref().and_then(Value::as_str);
    let programs = sensor_programs(chosen, connected.first()).await;
    let one = |program: SensorProgram| {
        let mut told = value!({ "address": program.address, "main": program.main, "answers": program.answers });
        if let Some(title) = program.title {
            told["title"] = title.into();
        }
        told
    };
    let programs: Vec<_> = programs.into_iter().map(one).collect();
    Ok(json(StatusCode::OK, &value!({ "programs": programs })))
}

/// Asks once, and saves nothing.
pub async fn attempt(State(shared): App, body: Bytes) -> Answer {
    let asked: WireSensorTry = said(&body)?;
    let connected = shared.values.saved.of(infopanel::ID);
    let panel = shared.values.saved.of(rust_panel::ID);
    let came = try_sensors(&asked.address, connected.first(), panel.first()).await;
    let ok = came.is_ok();
    let (say, pairs) = match came {
        Ok(say) => (say, None),
        Err(why) => (why.say, why.pairs.then_some(true)),
    };
    let certificate = None;
    Ok(json(
        StatusCode::OK,
        &WireTried {
            ok,
            say,
            certificate,
            pairs,
        },
    ))
}
