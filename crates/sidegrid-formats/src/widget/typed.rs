//! What a widget takes the text in its settings for. The user types it for one thing, and with the next version it can be taken for
//! another, so each setting that is read like that is said by itself.
use super::Check;
use crate::names::{Slot, slots};
use crate::used::Typed;
use serde_json::Value;

/// Whether the user can type anything in it. What has its options written out, and what is no text, can't become something else.
fn is_open(setting: &Value) -> bool {
    match setting.get("type").and_then(Value::as_str) {
        Some("text" | "value" | "values" | "picture") => true,
        Some("choice") => setting.get("options").is_none(),
        _ => false,
    }
}

impl Check<'_> {
    /// For a widget of the package itself: what its settings are for by their type, the fields of a list too.
    pub(super) fn typed_by_type(&mut self, doc: &Value, within: &str) {
        let key = if within.is_empty() {
            "settings"
        } else {
            "fields"
        };
        let all = doc.get(key).and_then(Value::as_array);
        for setting in all.into_iter().flatten() {
            let id = setting.get("id").and_then(Value::as_str);
            let id = format!("{within}{}", id.unwrap_or_default());
            match setting.get("type").and_then(Value::as_str) {
                Some("value" | "values") => self.typed(Typed::Value, &id),
                Some("picture") => self.typed(Typed::Picture, &id),
                Some("list") => self.typed_by_type(setting, &format!("{id}.")),
                _ => {}
            }
            if within.is_empty() && is_open(setting) {
                self.open.insert(id);
            }
        }
    }

    /// The settings in the braces of this text are read as this.
    pub(super) fn typed_in(&mut self, text: &str, what: Typed) {
        for slot in slots(text).into_iter().flatten() {
            let names = match slot {
                Slot::Value { name, .. } => vec![name],
                Slot::Of(a, b) => vec![a, b],
            };
            for id in names.iter().filter_map(|name| name.strip_prefix("set.")) {
                if self.open.contains(id) {
                    self.typed(what, id);
                }
            }
        }
    }

    fn typed(&mut self, what: Typed, id: &str) {
        if let Some(widget) = &self.widget {
            self.reach.typed.insert((what, format!("{widget}/{id}")));
        }
    }
}
