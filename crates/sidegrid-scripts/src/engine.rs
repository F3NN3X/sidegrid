//! The engine: one script in QuickJS, with the limits QuickJS itself can keep. It runs inside the helper process, never in
//! the host's. What it holds: memory, stack depth and running time, checked by QuickJS where it runs script code, no way out
//! to files, network, clocks other than `Date`, or code made from text. What it cannot hold: a loop or a recursion that runs
//! inside one of QuickJS's own built-in functions never gives the time check a turn, and can hang or crash the process. That is
//! what the helper process, and its deadline, are for.
//!
//! Every call starts in a new engine, so what one call does to its own globals is gone at the next. Only `notes` is kept
//! between calls, and is bounded.
use crate::count::counted;
use crate::job::own_time;
use crate::{
    Asker, Extras, LARGEST_JSON, LONGEST_NAME, Limits, MOST_ASKS, MOST_KEPT, MOST_NOTES, Outcome,
    Trouble, clean,
};
use rquickjs::loader::{BuiltinLoader, BuiltinResolver};
use rquickjs::{Context, Ctx, Error, Function, Module, Object, Promise, Runtime, Value};
use serde_json::{Map, Value as Json};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

const PRELUDE: &str = include_str!("prelude.js");
/// The name the script is known by in an error.
const FILE: &str = "plugin.js";
/// A script longer than this is not read.
pub const LARGEST_SOURCE: usize = 256 * 1024;
/// At most this many asks wait for an answer at once.
const MOST_WAITING: usize = 64;
pub(crate) const MOST_LINES: usize = 200;
pub(crate) const LONGEST_LINE: usize = 500;
pub(crate) const MOST_NAMES: usize = 50;
pub(crate) const MOST_READINGS: usize = 10_000;

/// A script that has been read and found to be a module.
#[derive(Debug)]
pub struct Engine {
    source: String,
    /// Other modules the script may import, by name.
    modules: Vec<(String, String)>,
    limits: Limits,
    notes: Json,
    exports: Vec<(String, bool)>,
}

