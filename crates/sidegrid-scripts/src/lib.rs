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
//! The process is shut in for a script that has broken out of QuickJS and does what it likes there. On Windows it is held to:
//!
//! - an AppContainer of its package's own, of the less privileged kind and with no capabilities: no file, folder or registry key
//!   of the user's, no network, not the internet and not what listens on this PC, and no other helper, nor the host. What Windows
//!   keeps for the container is closed to it, so it leaves nothing there for the next one;
//! - no system calls to win32k: no clipboard, screen, window or keys;
//! - no code made while it runs, and no library that is not Microsoft's;
//! - a token that starts no other process;
//! - a job: a cap on the memory of the process, one process, one processor's worth of time at a priority below normal, and an end
//!   with the host's;
//! - its two pipes, and none of the host's other handles; an environment with nothing of the host's in it; an empty folder that it
//!   cannot use.
//!
//! There is no lesser way: where it cannot be shut in like this, the script does not run and the error says why. The host reads
//! one answer for each thing it says, sends nothing more to a helper that does not read, and ends one that says something or uses
//! more than a second of processor time when nothing was asked of it ([`Script::look`]).
//!
//! What a script that has taken the helper over can still do:
//!
//! - read what Windows opens to every AppContainer, also the less privileged: most of the Windows folder, and what some programs
//!   have in Program Files, so it can tell some of what is installed;
//! - know the user's name, which is in the path of its folder, and the user's and its own ids, which are in its token;
//! - take memory past its cap, as sections (memory that is made to be shared). Windows counts those to no process and no job, so
//!   nothing here stops them: only the PC's own memory and page file do, until the helper is ended, which gives it all back;
//! - use one processor for as long as a call may take, and a second of it after each;
//! - share memory by name with other helpers of the same package that run at the same moment;
//! - talk to the parts of Windows that answer every AppContainer, and to the kernel, where a fault in Windows would let it out;
//! - lie in its answers: they are held to their limits, and are no truer than the script.
//!
//! Elsewhere than on Windows a helper has its deadline only, and nothing of this.
mod count;
mod engine;
mod helper;
mod job;
mod launch;
mod outside;
mod pause;
mod serve;
mod wire;

pub use count::{Load, MOST_OF_CALL, Size, held};
pub use helper::Helper;
#[cfg(all(windows, feature = "probe"))]
pub use launch::probe;
pub use launch::{remove_all_containers, remove_container};
pub use outside::Script;
pub use pause::{Failures, pause_after};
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

/// What `kept` may hold between the messages of a live connection.
pub const MOST_KEPT: usize = 1024 * 1024;

/// The letters a value may be called by, and an export.
pub(crate) const LONGEST_NAME: usize = 200;

/// What a script is held to. Breaking one is an error that names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Bytes of memory the script may use.
    pub memory: usize,
    /// Bytes of stack.
    pub stack: usize,
    /// How long one call may run, not counting the time the host spends answering its asks. On Windows it is over when the script has
    /// also had that much of a processor: on a PC with too much to do, a script that waits for its turn did nothing wrong.
    pub time: Duration,
    /// How much longer the helper has before it is killed: the engine stops a script at its time, and this is for what it
    /// cannot stop.
    pub margin: Duration,
    /// How long a helper that gets no processor is waited for. One that hangs without using any is ended by this too.
    pub patience: Duration,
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
            patience: Duration::from_secs(10),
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
    /// What it keeps of a live connection grew past what it may.
    Kept(usize),
    /// What it returned, or asked with, is larger than is read.
    Big,
    /// It asked more often than one call may.
    Asks,
    /// The host would not answer an ask.
    Refused(String),
    /// The helper process was stopped, or ended, and said why in plain words.
    Helper(String),
    /// The helper couldn't be started shut in, so nothing of the script was run: why.
    NotShutIn(String),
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
            Self::Kept(_) => "kept",
            Self::Big => "big",
            Self::Asks => "asks",
            Self::Refused(_) => "refused",
            Self::Helper(_) | Self::NotShutIn(_) => "helper",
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
            Self::NotShutIn(why) => write!(
                f,
                "the script was not run, because its helper process could not be started shut in: {why}"
            ),
            Self::Notes(bytes) => write!(
                f,
                "the notes are {bytes} bytes, and at most {MOST_NOTES} are kept"
            ),
            Self::Kept(bytes) => write!(
                f,
                "what the script keeps of its live connection is {bytes} bytes, and at most {MOST_KEPT} are kept"
            ),
            Self::Big => write!(
                f,
                "the script returned or asked with more than 8 MB, or more than {} parts",
                count::MOST_PARTS
            ),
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
    /// What pages show now of each name the ask watches.
    pub watched: BTreeMap<String, Vec<String>>,
    /// What it keeps from one message of a live connection to the next. Null: this call is for none.
    pub kept: Json,
}

/// What a call gave back.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub value: Json,
    /// What the function logged, at most 200 lines of 500 letters.
    pub log: Vec<String>,
    /// Older readings of a value, by its name: `[time, value]`.
    pub earlier: BTreeMap<String, Vec<(f64, f64)>>,
    /// What it keeps now, when the call was for a live connection. Null else.
    pub kept: Json,
}

/// The host's answer to an ask: `(name, params)`.
pub type Asker<'a> = dyn FnMut(&str, &Json) -> Result<Json, Trouble> + 'a;
