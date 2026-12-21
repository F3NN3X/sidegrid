//! What is written of the connections anywhere but in their own file: without what is kept for this PC alone.
use super::text;
use serde_json::Value;
use sidegrid_formats::hide_secrets;
use std::path::Path;

/// The connections with nothing in the place of each secret, and where those are. None for a file that can't be used: in that it
/// can't be told what is one.
pub fn blanked(root: &Path, json: &[u8]) -> Option<(Vec<u8>, Vec<String>)> {
    let mut doc = text::usable(json, "Connections").ok()?;
    let hidden = hide_secrets(&mut doc, root);
    // What is kept here is nowhere on another PC, so there it is empty and asked for again.
    let all = doc.get_mut("connections").and_then(Value::as_array_mut);
    for connection in all.into_iter().flatten().filter_map(Value::as_object_mut) {
        if connection.get("address").is_some_and(Value::is_object) {
            connection.remove("address");
        }
        let fields = connection.get_mut("fields").and_then(Value::as_object_mut);
        for (_, value) in fields.into_iter().flatten() {
            if value.get("kept").is_some() {
                *value = Value::from("");
            }
        }
    }
    Some((text::tidy(doc.to_string().as_bytes()), hidden))
}
