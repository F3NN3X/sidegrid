//! The host's half: starts the helper process, talks to it, and ends it when it has had its time.
use crate::job::Job;
use crate::launch::{self, Shut};
use crate::wire::{self, MOST_MESSAGE, clean, trouble_from_wire};
use crate::{Asker, Extras, LARGEST_JSON, Limits, MOST_ASKS, MOST_NOTES, Outcome, Trouble};
use serde_json::{Map, Value as Json, json};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// A script longer than this is not read.
pub const LARGEST_SOURCE: usize = 256 * 1024;

/// How to start the helper: a program and its arguments. The `sidegrid` command starts itself with `--script-helper`.
#[derive(Debug, Clone)]
pub struct Helper {
    program: PathBuf,
    args: Vec<OsString>,
}

impl Helper {
    pub fn new(
        program: impl Into<PathBuf>,
        args: impl IntoIterator<Item = impl Into<OsString>>,
    ) -> Self {
        Self {
            program: program.into(),
            args: args.into_iter().map(Into::into).collect(),
        }
    }

    /// The running program itself, started with this first argument.
    pub fn this_program(argument: &str) -> std::io::Result<Self> {
        Ok(Self::new(std::env::current_exe()?, [argument]))
    }
}

/// A script that has been read and found to be a module. Its helper process is kept between calls, and started again when
/// a call has ended it.
pub struct Script {
    helper: Helper,
    source: String,
    modules: Vec<(String, String)>,
    limits: Limits,
    notes: Json,
    exports: Vec<(String, bool)>,
    process: Option<Process>,
}

impl std::fmt::Debug for Script {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Script")
            .field("exports", &self.exports)
            .finish()
    }
}

/// What the host holds of a running helper.
struct Process {
    process: launch::Process,
    /// What is to be written to the helper. A thread of its own writes it, so a helper that does not read cannot hold the host.
    writer: Sender<Json>,
    messages: Receiver<Result<Json, String>>,
    shut: Shut,
    _job: Job,
}

impl Drop for Process {
    fn drop(&mut self) {
        // The threads end with the pipes.
        self.process.kill();
    }
}

impl Script {
    /// Reads an ES module in a helper. It is run once for that, so a top level that fails is found at once.
    pub fn load(source: &str, limits: Limits, helper: &Helper) -> Result<Self, Trouble> {
        Self::load_with(source, &[], limits, helper)
    }

    /// The same, with other modules the script may import by their names, and nothing else.
    pub fn load_with(
        source: &str,
        modules: &[(&str, &str)],
        limits: Limits,
        helper: &Helper,
    ) -> Result<Self, Trouble> {
        if source.len() > LARGEST_SOURCE || modules.iter().any(|(_, s)| s.len() > LARGEST_SOURCE) {
            return Err(Trouble::Value("the script is larger than 256 KB".into()));
        }
        let mut script = Self {
            helper: helper.clone(),
            source: source.to_string(),
            modules: modules
                .iter()
                .map(|(n, s)| (n.to_string(), s.to_string()))
                .collect(),
            limits,
            notes: Json::Object(Map::new()),
            exports: Vec::new(),
            process: None,
        };
        script.start()?;
        Ok(script)
    }

    /// What the module exports, with whether each is a function.
    pub fn exports(&self) -> &[(String, bool)] {
        &self.exports
    }

    /// How far the helper that runs now is shut in, or none when none runs.
    pub fn shut(&self) -> Option<Shut> {
        self.process.as_ref().map(|p| p.shut)
    }

    /// What the helper can do, by asking it to try: read a file, write beside it, and reach the network.
    #[cfg(feature = "probe")]
    pub fn probe(&mut self, path: &std::path::Path) -> Result<Json, Trouble> {
        let started = Instant::now();
        let budget = self.limits.time + self.limits.margin + Duration::from_secs(3);
        let answer = self.exchange(&json!({ "probe": { "path": path } }), budget, started)?;
        Ok(answer["probed"].clone())
    }

