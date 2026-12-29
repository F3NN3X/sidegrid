//! What a source hands over: readings, what a name is, and how the source is doing.
use serde_json::Value;
use std::sync::{Arc, OnceLock};
use tokio::sync::oneshot;
use tokio::time::Instant;

/// One value's name and what it is now. Null is "not known", never 0.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub name: String,
    pub value: Value,
}

impl Reading {
    pub fn new(name: impl Into<String>, value: impl Into<Value>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }

    /// A number. One that is not a number at all is empty.
    pub fn number(name: impl Into<String>, number: f64) -> Self {
        Self::new(name, finite(number))
    }

    pub fn empty(name: impl Into<String>) -> Self {
        Self::new(name, Value::Null)
    }
}

/// A number as JSON: whole numbers without a point, and null for what cannot be written.
pub fn finite(number: f64) -> Value {
    if !number.is_finite() {
        Value::Null
    } else if number.fract() == 0.0 && number.abs() < 1e15 {
        Value::from(number as i64)
    } else {
        Value::from(number)
    }
}

/// What a value holds, for the names that no source.json can list one by one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Number,
    Text,
}

/// A value whose name a source makes up while it runs, such as `sensors.libre.<id>`.
#[derive(Debug, Clone, PartialEq)]
pub struct Described {
    pub name: String,
    pub label: String,
    pub kind: Kind,
    /// The base unit of a number, as `unit.schema.json` has it.
    pub unit: Option<&'static str>,
    /// A unit nobody here knows, shown as it came, beside the number.
    pub suffix: Option<String>,
}

/// How a source is doing.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    /// Nothing has been read yet.
    Waiting,
    /// Reading. The note is for what the user or we should know, such as the units that are not known.
    Ok { note: Option<String> },
    /// Not reading. `code` stays the same for the same cause, `say` is a sentence for a person.
    Stopped { code: String, say: String },
}

/// The code of a program on this PC that isn't running: nothing is wrong, and it is looked for again.
pub const NOT_RUNNING: &str = "not-running";

/// Why a run ended.
#[derive(Debug, Clone, PartialEq)]
pub struct Stop {
    pub code: &'static str,
    pub say: String,
}

impl Stop {
    pub fn into_state(self) -> State {
        State::Stopped {
            code: self.code.to_string(),
            say: self.say,
        }
    }

    pub fn new(code: &'static str, say: impl Into<String>) -> Self {
        Self {
            code,
            say: say.into(),
        }
    }
}

/// Something a person asked a source to do.
#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    pub name: String,
    pub with: Value,
}

impl Command {
    /// What it is to be afterwards. None: the other way than it is.
    pub fn on(&self) -> Option<bool> {
        self.with["on"].as_bool()
    }
}

/// How a command went: done, or why not, in a sentence for whoever asked.
pub type Went = Result<(), String>;

/// What a command brings back to whoever asked, and to nobody else.
pub type Found = Arc<OnceLock<Value>>;

/// A command with whoever waits to hear how it went.
pub struct Asked {
    pub command: Command,
    /// When it was asked for. Whoever waits doesn't do so for ever.
    pub(crate) at: Instant,
    pub(crate) went: Option<oneshot::Sender<Went>>,
    pub(crate) found: Found,
}

impl From<Command> for Asked {
    fn from(command: Command) -> Self {
        Self {
            command,
            at: Instant::now(),
            went: None,
            found: Found::default(),
        }
    }
}

impl Asked {
    /// The same for another one: whoever waits hears how that went.
    pub(crate) fn with_command(self, command: Command) -> Self {
        Self { command, ..self }
    }

    /// Whoever waited to hear how it went has given up.
    pub(crate) fn is_gone(&self) -> bool {
        self.went.as_ref().is_some_and(oneshot::Sender::is_closed)
    }

    /// Leaves this for whoever asked. They read it once they hear that it is done.
    pub(crate) fn find(&self, found: Value) {
        let _ = self.found.set(found);
    }

    /// Whoever hears nothing before this is gone takes it as not done.
    pub fn answer(self, went: Went) {
        if let Some(hears) = self.went {
            let _ = hears.send(went);
        }
    }
}

/// A notification of Windows, handed over as it came.
#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub id: String,
    pub app: String,
    pub title: String,
    pub text: String,
    /// Milliseconds since 1970.
    pub at: i64,
}
