#![deny(unsafe_code)]
//! Runs a script from a stranger in a helper process, shut in, so that what it does can only reach as far as the limits below say.
//!
//! Inside the helper, [`engine`] is QuickJS with its own limits: memory, stack, running time, no files, no network, no code
//! made from text. Those hold where QuickJS looks at them, which is every step of the script's own code but not the inside of
//! its built-in functions: a long `concat`, a huge `BigInt` or a deep chain of bound functions can hang or crash the process
//! that runs them. So the host never runs a script itself: [`Script`] starts the helper, talks to it, and ends it at a
//! deadline of its own. The helper's messages are counted as they are read and held to the limits again, because the helper
//! is the one that runs the script.
//!
//! What the process itself is held to, on Windows: a job (memory of the whole process, no other process, ends with the host),
//! an empty environment, a folder of its own, a list of the handles it may inherit that is its two pipes, and the first of
//! these that will run it, which [`Script::shut`] tells: an AppContainer with no capabilities (no files of the user's, no
//! network); a restricted low-integrity token with restricting SIDs (reads and writes only what Everyone and Users may, which
//! excludes the user's own files; no privileges; but the network is not stopped on purpose); or a low-integrity token alone
//! (writes nothing a normal program owns, but READS the user's files and has their network). The first needs the program to
//! be readable by "all application packages", as under Program Files; the second needs it readable by Users. Elsewhere the
//! helper has the job-less deadline only, and nothing of this.
mod engine;
mod job;
mod launch;
mod outside;
mod serve;
mod wire;

pub use launch::Shut;
pub use outside::{Helper, Script};
pub use serve::serve;
pub use wire::clean;

use serde_json::{Map, Value as Json};
use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

/// What comes back from a call, and what an ask carries either way, is no larger than this.
pub(crate) const LARGEST_JSON: usize = 8 * 1024 * 1024;
/// One call may ask this many times.
pub(crate) const MOST_ASKS: usize = 200;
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
    /// How much longer the helper has before it is killed: the engine stops a script at its time, and this is for what it
    /// cannot stop.
    pub margin: Duration,
    /// How long one call may take all told, asks included.
    pub total: Duration,
    /// Bytes of memory the whole helper process may use. Windows only.
    pub process_memory: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            memory: 32 * 1024 * 1024,
            stack: 256 * 1024,
            time: Duration::from_millis(500),
            margin: Duration::from_millis(500),
            total: Duration::from_secs(60),
            process_memory: 128 * 1024 * 1024,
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
    /// The helper process was stopped, or ended, and said why in plain words.
    Helper(String),
}

impl Trouble {
    /// What kind of failure it is, in one word. This is all a script is told about a failed ask.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Time(_) => "time",
            Self::Memory(_) => "memory",
            Self::Stack(_) => "stack",
            Self::Thrown { .. } => "thrown",
            Self::Missing(_) => "missing",
            Self::Value(_) => "value",
            Self::Notes(_) => "notes",
            Self::Big => "big",
            Self::Asks => "asks",
            Self::Refused(_) => "refused",
            Self::Helper(_) => "helper",
        }
    }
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
            Self::Value(why) | Self::Refused(why) | Self::Helper(why) => f.write_str(why),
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
