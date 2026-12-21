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

pub struct Answer {
    pub at: jiff::Timestamp,
    /// An answer can be on more than one line, each with all of its tokens.
    pub request: Option<String>,
    pub folder: Option<String>,
    pub model: Option<String>,
    pub tokens: u64,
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
    let parts = [
        usage.input_tokens,
        usage.output_tokens,
        usage.cache_creation_input_tokens,
        usage.cache_read_input_tokens,
    ];
    let tokens = parts.into_iter().fold(0, u64::saturating_add);
    Some(Answer {
        at: line.timestamp,
        request: line.request.or(line.message.id),
        folder: line.cwd,
        model: line.message.model,
        tokens,
    })
}
