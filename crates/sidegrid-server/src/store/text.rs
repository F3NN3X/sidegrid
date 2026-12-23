//! JSON as it is kept: one thing to a line, in the order it was written in, so a person can read and change it.
use serde_json::Value;
use sidegrid_formats::{bundle, cannot_read, explain, saved_by_later};

/// The document, when the program can use it: it is JSON, and has the shape of its format. A name in it that is not there is no
/// reason to call it broken: the thing it names can come back.
pub fn usable(bytes: &[u8], format: &str) -> Result<Value, String> {
    let doc: Value = serde_json::from_slice(without_mark(bytes))
        .map_err(|e| format!("this is not valid JSON: {e}"))?;
    if let Some(why) = sidegrid_formats::later(format, &doc) {
        return Err(why);
    }
    let validator = bundle::validator(format).ok_or("there is no such format")?;
    let Some(error) = validator.iter_errors(&doc).next() else {
        return Ok(doc);
    };
    if let Some(by) = saved_by_later(&doc) {
        return Err(cannot_read(&by));
    }
    // The place and the rule, and not what is there: that can be a password.
    let at = explain::readable(error.instance_path());
    let path = error.schema_path().to_string();
    let why = broken(path.rsplit('/').next().unwrap_or_default());
    Err(if at.is_empty() {
        why.to_string()
    } else {
        format!("{at}: {why}")
    })
}

/// Whether one that can't be used is of a later version. Then it is nobody's to put aside, and nobody's to write over.
pub(super) fn is_later(bytes: &[u8], format: &str) -> bool {
    let doc = serde_json::from_slice(without_mark(bytes)).ok();
    doc.is_some_and(|doc| {
        sidegrid_formats::later(format, &doc).is_some() || saved_by_later(&doc).is_some()
    })
}

/// What a rule of a schema asks.
fn broken(rule: &str) -> &'static str {
    match rule {
        "type" => "this is another kind of value than it has to be",
        "required" => "something that is needed isn't there",
        "additionalProperties" | "unevaluatedProperties" => {
            "there is a field this version of Sidegrid doesn't know"
        }
        "const" | "enum" => "this is none of the values it can have",
        "pattern" => "this is not written the way it has to be",
        "maxLength" | "maxItems" | "maximum" => "this is more than it can be",
        "minLength" | "minItems" | "minimum" => "this is less than it can be",
        _ => "this is not what the format asks",
    }
}

/// Some editors put a mark in front of a file, which is not part of it.
pub(super) fn without_mark(json: &[u8]) -> &[u8] {
    json.strip_prefix(b"\xef\xbb\xbf").unwrap_or(json)
}

/// Lays out JSON that has been read before. Nothing but the space between its parts changes.
pub fn tidy(json: &[u8]) -> Vec<u8> {
    let json = without_mark(json);
    let mut out = Vec::with_capacity(json.len() * 2);
    let (mut depth, mut text, mut escaped) = (0usize, false, false);
    let line = |out: &mut Vec<u8>, depth: usize| {
        out.push(b'\n');
        out.resize(out.len() + depth * 2, b' ');
    };
    let mut parts = json.iter().copied().peekable();
    while let Some(c) = parts.next() {
        if text {
            out.push(c);
            text = escaped || c != b'"';
            escaped = c == b'\\' && !escaped;
            continue;
        }
        match c {
            b' ' | b'\t' | b'\r' | b'\n' => {}
            b'{' | b'[' => {
                out.push(c);
                while parts.next_if(u8::is_ascii_whitespace).is_some() {}
                if let Some(end) = parts.next_if(|c| matches!(c, b'}' | b']')) {
                    out.push(end);
                } else {
                    depth += 1;
                    line(&mut out, depth);
                }
            }
            b'}' | b']' => {
                depth = depth.saturating_sub(1);
                line(&mut out, depth);
                out.push(c);
            }
            b',' => {
                out.push(c);
                line(&mut out, depth);
            }
            b':' => out.extend(b": "),
            _ => {
                text = c == b'"';
                out.push(c);
            }
        }
    }
    out.push(b'\n');
    out
}

#[test]
fn tidy_changes_nothing_but_the_space() {
    let json = br#" {"b":[1,{ }, [ ],-2.50e3],"a":"x \" , {\\","c":null} "#;
    let tidied = tidy(json);
    assert_eq!(
        String::from_utf8_lossy(&tidied),
        "{\n  \"b\": [\n    1,\n    {},\n    [],\n    -2.50e3\n  ],\n  \"a\": \"x \\\" , {\\\\\",\n  \"c\": null\n}\n"
    );
    assert_eq!(tidy(&tidied), tidied, "and a second time nothing at all");
}