    /// The notes as they are kept.
    pub fn notes(&self) -> &Json {
        &self.notes
    }

    /// Runs one exported function. It may be async. `asker` answers what it asks for.
    pub fn call(
        &mut self,
        function: &str,
        args: &Json,
        extras: &Extras,
        asker: &mut Asker<'_>,
    ) -> Result<Outcome, Trouble> {
        if self.process.is_none() {
            self.start()?;
        }
        let started = Instant::now();
        let message = json!({ "call": {
            "function": function, "args": args, "last": extras.last, "fields": extras.fields, "notes": self.notes,
        } });
        let (outcome, notes) = self.converse(&message, started, asker)?;
        self.notes = notes;
        Ok(outcome)
    }

    /// Starts a helper, shut in as far as it will run, and has it read the script.
    fn start(&mut self) -> Result<(), Trouble> {
        let mut last = None;
        for shut in launch::LEVELS {
            match self.start_in(shut) {
                // It started and could not run there: the next way.
                Err(why @ Trouble::Helper(_)) => last = Some(why),
                other => return other,
            }
        }
        Err(last
            .unwrap_or_else(|| Trouble::Helper("the helper process could not be started".into())))
    }

    fn start_in(&mut self, shut: Shut) -> Result<(), Trouble> {
        let gone = |why: String| {
            Trouble::Helper(format!(
                "the script's helper process could not be started: {why}"
            ))
        };
        let job = Job::new(self.limits.process_memory).map_err(|e| gone(e.to_string()))?;
        let launched = launch::start(
            shut,
            &self.helper.program,
            &self.helper.args,
            &std::env::temp_dir(),
            &job,
        )
        .map_err(|e| gone(e.to_string()))?;
        let launch::Launched {
            mut stdin,
            stdout,
            process,
            shut,
        } = launched;
        // One message at a time each way, so what the helper sends is read no faster than it is looked at.
        let (sender, messages) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut stdout = BufReader::new(stdout);
            loop {
                match wire::read(&mut stdout) {
                    Ok(Some(message)) => {
                        if sender.send(Ok(message)).is_err() {
                            return;
                        }
                    }
                    Ok(None) => {
                        let _ = sender.send(Err("it ended".into()));
                        return;
                    }
                    Err(why) => {
                        let _ = sender.send(Err(why.to_string()));
                        return;
                    }
                }
            }
        });
        let (writer, to_write) = mpsc::channel::<Json>();
        std::thread::spawn(move || {
            while let Ok(message) = to_write.recv() {
                if wire::write(&mut stdin, &message).is_err() {
                    return;
                }
            }
        });
        self.process = Some(Process {
            process,
            writer,
            messages,
            shut,
            _job: job,
        });
        let modules: Vec<Json> = self
            .modules
            .iter()
            .map(|(name, source)| json!({ "name": name, "source": source }))
            .collect();
        let load = json!({ "load": { "source": self.source, "modules": modules, "limits": {
            "memory": self.limits.memory, "stack": self.limits.stack, "time": self.limits.time.as_millis() as u64,
        } } });
        let started = Instant::now();
        let answer = self.exchange(&load, self.limits.time + self.limits.margin, started)?;
        match answer.get("loaded") {
            Some(loaded) => {
                let exports: Vec<(String, bool)> = loaded["exports"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|e| Some((e[0].as_str()?.to_string(), e[1].as_bool()?)))
                    .collect();
                if exports.len() > 1000 || exports.iter().any(|(name, _)| name.len() > 200) {
                    self.process = None;
                    return Err(past_a_limit("its list of exports"));
                }
                self.exports = exports;
                Ok(())
            }
            None => {
                let why = answer.get("trouble").map_or_else(
                    || {
                        Trouble::Helper(
                            "the helper answered with something that is not understood".into(),
                        )
                    },
                    trouble_from_wire,
                );
                if matches!(why, Trouble::Helper(_)) {
                    self.process = None;
                }
                Err(why)
            }
        }
    }

    /// One message sent, and the next one back, which has to come within `allowed`.
    fn exchange(
        &mut self,
        message: &Json,
        allowed: Duration,
        started: Instant,
    ) -> Result<Json, Trouble> {
        self.send(message)?;
        self.receive(allowed, started)
    }

    fn send(&mut self, message: &Json) -> Result<(), Trouble> {
        if message.to_string().len() > MOST_MESSAGE {
            return Err(Trouble::Big);
        }
        let Some(process) = self.process.as_mut() else {
            return Err(Trouble::Helper(
                "the script's helper process is not running".into(),
            ));
        };
        if process.writer.send(message.clone()).is_err() {
            self.process = None;
            return Err(Trouble::Helper(
                "the script's helper process ended before it could be told what to do".into(),
            ));
        }
        Ok(())
    }

    /// The next message from the helper. When it takes longer than `allowed`, or longer than the call may take all told, the
    /// helper is stopped.
    fn receive(&mut self, allowed: Duration, started: Instant) -> Result<Json, Trouble> {
        let all = self.limits.total;
        let left = all.saturating_sub(started.elapsed());
        let wait = allowed.min(left);
        let Some(process) = self.process.as_ref() else {
            return Err(Trouble::Helper(
                "the script's helper process is not running".into(),
            ));
        };
        match process.messages.recv_timeout(wait) {
            Ok(Ok(message)) => Ok(message),
            Ok(Err(_)) | Err(RecvTimeoutError::Disconnected) => {
                self.process = None;
                Err(Trouble::Helper(
                    "the script's helper process ended on its own: the script crashed it, or used more than it may".into(),
                ))
            }
            Err(RecvTimeoutError::Timeout) => {
                self.process = None;
                let which = if left <= allowed {
                    format!(
                        "the call took longer than {} seconds all told",
                        all.as_secs()
                    )
                } else {
                    format!(
                        "the script did not answer within {} ms",
                        (self.limits.time + self.limits.margin).as_millis()
                    )
                };
                Err(Trouble::Helper(format!(
                    "{which}, and its helper process was stopped"
                )))
            }
        }
    }

    /// A call: sent, then every ask answered until the helper says it is done.
    fn converse(
        &mut self,
        message: &Json,
        started: Instant,
        asker: &mut Asker<'_>,
    ) -> Result<(Outcome, Json), Trouble> {
        let budget = self.limits.time + self.limits.margin;
        self.send(message)?;
        let mut used = Duration::ZERO;
        let mut asked = 0usize;
        loop {
            let began = Instant::now();
            let reply = self.receive(budget.saturating_sub(used), started)?;
            used += began.elapsed();
            if let Some(ask) = reply.get("ask") {
                asked += 1;
                if asked > MOST_ASKS {
                    self.process = None;
                    return Err(Trouble::Asks);
                }
                let name = clean(ask["name"].as_str().unwrap_or_default());
                // What the host spends answering is not the script's time.
                let answer = match asker(&name, &ask["params"]) {
                    Ok(value) if value.to_string().len() <= LARGEST_JSON => {
                        json!({ "answer": { "ok": value } })
                    }
                    Ok(_) => json!({ "answer": { "error": "big" } }),
                    // What failed is not told to the script, only what kind of failure it was.
                    Err(why) => json!({ "answer": { "error": why.kind() } }),
                };
                self.send(&answer)?;
            } else if let Some(done) = reply.get("done") {
                return match finish(done) {
                    Ok(finished) => Ok(finished),
                    Err(what) => {
                        self.process = None;
                        Err(past_a_limit(what))
                    }
                };
            } else if let Some(trouble) = reply.get("trouble") {
                return Err(trouble_from_wire(trouble));
            } else {
                self.process = None;
                return Err(Trouble::Helper(
                    "the helper answered with something that is not understood".into(),
                ));
            }
        }
    }
}

