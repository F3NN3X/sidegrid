#![forbid(unsafe_code)]
//! Runs a script from a stranger shut in: it reaches nothing of the host, and it can neither crash, hang nor grow the
//! process. What it may ask for, it asks through a callback the caller gives.
//!
//! Every call starts in a new engine, so what one call does to its own globals is gone at the next, and a call that broke a
//! limit cannot spoil the one after it. Only `notes` is kept between calls, and is bounded.
use rquickjs::{Context, Ctx, Error, Function, Module, Object, Promise, Runtime, Value};
use serde_json::{Map, Value as Json};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

const PRELUDE: &str = include_str!("prelude.js");
/// The name the script is known by in an error.
const FILE: &str = "plugin.js";
/// A script longer than this is not read.
const LARGEST_SOURCE: usize = 1024 * 1024;
/// What comes back from a call, and what an ask carries either way, is no larger than this.
const LARGEST_JSON: usize = 8 * 1024 * 1024;
/// One call may ask this many times.
const MOST_ASKS: usize = 200;
/// What `notes` may hold between calls.
pub const MOST_NOTES: usize = 64 * 1024;

/// What a script is held to. Breaking one is an error that names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Bytes of memory the script may use.
    pub memory: usize,
    /// Bytes of stack.
    pub stack: usize,
    /// How long one call may run, not counting the time the host spends answering its asks.
    pub time: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            memory: 32 * 1024 * 1024,
            stack: 256 * 1024,
            time: Duration::from_millis(500),
        }
    }
}

/// Why a script or a call failed.
#[derive(Debug, Clone, PartialEq)]
pub enum Trouble {
    /// It ran longer than its time.
    Time(Duration),
    /// It used more memory than it may.
    Memory(usize),
    /// It went deeper than its stack allows.
    Stack(usize),
    /// It threw, or could not be read: the message and the line in the script, when known.
    Thrown { message: String, line: Option<u32> },
    /// There is no exported function of this name.
    Missing(String),
    /// What it returned is not something that can be sent on.
    Value(String),
    /// Its notes grew past what is kept.
    Notes(usize),
    /// What it returned, or asked with, is larger than is read.
    Big,
    /// It asked more often than one call may.
    Asks,
    /// The host would not answer an ask.
    Refused(String),
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Time(time) => write!(f, "the script ran longer than {} ms", time.as_millis()),
            Self::Memory(bytes) => write!(
                f,
                "the script used more than {} MB of memory",
                bytes / (1024 * 1024)
            ),
            Self::Stack(bytes) => write!(
                f,
                "the script went deeper than its stack of {} KB allows",
                bytes / 1024
            ),
            Self::Thrown {
                message,
                line: Some(line),
            } => write!(f, "{message} (line {line})"),
            Self::Thrown {
                message,
                line: None,
            } => f.write_str(message),
            Self::Missing(name) => write!(f, "the script has no function called {name}"),
            Self::Value(why) | Self::Refused(why) => f.write_str(why),
            Self::Notes(bytes) => write!(
                f,
                "the notes are {bytes} bytes, and at most {MOST_NOTES} are kept"
            ),
            Self::Big => f.write_str("the script returned or asked with more than 8 MB"),
            Self::Asks => write!(
                f,
                "the script asked more than {MOST_ASKS} times in one call"
            ),
        }
    }
}

impl std::error::Error for Trouble {}

/// What a function gets besides its arguments.
#[derive(Debug, Clone, Default)]
pub struct Extras {
    /// The previous answer of each ask, by the ask's name.
    pub last: Map<String, Json>,
    /// What the user filled in, without the secrets.
    pub fields: Map<String, Json>,
}

/// What a call gave back.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub value: Json,
    /// What the function logged, at most 200 lines of 500 letters.
    pub log: Vec<String>,
    /// Older readings of a value, by its name: `[time, value]`.
    pub earlier: BTreeMap<String, Vec<(f64, f64)>>,
}

/// The host's answer to an ask: `(name, params)`.
pub type Asker<'a> = dyn FnMut(&str, &Json) -> Result<Json, Trouble> + 'a;

/// A script that has been read and found to be a module.
#[derive(Debug)]
pub struct Script {
    source: String,
    limits: Limits,
    notes: Json,
    exports: Vec<(String, bool)>,
}

