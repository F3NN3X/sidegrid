//! The helper process: one script, served over stdin and stdout.
use crate::engine::Engine;
use crate::wire::{self, trouble_to_wire};
use crate::{Extras, Limits, Trouble};
use serde_json::{Map, Value as Json, json};
use std::io::{self, BufReader, Write};
use std::process::ExitCode;
use std::time::Duration;

/// Serves a script until the host closes the pipe. The host starts it, sends `load` and then `call`s, and answers its asks.
pub fn serve() -> ExitCode {
    let mut input = BufReader::new(io::stdin().lock());
    let mut output = io::stdout().lock();
    let mut engine: Option<Engine> = None;
    loop {
        let message = match wire::read(&mut input) {
            Ok(Some(message)) => message,
            Ok(None) => return ExitCode::SUCCESS,
            Err(_) => return ExitCode::from(2),
        };
        #[cfg(feature = "probe")]
        if let Some(probe) = message.get("probe") {
            let reply = json!({ "probed": probe::tried(probe) });
            if wire::write(&mut output, &reply).is_err() {
                return ExitCode::from(2);
            }
            continue;
        }
        let reply = if let Some(load) = message.get("load") {
            match load_script(load) {
                Ok(loaded) => {
                    let exports: Vec<Json> = loaded
                        .exports()
                        .iter()
                        .map(|(name, function)| json!([name, function]))
                        .collect();
                    engine = Some(loaded);
                    json!({ "loaded": { "exports": exports } })
                }
                Err(why) => json!({ "trouble": trouble_to_wire(&why) }),
            }
        } else if let Some(call) = message.get("call") {
            let Some(engine) = engine.as_mut() else {
                return ExitCode::from(2);
            };
            match run_call(engine, call, &mut input, &mut output) {
                Ok(done) => done,
                Err(Stop::Trouble(why)) => json!({ "trouble": trouble_to_wire(&why) }),
                Err(Stop::Gone) => return ExitCode::from(2),
            }
        } else {
            return ExitCode::from(2);
        };
        if wire::write(&mut output, &reply).is_err() {
            return ExitCode::from(2);
        }
    }
}

enum Stop {
    Trouble(Trouble),
    /// The pipe broke, or the host said something that makes no sense.
    Gone,
}

fn load_script(load: &Json) -> Result<Engine, Trouble> {
    let source = load["source"].as_str().unwrap_or_default();
    let limits = &load["limits"];
    let number = |key: &str| limits[key].as_u64().unwrap_or_default();
    let limits = Limits {
        memory: number("memory") as usize,
        stack: number("stack") as usize,
        time: Duration::from_millis(number("time")),
        ..Limits::default()
    };
    let modules: Vec<(String, String)> = load["modules"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            Some((
                m["name"].as_str()?.to_string(),
                m["source"].as_str()?.to_string(),
            ))
        })
        .collect();
    Engine::load(source, &modules, limits)
}

fn run_call(
    engine: &mut Engine,
    call: &Json,
    input: &mut impl std::io::BufRead,
    output: &mut impl Write,
) -> Result<Json, Stop> {
    let object = |key: &str| call[key].as_object().cloned().unwrap_or_default();
    engine.set_notes(call["notes"].clone());
    let extras = Extras {
        last: object("last"),
        fields: object("fields"),
    };
    let function = call["function"].as_str().unwrap_or_default().to_string();
    let mut broke = false;
    let mut asker = |name: &str, params: &Json| -> Result<Json, Trouble> {
        let asked = json!({ "ask": { "name": name, "params": params } });
        if wire::write(output, &asked).is_err() {
            broke = true;
            return Err(Trouble::Refused("gone".into()));
        }
        match wire::read(input) {
            Ok(Some(reply)) => match reply.get("answer") {
                Some(answer) if answer.get("ok").is_some() => Ok(answer["ok"].clone()),
                Some(answer) => Err(Trouble::Refused(
                    answer["error"].as_str().unwrap_or("refused").to_string(),
                )),
                None => {
                    broke = true;
                    Err(Trouble::Refused("gone".into()))
                }
            },
            _ => {
                broke = true;
                Err(Trouble::Refused("gone".into()))
            }
        }
    };
    let outcome = engine.call(&function, &call["args"], &extras, &mut asker);
    if broke {
        return Err(Stop::Gone);
    }
    let outcome = outcome.map_err(Stop::Trouble)?;
    let earlier: Map<String, Json> = outcome
        .earlier
        .iter()
        .map(|(name, readings)| {
            let pairs: Vec<Json> = readings.iter().map(|(t, v)| json!([t, v])).collect();
            (name.clone(), Json::Array(pairs))
        })
        .collect();
    Ok(json!({ "done": {
        "value": outcome.value, "log": outcome.log, "earlier": earlier, "notes": engine.notes(),
    } }))
}

/// What the helper can reach, by trying. Only in a build made for the test that wants to know.
#[cfg(feature = "probe")]
mod probe {
    use serde_json::{Value as Json, json};
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration;

    pub fn tried(what: &Json) -> Json {
        let path = what["path"].as_str().unwrap_or_default();
        let net: SocketAddr = "1.1.1.1:443".parse().expect("an address");
        json!({
            "read": std::fs::read(path).is_ok(),
            "write": std::fs::write(format!("{path}.written"), b"x").is_ok(),
            "net": TcpStream::connect_timeout(&net, Duration::from_millis(1500)).is_ok(),
        })
    }
}