/// The host does not take it that the helper kept to its limits: it may have been taken over by the script. A message past
/// one ends the helper.
fn past_a_limit(what: &str) -> Trouble {
    Trouble::Helper(format!(
        "the script's helper process sent {what} past what is allowed, and was stopped"
    ))
}

/// What the helper sent as `done`, held to the limits again. The text of it was counted as it was read.
fn finish(done: &Json) -> Result<(Outcome, Json), &'static str> {
    let notes = done["notes"].clone();
    if notes.to_string().len() > MOST_NOTES {
        return Err("notes");
    }
    let lines = done["log"].as_array().map_or(&[][..], Vec::as_slice);
    if lines.len() > 200
        || lines
            .iter()
            .any(|l| l.as_str().is_none_or(|l| l.chars().count() > 500))
    {
        return Err("a log");
    }
    let log = lines.iter().filter_map(Json::as_str).map(clean).collect();
    let mut earlier = BTreeMap::new();
    let names = done["earlier"].as_object();
    if names.is_some_and(|n| n.len() > 50) {
        return Err("readings of too many values");
    }
    for (name, readings) in names.into_iter().flatten() {
        let readings = readings.as_array().map_or(&[][..], Vec::as_slice);
        if readings.len() > 10_000 {
            return Err("too many readings");
        }
        let mut pairs = Vec::with_capacity(readings.len());
        for reading in readings {
            match (
                reading.get(0).and_then(Json::as_f64),
                reading.get(1).and_then(Json::as_f64),
            ) {
                (Some(t), Some(v)) => pairs.push((t, v)),
                _ => return Err("a reading that is not two numbers"),
            }
        }
        earlier.insert(name.clone(), pairs);
    }
    Ok((
        Outcome {
            value: done["value"].clone(),
            log,
            earlier,
        },
        notes,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn done(log: Json, notes: Json, earlier: Json) -> Json {
        json!({ "value": 1, "log": log, "earlier": earlier, "notes": notes })
    }

    /// The helper may have been taken over by the script: what it sends is held to the limits again.
    #[test]
    fn what_the_helper_sends_is_held_to_the_limits_again() {
        let lines = |n: usize, len: usize| Json::Array(vec![json!("x".repeat(len)); n]);
        assert!(finish(&done(lines(200, 500), json!({}), json!({}))).is_ok());
        assert!(finish(&done(lines(201, 1), json!({}), json!({}))).is_err());
        assert!(finish(&done(lines(1, 501), json!({}), json!({}))).is_err());
        let big = json!({ "k": "x".repeat(MOST_NOTES) });
        assert!(finish(&done(json!([]), big, json!({}))).is_err());
        let many: Map<String, Json> = (0..51).map(|i| (format!("v{i}"), json!([]))).collect();
        assert!(finish(&done(json!([]), json!({}), Json::Object(many))).is_err());
        let readings = Json::Array(vec![json!([1, 2]); 10_001]);
        assert!(finish(&done(json!([]), json!({}), json!({ "a": readings }))).is_err());
        assert!(finish(&done(json!([]), json!({}), json!({ "a": [["x", 1]] }))).is_err());
    }

    /// A message with more parts than anyone sends fails as it is read.
    #[test]
    fn a_message_with_too_many_parts_is_not_read() {
        let many = format!("[{}]", vec!["1"; 600_000].join(","));
        assert!(wire::read(&mut std::io::Cursor::new(format!("{many}\n"))).is_err());
        assert!(wire::read(&mut std::io::Cursor::new("{\"a\":[1,2]}\n")).is_ok());
    }

    /// A helper that never reads cannot hold the host: what is sent is written from a thread of its own.
    #[cfg(windows)]
    #[test]
    fn a_helper_that_does_not_read_is_ended_at_its_deadline() {
        let limits = Limits {
            time: Duration::from_millis(200),
            margin: Duration::from_millis(200),
            ..Limits::default()
        };
        let helper = Helper::new("C:\\Windows\\System32\\PING.EXE", ["-n", "30", "127.0.0.1"]);
        let source = format!("export function a() {{}} // {}", "x".repeat(200_000));
        let started = Instant::now();
        let result = Script::load(&source, limits, &helper);
        assert!(matches!(result, Err(Trouble::Helper(_))), "{result:?}");
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
    }
}
