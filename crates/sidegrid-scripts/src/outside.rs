//! The host's half of a script: has a helper read it, talks to that helper, and ends it when it has had its time.
use crate::engine::{LARGEST_SOURCE, LONGEST_LINE, MOST_LINES, MOST_NAMES, MOST_READINGS};
use crate::helper::{ENDED, Helper, Running};
use crate::wire::{self, clean, trouble_from_wire};
use crate::{
    Asker, Extras, LARGEST_JSON, LONGEST_NAME, Limits, MOST_ASKS, MOST_KEPT, MOST_NOTES, Outcome,
    Trouble,
};
use serde_json::{Map, Value as Json, json};
use std::collections::BTreeMap;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

/// How often a helper that is late is looked at.
const AGAIN: Duration = Duration::from_millis(50);

/// When something was asked of the helper, and the processor time it had used by then.
#[derive(Clone, Copy)]
struct Began {
    at: Instant,
    used: Option<Duration>,
}

impl Began {
    fn used_by(self, process: &Running) -> Option<Duration> {
        Some(process.used()?.saturating_sub(self.used?))
    }

    /// How long since then the helper did nothing. None of it where that can't be told.
    fn waited(self, process: &Running) -> Duration {
        let all = self.at.elapsed();
        all.saturating_sub(self.used_by(process).unwrap_or(all))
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
    process: Option<Running>,
    waited: Duration,
}

// A host may keep a script on one thread and call it from another.
const _: () = {
    const fn can_be_sent<T: Send>() {}
    can_be_sent::<Script>();
    can_be_sent::<Helper>();
};

impl std::fmt::Debug for Script {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Script")
            .field("exports", &self.exports)
            .finish()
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
            waited: Duration::ZERO,
        };
        script.start()?;
        Ok(script)
    }

    /// What the module exports, with whether each is a function.
    pub fn exports(&self) -> &[(String, bool)] {
        &self.exports
    }

    /// A look at the helper between calls. One that has worked on when nothing was asked of it, or has said something, has been
    /// taken over by the script: it is ended, and the error says why. Every call looks first; call this now and then too when
    /// calls are far apart.
    pub fn look(&mut self) -> Result<(), Trouble> {
        match self.process.as_ref().map(Running::at_rest) {
            Some(Err(why)) => Err(self.ended(&why)),
            _ => Ok(()),
        }
    }

    /// The helper is not used again.
    fn ended(&mut self, why: &str) -> Trouble {
        self.process = None;
        let more = if why == ENDED {
            ": the script crashed it, or used more than it may"
        } else {
            ", and was stopped"
        };
        Trouble::Helper(format!("the script's helper process {why}{more}"))
    }

    /// What the helper can do, by asking it to try. What it can be asked is in `serve`.
    #[cfg(feature = "probe")]
    pub fn probe(&mut self, what: &Json) -> Result<Json, Trouble> {
        let budget = self.limits.time + self.limits.margin + Duration::from_secs(10);
        self.look()?;
        let started = self.begins();
        let answer = self.exchange(&json!({ "probe": what }), budget, started)?;
        self.rest();
        Ok(answer["probed"].clone())
    }

    /// The notes as they are kept.
    pub fn notes(&self) -> &Json {
        &self.notes
    }

    /// How much of the last call the helper did nothing, most of all because it got no processor. That was no work of the script's.
    pub fn waited(&self) -> Duration {
        self.waited
    }

    /// Goes on with notes that were kept from an earlier script. What is no notes, or more than is kept, is none.
    pub fn go_on_with(&mut self, notes: Json) {
        if notes.is_object() && notes.to_string().len() <= MOST_NOTES {
            self.notes = notes;
        }
    }

    /// Runs one exported function. It may be async. `asker` answers what it asks for.
    pub fn call(
        &mut self,
        function: &str,
        args: &Json,
        extras: &Extras,
        asker: &mut Asker<'_>,
    ) -> Result<Outcome, Trouble> {
        self.waited = Duration::ZERO;
        self.look()?;
        if self.process.is_none() {
            self.start()?;
        }
        let started = self.begins();
        let message = json!({ "call": {
            "function": function, "args": args, "last": extras.last, "fields": extras.fields, "watched": extras.watched,
            "notes": self.notes, "kept": extras.kept,
        } });
        let result = self.converse(&message, started, asker);
        self.rest();
        let (outcome, notes) = result?;
        self.notes = notes;
        Ok(outcome)
    }

    /// Starts a helper and has it read the script. A helper that could not is not kept.
    fn start(&mut self) -> Result<(), Trouble> {
        self.process = Some(self.helper.start(self.limits.process_memory)?);
        let read = self.read_script();
        if read.is_err() {
            self.process = None;
        }
        self.rest();
        read
    }

    /// What was asked of the helper is done. One that is still there is kept, and its processor time counted from here.
    fn rest(&mut self) {
        if let Some(process) = self.process.as_mut() {
            process.rest();
        }
    }

    fn read_script(&mut self) -> Result<(), Trouble> {
        let modules: Vec<Json> = self
            .modules
            .iter()
            .map(|(name, source)| json!({ "name": name, "source": source }))
            .collect();
        let load = json!({ "load": { "source": self.source, "modules": modules, "limits": {
            "memory": self.limits.memory, "stack": self.limits.stack, "time": self.limits.time.as_millis() as u64,
        } } });
        let started = self.begins();
        let answer = self.exchange(&load, self.limits.time + self.limits.margin, started)?;
        match answer.get("loaded") {
            Some(loaded) => {
                let exports: Vec<(String, bool)> = loaded["exports"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|e| Some((e[0].as_str()?.to_string(), e[1].as_bool()?)))
                    .collect();
                if exports.len() > 1000 || exports.iter().any(|(name, _)| name.len() > LONGEST_NAME)
                {
                    return Err(past_a_limit("its list of exports"));
                }
                self.exports = exports;
                Ok(())
            }
            None => Err(answer.get("trouble").map_or_else(
                || {
                    Trouble::Helper(
                        "the helper answered with something that is not understood".into(),
                    )
                },
                trouble_from_wire,
            )),
        }
    }

    fn begins(&self) -> Began {
        Began {
            at: Instant::now(),
            used: self.process.as_ref().and_then(Running::used),
        }
    }

    /// One message sent, and the next one back, which has to come within `allowed`.
    fn exchange(
        &mut self,
        message: &Json,
        allowed: Duration,
        started: Began,
    ) -> Result<Json, Trouble> {
        self.send(message)?;
        self.receive(allowed, started)
    }

    fn send(&mut self, message: &Json) -> Result<(), Trouble> {
        self.send_line(wire::line(message).ok_or(Trouble::Big)?)
    }

    fn send_line(&mut self, line: String) -> Result<(), Trouble> {
        let sent = match self.process.as_ref() {
            Some(process) => process.send(line),
            None => return Err(not_running()),
        };
        sent.map_err(|why| self.ended(why))
    }

    /// The next message from the helper. When it takes longer than `allowed`, or longer than the call may take all told, the
    /// helper is stopped. One that is late because it gets no processor is waited for a while.
    fn receive(&mut self, allowed: Duration, began: Began) -> Result<Json, Trouble> {
        let (all, asked, before) = (self.limits.total, self.begins(), self.waited);
        let mut wait = allowed;
        let which = loop {
            let left = all.saturating_sub(began.at.elapsed());
            let Some(process) = self.process.as_ref() else {
                return Err(not_running());
            };
            let got = process.messages.recv_timeout(wait.min(left));
            self.waited = before + asked.waited(process);
            match got {
                Ok(Ok(message)) => return Ok(message),
                Ok(Err(why)) => return Err(self.ended(&why)),
                Err(RecvTimeoutError::Disconnected) => return Err(self.ended(ENDED)),
                Err(RecvTimeoutError::Timeout) if left <= wait => {
                    break format!(
                        "the call took longer than {} seconds all told",
                        all.as_secs()
                    );
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            let most = self.limits.time + self.limits.margin;
            let had_its_time = began.used_by(process).is_none_or(|used| used >= most);
            if had_its_time || asked.at.elapsed() >= self.limits.patience {
                let within = if had_its_time {
                    most
                } else {
                    self.limits.patience
                };
                break format!("the script did not answer within {} ms", within.as_millis());
            }
            wait = AGAIN;
        };
        self.process = None;
        Err(Trouble::Helper(format!(
            "{which}, and its helper process was stopped"
        )))
    }

    /// A call: sent, then every ask answered until the helper says it is done.
    fn converse(
        &mut self,
        message: &Json,
        started: Began,
        asker: &mut Asker<'_>,
    ) -> Result<(Outcome, Json), Trouble> {
        let budget = self.limits.time + self.limits.margin;
        self.send(message)?;
        let mut used = Duration::ZERO;
        let mut asked = 0usize;
        loop {
            let began = Instant::now();
            let mut reply = self.receive(budget.saturating_sub(used), started)?;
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
                    Ok(value) => wire::line(&json!({ "answer": { "ok": value } }))
                        .filter(|line| line.len() <= LARGEST_JSON)
                        .ok_or("big"),
                    Err(why) => Err(why.kind()),
                };
                // What failed is not told to the script, only what kind of failure it was.
                let line = answer
                    .or_else(|kind| wire::line(&json!({ "answer": { "error": kind } })).ok_or(kind))
                    .map_err(|_| Trouble::Big)?;
                self.send_line(line)?;
            } else if let Some(done) = reply.get_mut("done") {
                return match finish(done.take()) {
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

fn not_running() -> Trouble {
    Trouble::Helper("the script's helper process is not running".into())
}

/// The host does not take it that the helper kept to its limits: it may have been taken over by the script. A message past
/// one ends the helper.
fn past_a_limit(what: &str) -> Trouble {
    Trouble::Helper(format!(
        "the script's helper process sent {what} past what is allowed, and was stopped"
    ))
}

/// What the helper sent as `done`, held to the limits again. The text of it was counted as it was read.
fn finish(mut done: Json) -> Result<(Outcome, Json), &'static str> {
    let notes = done["notes"].take();
    if notes.to_string().len() > MOST_NOTES {
        return Err("notes");
    }
    let kept = done["kept"].take();
    if kept.to_string().len() > MOST_KEPT {
        return Err("what it keeps");
    }
    let lines = done["log"].as_array().map_or(&[][..], Vec::as_slice);
    if lines.len() > MOST_LINES
        || lines
            .iter()
            .any(|l| l.as_str().is_none_or(|l| l.chars().count() > LONGEST_LINE))
    {
        return Err("a log");
    }
    let log = lines.iter().filter_map(Json::as_str).map(clean).collect();
    let mut earlier = BTreeMap::new();
    let names = done["earlier"].as_object();
    if names.is_some_and(|n| n.len() > MOST_NAMES) {
        return Err("readings of too many values");
    }
    for (name, readings) in names.into_iter().flatten() {
        if name.chars().count() > LONGEST_NAME {
            return Err("a value's name");
        }
        let readings = readings.as_array().map_or(&[][..], Vec::as_slice);
        if readings.len() > MOST_READINGS {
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
        earlier.insert(clean(name), pairs);
    }
    Ok((
        Outcome {
            value: done["value"].take(),
            log,
            earlier,
            kept,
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
        assert!(finish(done(lines(200, 500), json!({}), json!({}))).is_ok());
        assert!(finish(done(lines(201, 1), json!({}), json!({}))).is_err());
        assert!(finish(done(lines(1, 501), json!({}), json!({}))).is_err());
        let big = json!({ "k": "x".repeat(MOST_NOTES) });
        assert!(finish(done(json!([]), big, json!({}))).is_err());
        let many: Map<String, Json> = (0..51).map(|i| (format!("v{i}"), json!([]))).collect();
        assert!(finish(done(json!([]), json!({}), Json::Object(many))).is_err());
        let readings = Json::Array(vec![json!([1, 2]); 10_001]);
        assert!(finish(done(json!([]), json!({}), json!({ "a": readings }))).is_err());
        assert!(finish(done(json!([]), json!({}), json!({ "a": [["x", 1]] }))).is_err());
        let named = |name: String| done(json!([]), json!({}), json!({ name: [[1, 2]] }));
        assert!(finish(named("x".repeat(201))).is_err());
        let (found, _) = finish(named("c\u{202e}pu\u{7}".into())).expect("it is taken");
        assert_eq!(found.earlier.keys().collect::<Vec<_>>(), ["cpu"]);
    }
}
