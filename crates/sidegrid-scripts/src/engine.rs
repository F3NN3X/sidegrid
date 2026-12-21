//! The engine: one script in QuickJS, with the limits QuickJS itself can keep. It runs inside the helper process, never in
//! the host's. What it holds: memory, stack depth and running time, checked by QuickJS where it runs script code, no way out
//! to files, network, clocks other than `Date`, or code made from text. What it cannot hold: a loop or a recursion that runs
//! inside one of QuickJS's own built-in functions never gives the time check a turn, and can hang or crash the process. That is
//! what the helper process, and its deadline, are for.
//!
//! Every call starts in a new engine, so what one call does to its own globals is gone at the next. Only `notes` is kept
//! between calls, and is bounded.
use crate::{Asker, Extras, LARGEST_JSON, Limits, MOST_ASKS, MOST_NOTES, Outcome, Trouble, clean};
use rquickjs::loader::{BuiltinLoader, BuiltinResolver};
use rquickjs::{Context, Ctx, Error, Function, Module, Object, Promise, Runtime, Value};
use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value as Json};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

const PRELUDE: &str = include_str!("prelude.js");
/// The name the script is known by in an error.
const FILE: &str = "plugin.js";
/// A script longer than this is not read.
pub const LARGEST_SOURCE: usize = 256 * 1024;
/// A result, or the params of an ask, has no more parts than this, and goes no deeper than DEEPEST.
const MOST_PARTS: usize = 500_000;
const DEEPEST: usize = 64;
/// At most this many asks wait for an answer at once.
const MOST_WAITING: usize = 64;
const MOST_LINES: usize = 200;
const LONGEST_LINE: usize = 500;
const MOST_NAMES: usize = 50;
const MOST_READINGS: usize = 10_000;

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
            "args": args, "last": extras.last, "fields": extras.fields, "notes": self.notes,
        })
        .to_string();
        if input.len() > LARGEST_JSON {
            return Err(Trouble::Big);
        }
        let (outcome, notes) = self.engine(|ctx, run| {
            let text = converse(&ctx, run, function, &input, asker)?;
            let result = parse_result(text, function)?;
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
    /// The time the host spent answering asks.
    paused: Cell<Duration>,
}

impl Run<'_, '_> {
    /// The time the script itself has run.
    fn spent(&self) -> Duration {
        self.started.elapsed().saturating_sub(self.paused.get())
    }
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
                let asks = match counted(&waiting)? {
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
                    let params = counted(params)?;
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
fn parse_result(text: String, function: &str) -> Result<(Outcome, Json), Trouble> {
    if text.len() > LARGEST_JSON {
        return Err(Trouble::Big);
    }
    let mut result = counted(&text)?;
    if result.get("missing").is_some() {
        return Err(Trouble::Missing(function.to_string()));
    }
    if let Some(why) = result.get("bad").and_then(Json::as_str) {
        return Err(Trouble::Value(clean(why)));
    }
    if let Some(bytes) = result.get("notesTooBig").and_then(Json::as_u64) {
        return Err(Trouble::Notes(bytes as usize));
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
        earlier.insert(name.clone(), pairs.collect());
    }
    let notes = result
        .get_mut("notes")
        .map(Json::take)
        .unwrap_or(Json::Null);
    let kept = notes.to_string().len();
    if kept > MOST_NOTES {
        return Err(Trouble::Notes(kept));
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
        },
        notes,
    ))
}

/// Parses text made by the script, counting its parts and its depth as it goes, so a result with too many fails
/// before it is all built.
pub(crate) fn counted(text: &str) -> Result<Json, Trouble> {
    let parts = Cell::new(0usize);
    let mut reader = serde_json::Deserializer::from_str(text);
    let value = Counted {
        parts: &parts,
        depth: 0,
    }
    .deserialize(&mut reader)
    .map_err(|e| {
        if parts.get() > MOST_PARTS {
            Trouble::Big
        } else {
            Trouble::Value(clean(&e.to_string()))
        }
    })?;
    reader
        .end()
        .map_err(|e| Trouble::Value(clean(&e.to_string())))?;
    Ok(value)
}

struct Counted<'a> {
    parts: &'a Cell<usize>,
    depth: usize,
}

impl Counted<'_> {
    fn one<E: de::Error>(&self) -> Result<(), E> {
        self.parts.set(self.parts.get() + 1);
        if self.parts.get() > MOST_PARTS || self.depth > DEEPEST {
            return Err(E::custom("too many parts, or too deep"));
        }
        Ok(())
    }
}

impl<'de> DeserializeSeed<'de> for Counted<'_> {
    type Value = Json;

    fn deserialize<D: de::Deserializer<'de>>(self, deserializer: D) -> Result<Json, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Counted<'_> {
    type Value = Json;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON")
    }

    fn visit_bool<E: de::Error>(self, v: bool) -> Result<Json, E> {
        self.one::<E>()?;
        Ok(Json::Bool(v))
    }

    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Json, E> {
        self.one::<E>()?;
        Ok(Json::Number(v.into()))
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Json, E> {
        self.one::<E>()?;
        Ok(Json::Number(v.into()))
    }

    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Json, E> {
        self.one::<E>()?;
        Ok(Number::from_f64(v).map_or(Json::Null, Json::Number))
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<Json, E> {
        self.one::<E>()?;
        Ok(Json::String(v.to_string()))
    }

    fn visit_unit<E: de::Error>(self) -> Result<Json, E> {
        self.one::<E>()?;
        Ok(Json::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Json, A::Error> {
        self.one()?;
        let mut items = Vec::new();
        while let Some(item) = seq.next_element_seed(Counted {
            parts: self.parts,
            depth: self.depth + 1,
        })? {
            items.push(item);
        }
        Ok(Json::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Json, A::Error> {
        self.one()?;
        let mut members = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            let item = map.next_value_seed(Counted {
                parts: self.parts,
                depth: self.depth + 1,
            })?;
            members.insert(key, item);
        }
        Ok(Json::Object(members))
    }
}
