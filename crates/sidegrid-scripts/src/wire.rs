//! What the host and the helper say to each other: one JSON message on each line, none longer than MOST_MESSAGE.
use crate::Trouble;
use serde_json::{Value as Json, json};
use std::io::{self, BufRead, Write};
use std::time::Duration;

/// The longest message either side writes or reads.
pub const MOST_MESSAGE: usize = 10 * 1024 * 1024;
/// How many levels a message puts around a value from a script, at most: `{"call":{"last":{"cpu": …}}}`.
const AROUND: usize = 3;

/// Text with what could mislead a reader taken out: control characters, and the characters that turn text round.
pub fn clean(text: &str) -> String {
    text.chars()
        .filter_map(|c| match c {
            '\n' | '\t' => Some(' '),
            c if c.is_control() => None,
            '\u{ad}'
            | '\u{61c}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}'
            | '\u{feff}' => None,
            c => Some(c),
        })
        .collect()
}

/// A message as it is sent, or none when the other side would not read it: it is too long, or takes too much to hold.
pub fn line(message: &Json) -> Option<String> {
    if !crate::count::fits(message, AROUND) {
        return None;
    }
    let mut text = message.to_string();
    text.push('\n');
    (text.len() <= MOST_MESSAGE).then_some(text)
}

pub fn write(to: &mut impl Write, message: &Json) -> io::Result<()> {
    let text = line(message)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "message too long"))?;
    to.write_all(text.as_bytes())?;
    to.flush()
}

/// The next message, or none at the end. A line longer than the most is an error, and is not read to its end.
pub fn read(from: &mut impl BufRead) -> io::Result<Option<Json>> {
    let mut line = Vec::new();
    loop {
        let chunk = from.fill_buf()?;
        if chunk.is_empty() {
            return if line.is_empty() {
                Ok(None)
            } else {
                Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "a message was cut off",
                ))
            };
        }
        let (take, end) = match chunk.iter().position(|b| *b == b'\n') {
            Some(at) => (at + 1, true),
            None => (chunk.len(), false),
        };
        if line.len() + take > MOST_MESSAGE + 1 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "message too long",
            ));
        }
        line.extend_from_slice(&chunk[..take]);
        from.consume(take);
        if end {
            break;
        }
    }
    // Counted as it is parsed, so a message with more parts than anyone sends fails before it is all built, whoever wrote it.
    let text = std::str::from_utf8(&line)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    crate::count::counted(text, AROUND)
        .map(Some)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))
}

pub fn trouble_to_wire(trouble: &Trouble) -> Json {
    let kind = trouble.kind();
    match trouble {
        Trouble::Time(t) => json!({ "kind": kind, "ms": t.as_millis() as u64 }),
        Trouble::Memory(n) | Trouble::Stack(n) | Trouble::Notes(n) | Trouble::Kept(n) => {
            json!({ "kind": kind, "n": n })
        }
        Trouble::Thrown { message, line } => json!({ "kind": kind, "text": message, "line": line }),
        Trouble::Missing(t)
        | Trouble::Value(t)
        | Trouble::Refused(t)
        | Trouble::Helper(t)
        | Trouble::NotShutIn(t) => {
            json!({ "kind": kind, "text": t })
        }
        Trouble::Big | Trouble::Asks => json!({ "kind": kind }),
    }
}

pub fn trouble_from_wire(wire: &Json) -> Trouble {
    let text = || {
        wire["text"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .take(300)
            .collect::<String>()
    };
    let n = || wire["n"].as_u64().unwrap_or_default() as usize;
    match wire["kind"].as_str().unwrap_or_default() {
        "time" => Trouble::Time(Duration::from_millis(
            wire["ms"].as_u64().unwrap_or_default(),
        )),
        "memory" => Trouble::Memory(n()),
        "stack" => Trouble::Stack(n()),
        "notes" => Trouble::Notes(n()),
        "kept" => Trouble::Kept(n()),
        "thrown" => Trouble::Thrown {
            message: clean(&text()),
            line: wire["line"].as_u64().and_then(|l| u32::try_from(l).ok()),
        },
        "missing" => Trouble::Missing(clean(&text())),
        "value" => Trouble::Value(clean(&text())),
        "big" => Trouble::Big,
        "asks" => Trouble::Asks,
        _ => Trouble::Helper(format!(
            "the helper said something that is not understood: {}",
            clean(&text())
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A message with more parts than anyone sends fails as it is read.
    #[test]
    fn a_message_with_too_many_parts_is_not_read() {
        let many = format!("[{}]", vec!["1"; 300_000].join(","));
        assert!(read(&mut io::Cursor::new(format!("{many}\n"))).is_err());
        assert!(read(&mut io::Cursor::new("{\"a\":[1,2]}\n")).is_ok());
    }
}
