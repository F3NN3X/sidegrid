//! One line of Claude Code's own record of a session, of which only how many tokens an answer took is read, and for what.
use serde::Deserialize;

#[derive(Deserialize)]
struct Line {
    timestamp: jiff::Timestamp,
    #[serde(rename = "requestId")]
    request: Option<String>,
    cwd: Option<String>,
    message: Message,
}

#[derive(Deserialize)]
struct Message {
    id: Option<String>,
    model: Option<String>,
    usage: Tokens,
}

#[derive(Deserialize)]
struct Tokens {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    cache_creation_input_tokens: u64,
    #[serde(default)]
    cache_read_input_tokens: u64,
}

/// Tokens by what they were for. All of them together are what counts everywhere else.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Parts {
    /// What was read anew.
    pub input: u64,
    pub output: u64,
    /// What was put in the cache or came from it.
    pub cache: u64,
}

impl Parts {
    pub fn all(self) -> u64 {
        let input = self.input.saturating_add(self.output);
        input.saturating_add(self.cache)
    }

    fn with(self, other: Self, both: impl Fn(u64, u64) -> u64) -> Self {
        Self {
            input: both(self.input, other.input),
            output: both(self.output, other.output),
            cache: both(self.cache, other.cache),
        }
    }

    pub fn and(self, other: Self) -> Self {
        self.with(other, u64::saturating_add)
    }

    pub fn without(self, other: Self) -> Self {
        self.with(other, u64::saturating_sub)
    }

    pub fn most(self, other: Self) -> Self {
        self.with(other, u64::max)
    }
}

pub struct Answer {
    pub at: jiff::Timestamp,
    /// An answer can be on more than one line, each with all of its tokens.
    pub request: Option<String>,
    pub folder: Option<String>,
    pub model: Option<String>,
    pub tokens: Parts,
}

/// Whether a line has any tokens. It is looked at before the line is read, because most have none.
pub fn may_have(line: &[u8]) -> bool {
    has(line, b"\"output_tokens\"")
}

pub fn has(line: &[u8], word: &[u8]) -> bool {
    memchr::memmem::find(line, word).is_some()
}

pub fn answer(line: &[u8]) -> Option<Answer> {
    let line: Line = serde_json::from_slice(line).ok()?;
    let usage = line.message.usage;
    let (made, read) = (
        usage.cache_creation_input_tokens,
        usage.cache_read_input_tokens,
    );
    let tokens = Parts {
        input: usage.input_tokens,
        output: usage.output_tokens,
        cache: made.saturating_add(read),
    };
    Some(Answer {
        at: line.timestamp,
        request: line.request.or(line.message.id),
        folder: line.cwd,
        model: line.message.model,
        tokens,
    })
}
