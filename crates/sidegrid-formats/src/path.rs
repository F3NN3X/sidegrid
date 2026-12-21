//! Filling a path template in: what the plugin asks for, written so that it can only be a place under the connection's address.
use serde_json::Value;
use url::Url;

/// The template with the names in braces filled in from `from`, in one pass: what is filled in is never read as a template,
/// and each value is written with everything but letters, digits and `-_.~` as %-codes, so it stays one part of the path.
///
/// Refused: a name that has no value; a part of the path that is `.` or `..` once decoded, however many values it is made of;
/// and a result that, joined to `base` the way the app does, does not stay under it.
pub fn fill_path(template: &str, from: &Value, base: &Url) -> Result<String, String> {
    let mut text = String::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        text.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('}') else {
            return Err(format!("\"{template}\" has a {{ that is never closed"));
        };
        let name = &rest[open + 1..open + close];
        let part = match from.get(name) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Number(n)) => n.to_string(),
            Some(Value::Bool(b)) => b.to_string(),
            _ => {
                return Err(format!(
                    "\"{template}\" needs {{{name}}}, and there is none"
                ));
            }
        };
        text.push_str(&encode(&part));
        rest = &rest[open + close + 1..];
    }
    text.push_str(rest);
    let before_query = text.split(['?', '#']).next().unwrap_or_default();
    if before_query.split('/').any(dots) {
        return Err(format!(
            "\"{text}\" has a . or .. part, which leaves the connection's address"
        ));
    }
    let mut base = base.clone();
    if !base.path().ends_with('/') {
        let path = format!("{}/", base.path());
        base.set_path(&path);
    }
    match base.join(&text) {
        Ok(joined)
            if joined.origin() == base.origin() && joined.path().starts_with(base.path()) => {}
        _ => {
            return Err(format!(
                "\"{text}\" does not stay under the connection's address"
            ));
        }
    }
    Ok(text)
}

/// Whether a part is `.` or `..` when read the way a server reads it, even when its codes were written twice or three times.
fn dots(part: &str) -> bool {
    let mut part = part.to_string();
    for _ in 0..4 {
        if part == "." || part == ".." {
            return true;
        }
        let decoded: String = percent_decode(&part);
        if decoded == part {
            return false;
        }
        part = decoded;
    }
    true
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let code = (bytes[i] == b'%' && i + 2 < bytes.len())
            .then(|| {
                text.get(i + 1..i + 3)
                    .and_then(|h| u8::from_str_radix(h, 16).ok())
            })
            .flatten();
        match code {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn encode(part: &str) -> String {
    let mut out = String::new();
    for byte in part.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