impl Engine {
    /// Reads an ES module, and others it may import by their names and nothing else. It is run once for that, so a top level that
    /// fails is found at once.
    pub fn load(
        source: &str,
        modules: &[(String, String)],
        limits: Limits,
    ) -> Result<Self, Trouble> {
        if source.len() > LARGEST_SOURCE || modules.iter().any(|(_, s)| s.len() > LARGEST_SOURCE) {
            return Err(Trouble::Value("the script is larger than 256 KB".into()));
        }
        let mut script = Self {
            source: source.to_string(),
            modules: modules.to_vec(),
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

    /// Puts the notes back, as the host kept them.
    pub fn set_notes(&mut self, notes: Json) {
        self.notes = notes;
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
            "args": args, "last": extras.last, "fields": extras.fields, "watched": extras.watched,
            "notes": self.notes, "kept": extras.kept,
        })
        .to_string();
        if input.len() > LARGEST_JSON {
            return Err(Trouble::Big);
        }
        let (outcome, notes) = self.engine(|ctx, run| {
            let text = converse(&ctx, run, function, &input, asker)?;
            let result = parse_result(text, function, extras.kept.is_object())?;
            // The time is checked once more when the call is over: a call that ran out of it and still returned has failed.
            if run.wait.timed_out.load(Ordering::SeqCst) || run.spent() > self.limits.time {
                return Err(Trouble::Time(self.limits.time));
            }
            Ok(result)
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
        let (started, had) = (Instant::now(), own_time());
        let wait = Waiting::default();
        wait.deadline.store(millis(limits.time), Ordering::SeqCst);
        {
            let (deadline, timed_out) = (Arc::clone(&wait.deadline), Arc::clone(&wait.timed_out));
            runtime.set_interrupt_handler(Some(Box::new(move || {
                let is_late = millis(started.elapsed()) > deadline.load(Ordering::SeqCst);
                let over = is_late && used_since(had).is_none_or(|used| used > limits.time);
                if over {
                    timed_out.store(true, Ordering::SeqCst);
                }
                over
            })));
        }
        if !self.modules.is_empty() {
            let mut resolver = BuiltinResolver::default();
            let mut loader = BuiltinLoader::default();
            for (name, source) in &self.modules {
                resolver = resolver.with_module(name.as_str());
                loader = loader.with_module(name.as_str(), source.as_str());
            }
            runtime.set_loader(resolver, loader);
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
                started,
                had,
                paused: Cell::new(Duration::ZERO),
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
    started: Instant,
    /// The processor time this thread had used by then.
    had: Option<Duration>,
    /// The time the host spent answering asks.
    paused: Cell<Duration>,
}

impl Run<'_, '_> {
    /// The time the script itself has run: by the clock, or by the processor when that gave it less.
    fn spent(&self) -> Duration {
        let spent = self.started.elapsed().saturating_sub(self.paused.get());
        used_since(self.had).map_or(spent, |used| used.min(spent))
    }
}

/// The processor time this thread has used since it had used `had`.
fn used_since(had: Option<Duration>) -> Option<Duration> {
    Some(own_time()?.saturating_sub(had?))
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
        message: clean(&message).chars().take(300).collect(),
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
            message: clean(&message).chars().take(300).collect(),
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
    // The first frame is where it was thrown, in whichever module that is.
    let line = text("stack").and_then(|stack| {
        let after = stack.split(".js:").nth(1)?;
        after
            .split(|c: char| !c.is_ascii_digit())
            .next()?
            .parse()
            .ok()
    });
    (message, line)
}

pub(crate) fn exports_of(namespace: &Object<'_>) -> Result<Vec<(String, bool)>, Trouble> {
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
                if waiting.len() > LARGEST_JSON {
                    return Err(Trouble::Big);
                }
                let asks = match counted(&waiting, 0)? {
                    Json::Array(asks) if asks.len() <= MOST_WAITING => asks,
                    Json::Array(_) => return Err(Trouble::Asks),
                    _ => Vec::new(),
                };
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
                    let params = counted(params, 0)?;
                    // The host's time is not the script's.
                    let before = Instant::now();
                    let reply = asker(name, &params);
                    let away = before.elapsed();
                    run.paused.set(run.paused.get() + away);
                    run.wait.deadline.fetch_add(millis(away), Ordering::SeqCst);
                    // What failed is not told to the script, only what kind of failure it was.
                    let (text, failure) = match reply {
                        Ok(value) => (value.to_string(), None),
                        Err(why) => (String::new(), Some(why.kind().to_string())),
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

/// What the prelude wrote, as an outcome and the notes to keep. Every limit is held here too: this text is made by the script.
fn parse_result(text: String, function: &str, keeps: bool) -> Result<(Outcome, Json), Trouble> {
    if text.len() > LARGEST_JSON {
        return Err(Trouble::Big);
    }
    let mut result = counted(&text, 1)?;
    if result.get("missing").is_some() {
        return Err(Trouble::Missing(function.to_string()));
    }
    if let Some(why) = result.get("bad").and_then(Json::as_str) {
        return Err(Trouble::Value(clean(why)));
    }
    if let Some(bytes) = result.get("notesTooBig").and_then(Json::as_u64) {
        return Err(Trouble::Notes(bytes as usize));
    }
    if let Some(bytes) = result.get("keptTooBig").and_then(Json::as_u64) {
        return Err(Trouble::Kept(bytes as usize));
    }
    let lines: Vec<String> = result
        .get("log")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter_map(Json::as_str)
        .take(MOST_LINES)
        .map(|line| clean(line).chars().take(LONGEST_LINE).collect())
        .collect();
    let mut earlier = BTreeMap::new();
    for (name, readings) in result
        .get("earlier")
        .and_then(Json::as_object)
        .into_iter()
        .flatten()
        .take(MOST_NAMES)
    {
        let pairs = readings
            .as_array()
            .into_iter()
            .flatten()
            .take(MOST_READINGS)
            .filter_map(|r| Some((r.get(0)?.as_f64()?, r.get(1)?.as_f64()?)))
            .filter(|(t, v)| t.is_finite() && v.is_finite());
        let name = clean(name).chars().take(LONGEST_NAME).collect();
        earlier.insert(name, pairs.collect());
    }
    let notes = result
        .get_mut("notes")
        .map(Json::take)
        .unwrap_or(Json::Null);
    let bytes = notes.to_string().len();
    if bytes > MOST_NOTES {
        return Err(Trouble::Notes(bytes));
    }
    let mut kept = Json::Null;
    if keeps {
        kept = result.get_mut("kept").map(Json::take).unwrap_or(kept);
        let bytes = kept.to_string().len();
        if bytes > MOST_KEPT {
            return Err(Trouble::Kept(bytes));
        }
    }
    let value = result
        .get_mut("value")
        .map(Json::take)
        .unwrap_or(Json::Null);
    Ok((
        Outcome {
            value,
            log: lines,
            earlier,
            kept,
        },
        notes,
    ))
}