impl Script {
    /// Reads an ES module. It is run once for that, so a top level that fails is found at once.
    pub fn load(source: &str, limits: Limits) -> Result<Self, Trouble> {
        if source.len() > LARGEST_SOURCE {
            return Err(Trouble::Value("the script is larger than 1 MB".into()));
        }
        let mut script = Self {
            source: source.to_string(),
            limits,
            notes: Json::Object(Map::new()),
            exports: Vec::new(),
        };
        script.exports = script.engine(|_, run| exports_of(&run.namespace))?;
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
        let input = serde_json::json!({
            "args": args, "last": extras.last, "fields": extras.fields, "notes": self.notes,
        })
        .to_string();
        if input.len() > LARGEST_JSON {
            return Err(Trouble::Big);
        }
        let (outcome, notes) = self.engine(|ctx, run| {
            let text = converse(&ctx, run, function, &input, asker)?;
            parse_result(text, function)
        })?;
        self.notes = notes;
        Ok(outcome)
    }

    /// A new engine with the script loaded, and `work` done in it. A limit that was broken says so.
    fn engine<T>(
        &self,
        work: impl for<'js> FnOnce(Ctx<'js>, &Run<'js, '_>) -> Result<T, Trouble>,
    ) -> Result<T, Trouble> {
        let limits = self.limits;
        let runtime = Runtime::new().map_err(|e| thrown(e.to_string()))?;
        runtime.set_memory_limit(limits.memory);
        runtime.set_max_stack_size(limits.stack);
        let started = Instant::now();
        let wait = Waiting::default();
        wait.deadline.store(millis(limits.time), Ordering::SeqCst);
        {
            let (deadline, timed_out) = (Arc::clone(&wait.deadline), Arc::clone(&wait.timed_out));
            runtime.set_interrupt_handler(Some(Box::new(move || {
                let over = millis(started.elapsed()) > deadline.load(Ordering::SeqCst);
                if over {
                    timed_out.store(true, Ordering::SeqCst);
                }
                over
            })));
        }
        let context = Context::full(&runtime).map_err(|e| thrown(e.to_string()))?;
        let result = context.with(|ctx| {
            let shut = |error: Error| trouble(&ctx, error, &limits, &wait);
            let start: Function = ctx.eval(PRELUDE).map_err(&shut)?;
            let namespace = self.load_module(&ctx).map_err(&shut)?;
            let run = Run {
                namespace,
                start,
                limits,
                wait: &wait,
            };
            work(ctx.clone(), &run)
        });
        // The engine is dropped here, and with it everything the script made.
        drop(context);
        drop(runtime);
        result
    }

    fn load_module<'js>(&self, ctx: &Ctx<'js>) -> Result<Object<'js>, Error> {
        let declared = Module::declare(ctx.clone(), FILE, self.source.as_str())?;
        let (module, promise) = declared.eval()?;
        promise.finish::<()>()?;
        module.namespace()
    }
}

/// What a loaded engine has: the module, the prelude's `start`, and what watches the time.
struct Run<'js, 'w> {
    namespace: Object<'js>,
    start: Function<'js>,
    limits: Limits,
    wait: &'w Waiting,
}

fn millis(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}

/// What the interrupt handler watches.
#[derive(Default)]
struct Waiting {
    /// Milliseconds since the call began after which the script is stopped.
    deadline: Arc<AtomicU64>,
    timed_out: Arc<AtomicBool>,
}

fn thrown(message: String) -> Trouble {
    Trouble::Thrown {
        message: message.chars().take(300).collect(),
        line: None,
    }
}

/// Names what went wrong from what the engine said.
fn trouble(ctx: &Ctx<'_>, error: Error, limits: &Limits, wait: &Waiting) -> Trouble {
    if wait.timed_out.load(Ordering::SeqCst) {
        return Trouble::Time(limits.time);
    }
    let (message, line) = match error {
        Error::Allocation => return Trouble::Memory(limits.memory),
        Error::Exception => describe(&ctx.catch()),
        other => (other.to_string(), None),
    };
    let lower = message.to_lowercase();
    if lower.contains("out of memory") {
        Trouble::Memory(limits.memory)
    } else if lower.contains("stack")
        && (lower.contains("overflow") || lower.contains("call stack"))
    {
        Trouble::Stack(limits.stack)
    } else {
        Trouble::Thrown {
            message: message.chars().take(300).collect(),
            line,
        }
    }
}

/// The message of a thrown value, and the line in the script it came from.
fn describe(thrown: &Value<'_>) -> (String, Option<u32>) {
    let Some(object) = thrown.as_object() else {
        let text = thrown.as_string().and_then(|s| s.to_string().ok());
        return (
            text.unwrap_or_else(|| "the script threw something that is not an error".into()),
            None,
        );
    };
    let text = |key: &str| object.get::<_, Option<String>>(key).ok().flatten();
    let name = text("name").filter(|n| n != "Error");
    let message =
        text("message").unwrap_or_else(|| "the script threw an error without a message".into());
    let message = match name {
        Some(name) => format!("{name}: {message}"),
        None => message,
    };
    let marker = format!("{FILE}:");
    let line = text("stack").and_then(|stack| {
        let after = stack.split(&marker).nth(1)?;
        after
            .split(|c: char| !c.is_ascii_digit())
            .next()?
            .parse()
            .ok()
    });
    (message, line)
}

