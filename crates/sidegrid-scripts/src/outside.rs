//! The host's half: starts the helper process, talks to it, and ends it when it has had its time.
use crate::job::Job;
use crate::wire::{self, MOST_MESSAGE, clean, trouble_from_wire};
use crate::{Asker, Extras, LARGEST_JSON, Limits, MOST_ASKS, Outcome, Trouble};
use serde_json::{Map, Value as Json, json};
use std::ffi::OsString;
use std::io::BufReader;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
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
    child: Child,
    stdin: ChildStdin,
    messages: Receiver<Result<Json, String>>,
    _job: Job,
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Script {
    /// Reads an ES module in a helper. It is run once for that, so a top level that fails is found at once.
    pub fn load(source: &str, limits: Limits, helper: &Helper) -> Result<Self, Trouble> {
        if source.len() > LARGEST_SOURCE {
            return Err(Trouble::Value("the script is larger than 256 KB".into()));
        }
        let mut script = Self {
            helper: helper.clone(),
            source: source.to_string(),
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

    /// Starts a helper in its job and has it read the script.
    fn start(&mut self) -> Result<(), Trouble> {
        let gone = |why: String| {
            Trouble::Helper(format!(
                "the script's helper process could not be started: {why}"
            ))
        };
        let mut command = Command::new(&self.helper.program);
        command
            .args(&self.helper.args)
            .env_clear()
            .current_dir(std::env::temp_dir())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // No window, whatever the host is.
            command.creation_flags(0x0800_0000);
        }
        let job = Job::new(self.limits.process_memory).map_err(|e| gone(e.to_string()))?;
        let mut child = command.spawn().map_err(|e| gone(e.to_string()))?;
        // The script is sent only after this, so nothing of it has run outside the job.
        if let Err(why) = job.hold(&child) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(gone(format!("it could not be shut in: {why}")));
        }
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return Err(gone("it has no pipes".into()));
        };
        let (sender, messages) = mpsc::channel();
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
        self.process = Some(Process {
            child,
            stdin,
            messages,
            _job: job,
        });
        let load = json!({ "load": { "source": self.source, "limits": {
            "memory": self.limits.memory, "stack": self.limits.stack, "time": self.limits.time.as_millis() as u64,
        } } });
        let started = Instant::now();
        let answer = self.exchange(&load, self.limits.time + self.limits.margin, started)?;
        match answer.get("loaded") {
            Some(loaded) => {
                self.exports = loaded["exports"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|e| Some((e[0].as_str()?.to_string(), e[1].as_bool()?)))
                    .collect();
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
        if wire::write(&mut process.stdin, message).is_err() {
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
                return Ok(finish(done));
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

/// What the helper sent as `done`. The helper has already held it to its limits.
fn finish(done: &Json) -> (Outcome, Json) {
    let log = done["log"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Json::as_str)
        .map(clean)
        .collect();
    let earlier = done["earlier"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, readings)| {
            let pairs = readings
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|r| Some((r.get(0)?.as_f64()?, r.get(1)?.as_f64()?)))
                .collect();
            (name.clone(), pairs)
        })
        .collect();
    (
        Outcome {
            value: done["value"].clone(),
            log,
            earlier,
        },
        done["notes"].clone(),
    )
}
