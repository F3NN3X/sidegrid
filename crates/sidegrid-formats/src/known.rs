//! What a package holds that a screen can name: its widgets, themes and screens, and the values of its plugin.
use crate::names::Catalog;
use crate::package::entries;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// One package, as far as the other packages' screens need to know it. Whatever cannot be read is left out: its own check says why.
pub struct Known {
    pub id: String,
    pub widgets: BTreeMap<String, Value>,
    pub themes: BTreeMap<String, Value>,
    pub screens: BTreeSet<String>,
    /// The values its plugin brings, by the names the plugin gives them. None without a plugin.
    pub values: Option<Catalog>,
    /// Why there are no values, when its plugin.json is missing or cannot be read.
    pub plugin_problem: Option<String>,
}

impl Known {
    /// From a folder, under the id given.
    pub fn read(dir: &Path, id: &str) -> Self {
        let kind = |folder: &str, file: &str| -> BTreeMap<String, Value> {
            entries(&dir.join(folder))
                .into_iter()
                .flatten()
                .filter(|e| e.folder && !e.link)
                .filter(|e| crate::package::exact_file(&e.path, file))
                .filter_map(|e| Some((e.name, read(&e.path.join(file))?)))
                .collect()
        };
        let file = dir.join("plugin/plugin.json");
        let listed = crate::package::exact_file(dir, "plugin/plugin.json");
        let values = read(&file)
            .filter(|_| listed)
            .map(|plugin| Catalog::from_sources([(id, &plugin)]));
        let plugin_problem = match (&values, file.is_file()) {
            (Some(_), _) => None,
            (None, false) => Some(format!("{id} has no plugin/plugin.json")),
            (None, true) => Some(format!("the plugin/plugin.json of {id} cannot be read")),
        };
        Self {
            id: id.to_string(),
            widgets: kind("widgets", "widget.json"),
            themes: kind("themes", "theme.json"),
            screens: kind("screens", "screen.json").into_keys().collect(),
            values,
            plugin_problem,
        }
    }

    /// From a package folder, or from a folder of them: each folder with a sidegrid.json is one, named as its folder is.
    pub fn load(path: &Path) -> Vec<Self> {
        let name = |p: &Path| {
            p.canonicalize()
                .unwrap_or_else(|_| p.to_path_buf())
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default()
        };
        if path.join("sidegrid.json").is_file() {
            return vec![Self::read(path, &name(path))];
        }
        entries(path)
            .into_iter()
            .flatten()
            .filter(|e| e.folder && !e.link && e.path.join("sidegrid.json").is_file())
            .map(|e| Self::read(&e.path, &e.name))
            .collect()
    }
}

fn read(path: &Path) -> Option<Value> {
    let text = fs::read_to_string(path).ok()?;
    let text = text.trim_start_matches('\u{feff}');
    // A key written twice is read by one reader as the first and by another as the last: it is not read.
    if crate::dups::first(text).is_some() {
        return None;
    }
    serde_json::from_str(text).ok()
}
