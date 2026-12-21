//! What a package's widgets reach, as the checker finds it while it resolves their names. The access list is made from this,
//! so it can only say what the checker itself understood.
use crate::names::{Found, PLUGIN};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Default)]
pub struct Used {
    /// Values that ask before a widget of a package may show them: the name they are declared under, and their label.
    pub private: BTreeMap<String, String>,
    /// Commands of Sidegrid's own sources: the command, the source's title and the command's title.
    pub commands: BTreeMap<String, (String, String)>,
    /// Web pages by id: a short name and a sentence.
    pub webs: BTreeMap<String, (String, String)>,
}

impl Used {
    /// A value that was read.
    pub fn value(&mut self, (_, key, def): Found<'_>) {
        if def.get("private") != Some(&Value::Bool(true)) {
            return;
        }
        let label = def.get("label").and_then(Value::as_str).unwrap_or(key);
        self.private.insert(key.to_string(), label.to_string());
    }

    /// A command that was sent. The plugin's own are listed from its file.
    pub fn command(&mut self, (source, key, def): Found<'_>, source_title: &str) {
        if source == PLUGIN {
            return;
        }
        let title = def.get("title").and_then(Value::as_str).unwrap_or(key);
        self.commands.insert(
            key.to_string(),
            (source_title.to_string(), title.to_string()),
        );
    }

    pub fn web(&mut self, id: String, title: String, detail: String) {
        self.webs.insert(id, (title, detail));
    }
}