fn exports_of(namespace: &Object<'_>) -> Result<Vec<(String, bool)>, Trouble> {
    let mut found = Vec::new();
    for key in namespace.keys::<String>() {
        let key = key.map_err(|e| thrown(e.to_string()))?;
        let value: Value = namespace
            .get(key.as_str())
            .map_err(|e| thrown(e.to_string()))?;
        found.push((key, value.is_function()));
    }
    found.sort();
    Ok(found)
}

/// Starts the function and answers its asks until it is done. Gives the text it returned.
fn converse<'js>(
    ctx: &Ctx<'js>,
    run: &Run<'js, '_>,
    function: &str,
    input: &str,
    asker: &mut Asker<'_>,
) -> Result<String, Trouble> {
    let shut = |error: Error| trouble(ctx, error, &run.limits, run.wait);
    let session: Object = run
        .start
        .call((run.namespace.clone(), function, input))
        .map_err(&shut)?;
    let done: Promise = session.get("done").map_err(&shut)?;
    let take: Function = session.get("take").map_err(&shut)?;
    let answer: Function = session.get("answer").map_err(&shut)?;
    let mut asked = 0usize;
    loop {
        match done.finish::<String>() {
            Ok(text) => return Ok(text),
            Err(Error::WouldBlock) => {
                let waiting: String = take.call(()).map_err(&shut)?;
                let asks: Vec<Json> = serde_json::from_str(&waiting).unwrap_or_default();
                if asks.is_empty() {
                    return Err(thrown(
                        "the function waits for something that never comes".into(),
                    ));
                }
                for ask in asks {
                    asked += 1;
                    if asked > MOST_ASKS {
                        return Err(Trouble::Asks);
                    }
                    let id = ask.get("id").and_then(Json::as_u64).unwrap_or_default();
                    let name = ask.get("name").and_then(Json::as_str).unwrap_or_default();
                    let params = ask.get("params").and_then(Json::as_str).unwrap_or("null");
                    if params.len() > LARGEST_JSON {
                        return Err(Trouble::Big);
                    }
                    let params: Json = serde_json::from_str(params).unwrap_or(Json::Null);
                    // The host's time is not the script's.
                    let before = Instant::now();
                    let reply = asker(name, &params);
                    run.wait
                        .deadline
                        .fetch_add(millis(before.elapsed()), Ordering::SeqCst);
                    let (text, failure) = match reply {
                        Ok(value) => (value.to_string(), None),
                        Err(why) => (String::new(), Some(why.to_string())),
                    };
                    if text.len() > LARGEST_JSON {
                        return Err(Trouble::Big);
                    }
                    answer.call::<_, ()>((id, text, failure)).map_err(&shut)?;
                }
            }
            Err(error) => return Err(shut(error)),
        }
    }
}

/// What the prelude wrote, as an outcome and the notes to keep.
fn parse_result(text: String, function: &str) -> Result<(Outcome, Json), Trouble> {
    if text.len() > LARGEST_JSON {
        return Err(Trouble::Big);
    }
    let mut result: Json =
        serde_json::from_str(&text).map_err(|e| Trouble::Value(e.to_string()))?;
    if result.get("missing").is_some() {
        return Err(Trouble::Missing(function.to_string()));
    }
    if let Some(why) = result.get("bad").and_then(Json::as_str) {
        return Err(Trouble::Value(why.to_string()));
    }
    if let Some(bytes) = result.get("notesTooBig").and_then(Json::as_u64) {
        return Err(Trouble::Notes(bytes as usize));
    }
    let lines = result
        .get("log")
        .and_then(Json::as_array)
        .map(|all| {
            all.iter()
                .filter_map(|l| l.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let earlier = result
        .get("earlier")
        .and_then(Json::as_object)
        .map(|all| {
            all.iter()
                .map(|(name, readings)| {
                    let pairs = readings
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|r| Some((r.get(0)?.as_f64()?, r.get(1)?.as_f64()?)));
                    (name.clone(), pairs.collect())
                })
                .collect()
        })
        .unwrap_or_default();
    let notes = result
        .get_mut("notes")
        .map(Json::take)
        .unwrap_or(Json::Null);
    let value = result
        .get_mut("value")
        .map(Json::take)
        .unwrap_or(Json::Null);
    Ok((
        Outcome {
            value,
            log: lines,
            earlier,
        },
        notes,
    ))
}
