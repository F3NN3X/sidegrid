//! What settings.json says that the schema cannot: that the screen it names is there, and that nothing in it points the user at
//! a place other than the one it shows.
use super::{address, items, repeats, screens, text, unique};
use crate::explain::join;
use crate::finding::{Level, Rule, Sink};
use serde_json::Value;
use std::path::Path;

pub(super) fn check(doc: &Value, root: &Path, sink: &mut Sink) {
    if let Some(name) = doc
        .get("screen")
        .and_then(Value::as_str)
        .filter(|n| *n != "fit")
    {
        screens::find(root, name, "screen", Level::Error, sink);
    }
    if let Some(found) = doc.pointer("/network/data/address").and_then(Value::as_str) {
        address::check(found, "network.data.address", sink);
    }
    let programs = items(doc.pointer("/safety/approved"));
    let ids: Vec<(String, String)> = programs
        .iter()
        .enumerate()
        .map(|(i, p)| {
            (
                format!("safety.approved[{i}].id"),
                text(p, "id").to_string(),
            )
        })
        .collect();
    unique("approved program", &ids, sink);
    for (i, program) in programs.iter().enumerate() {
        let run = text(program, "run");
        if !absolute(run) {
            sink.warning(
                Rule::Meaning,
                &join(&format!("safety.approved[{i}]"), "run"),
                "the program is found by its name, so which one runs depends on where Windows looks",
                "write the whole path, such as C:\\Tools\\program.exe",
            );
        }
    }
    let names: Vec<(String, String)> = items(doc.pointer("/network/names"))
        .iter()
        .enumerate()
        .filter_map(|(i, n)| {
            Some((
                format!("network.names[{i}]"),
                n.as_str()?.to_ascii_lowercase(),
            ))
        })
        .collect();
    repeats("names", &names, sink);
    let signers = items(doc.pointer("/safety/signers"));
    for (i, signer) in signers.iter().enumerate() {
        let key = text(signer, "key").trim();
        if let Some(first) = signers[..i]
            .iter()
            .position(|s| text(s, "key").trim() == key)
        {
            sink.error(
                Rule::Names,
                &format!("safety.signers[{i}].key"),
                format!("this key is already listed, at safety.signers[{first}]"),
                "list each key once",
            );
        }
    }
}

/// A drive and a folder, or a share.
fn absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    path.starts_with("\\\\")
        || (bytes.len() > 2
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && matches!(bytes[2], b'\\' | b'/'))
}
