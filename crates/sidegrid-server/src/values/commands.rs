//! What a source can be asked to do: held against what its source.json declares, and handed to it when it runs.
use super::{Values, lock};
use serde_json::{Map, Value, json};
use sidegrid_formats::embedded_sources;
use sidegrid_sources::deck::GONE;
use sidegrid_sources::{Asks, Command, Running};
use std::collections::HashMap;
use std::sync::Mutex;

/// The longest text a command is given.
const LONGEST: usize = 500;

/// The sources that run, by the id of each source.json they fill.
#[derive(Default)]
pub struct Commands(Mutex<HashMap<&'static str, (&'static str, Asks)>>);

/// Why something was not done.
#[derive(Debug, PartialEq, Eq)]
pub enum NotDone {
    /// There is no such command.
    Unknown,
    /// It is not given what it needs: why.
    Wrong(String),
    /// It has to be held, or touched twice: which.
    Confirm(String),
    /// Its source doesn't read now, or has too much to do.
    Stopped,
    /// It was sent, and came to nothing: why.
    Failed(String),
}

/// A command that is declared: the source that declares it, and how.
pub fn declared(command: &str) -> Option<(&'static str, &'static Value)> {
    let all = embedded_sources().iter();
    let mut found = all.filter_map(|(id, source)| {
        let found = source.get("commands")?.get(command)?;
        Some((id.as_str(), found))
    });
    found.next()
}

/// Whether a command is given what it needs, and nothing else.
pub fn check(
    command: &str,
    with: &Map<String, Value>,
    confirmed: bool,
) -> Result<&'static str, NotDone> {
    let (source, def) = declared(command).ok_or(NotDone::Unknown)?;
    check_with(def, command, with, confirmed).map(|()| source)
}

/// The same for one that is declared like this.
pub fn check_with(
    def: &Value,
    command: &str,
    with: &Map<String, Value>,
    confirmed: bool,
) -> Result<(), NotDone> {
    let empty = Map::new();
    let needs = def.get("with").and_then(Value::as_object).unwrap_or(&empty);
    let wrong = |why: String| Err(NotDone::Wrong(why));
    if let Some(key) = with.keys().find(|key| !needs.contains_key(*key)) {
        let key: String = key.chars().take(40).collect();
        return wrong(format!("{command} doesn't take \"{key}\"."));
    }
    for (key, param) in needs {
        let kind = param.get("type").unwrap_or(param).as_str();
        let Some(value) = with.get(key) else {
            if param.get("optional") == Some(&Value::Bool(true)) {
                continue;
            }
            return wrong(format!("{command} needs \"{key}\"."));
        };
        let fits = match kind {
            Some("number") => value.as_f64().is_some_and(f64::is_finite),
            Some("bool") => value.is_boolean(),
            _ => value.as_str().is_some_and(|t| t.len() <= LONGEST),
        };
        if !fits {
            return wrong(format!("\"{key}\" is not what {command} takes."));
        }
    }
    match def.get("confirm").and_then(Value::as_str) {
        Some(how) if !confirmed => Err(NotDone::Confirm(how.to_string())),
        _ => Ok(()),
    }
}

impl Commands {
    pub(super) fn reach<'a>(
        &self,
        running: impl Iterator<Item = ((&'static str, &'static [&'static str]), &'a Running)>,
    ) {
        let mut all = lock(&self.0);
        for ((id, fills), running) in running {
            all.extend(fills.iter().map(|fills| (*fills, (id, running.asks()))));
        }
    }
}

impl Values {
    /// Has every key go up that a page held which is gone.
    pub fn gone(&self, page: &str) {
        let by = json!({ "by": page });
        let by = by.as_object().cloned().unwrap_or_default();
        // One that doesn't read holds none.
        let _ = self.command("deck", GONE, by);
    }

    /// Hands a command that was checked to its source. One that doesn't run is not asked: it would do it whenever it is back.
    pub fn command(
        &self,
        source: &str,
        command: &str,
        with: Map<String, Value>,
    ) -> Result<(), NotDone> {
        let found = lock(&self.commands.0).get(source).cloned();
        let (reader, asks) = found.ok_or(NotDone::Stopped)?;
        let command = Command {
            name: command.to_string(),
            with: with.into(),
        };
        if self.look(|held, _, _| held.is_ok(reader)) && asks.command(command) {
            Ok(())
        } else {
            Err(NotDone::Stopped)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::{run, tests::server};
    use serde_json::json;
    use sidegrid_sources::{Context, Run, Source, State};
    use std::sync::{Arc, mpsc};
    use std::time::Duration;

    fn with(value: Value) -> Map<String, Value> {
        value.as_object().expect("an object").clone()
    }

    #[test]
    fn a_command_is_held_against_what_is_declared() {
        let ask = |command: &str, given: Value, confirmed| check(command, &with(given), confirmed);
        assert_eq!(
            ask("timer.start", json!({ "minutes": 5 }), false),
            Ok("timer")
        );
        assert_eq!(ask("timer.none", json!({}), false), Err(NotDone::Unknown));
        for given in [
            json!({ "minutes": "5" }),
            json!({ "minutes": 5, "more": 1 }),
        ] {
            let refused = ask("timer.start", given, false);
            assert!(matches!(refused, Err(NotDone::Wrong(_))), "{refused:?}");
        }
        let held = Err(NotDone::Confirm("hold".into()));
        assert_eq!(ask("obs.stream", json!({}), false), held);
        assert_eq!(ask("obs.stream", json!({}), true), Ok("obs"));
    }

    /// In the place of the timer: it only says what it was asked.
    struct Listens(mpsc::Sender<(String, Value)>);

    impl Source for Listens {
        fn id(&self) -> &'static str {
            "timer"
        }

        fn declares(&self) -> &'static [&'static str] {
            &["timer"]
        }

        fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
            Box::pin(async move {
                context.state(State::Ok { note: None });
                while let Some(command) = context.command().await {
                    let _ = self.0.send((command.name, command.with));
                }
                Ok(())
            })
        }
    }

    #[test]
    fn a_source_that_reads_is_handed_it_and_one_that_does_not_is_not_asked() {
        let (values, root) = server("commands");
        let ask = || values.command("timer", "timer.start", with(json!({ "minutes": 5 })));
        assert_eq!(ask(), Err(NotDone::Stopped), "nothing runs");
        let (say, said) = mpsc::channel();
        let running = run::Sources::start(vec![Arc::new(Listens(say))], &values).expect("started");
        let patience = Duration::from_secs(10);
        let began = std::time::Instant::now();
        while ask().is_err() {
            assert!(began.elapsed() < patience, "it runs");
            std::thread::sleep(Duration::from_millis(5));
        }
        let asked = said.recv_timeout(patience).expect("a command");
        assert_eq!(asked, ("timer.start".into(), json!({ "minutes": 5 })));
        let stopped = values.command("obs", "obs.mic", Map::new());
        assert_eq!(stopped, Err(NotDone::Stopped), "another one doesn't get it");
        running.stop();
        values.history.close();
        let _ = std::fs::remove_dir_all(&root);
    }
}
