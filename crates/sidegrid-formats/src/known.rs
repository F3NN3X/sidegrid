//! What a package holds that a screen can name: its widgets, themes and screens, and the values of its plugin.
use crate::foreign;
use crate::installed;
use crate::names::Catalog;
use crate::package::{as_source, embedded_known, embedded_sources, entries};
use crate::piece::{Pieces, filled_in};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// One package, as far as the other packages' screens need to know it. Whatever cannot be read is left out: its own check says why.
pub struct Known {
    pub id: String,
    pub widgets: BTreeMap<String, Value>,
    pub themes: BTreeMap<String, Value>,
    pub screens: BTreeMap<String, Value>,
    /// The shared parts of the user's own. The widgets have them filled in. No package has any.
    pub pieces: Pieces,
    /// The values its plugin brings, by the names the plugin gives them. None without a plugin.
    pub values: Option<Catalog>,
    /// Why there are no values, when its plugin.json is missing or cannot be read.
    pub plugin_problem: Option<String>,
    pub(crate) plugin: Option<Value>,
    /// Sidegrid's values and commands with those of the plugin, once somebody asked for them.
    pub(crate) whole: OnceLock<Catalog>,
    /// The same with the plugin's under [`OWN`].
    pub(crate) shown: OnceLock<Catalog>,
}

/// What a plugin is called while a card is looked at that shows its values. Which of its connections they are of is only said by the
/// card. No name of a value has a space in it, so nothing else goes by this.
pub(crate) const OWN: &str = "own plugin";

/// The package whose plugin a widget of the user's own reads as `this.`: it was made from a widget of that. None: it reads none.
pub(crate) fn plugin_of(widget: &Value) -> Option<&str> {
    widget.get("source")?.as_str()?.strip_prefix("pkg.")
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
        let plugin = read(&file).filter(|_| listed);
        let values = plugin
            .as_ref()
            .map(|plugin| Catalog::from_sources([(id, plugin)]));
        let plugin_problem = match (&values, file.is_file()) {
            (Some(_), _) => None,
            (None, false) => Some(format!("{id} has no plugin/plugin.json")),
            (None, true) => Some(format!("the plugin/plugin.json of {id} cannot be read")),
        };
        // What a package may not do is out of its files before anybody has them: the studio, a display, or whoever makes a copy.
        let mut widgets = kind("widgets", "widget.json");
        let pieces = match id {
            "mine" => kind("pieces", "piece.json"),
            _ => Pieces::new(),
        };
        if id == "mine" {
            let all = widgets.into_iter();
            widgets = all
                .map(|(id, widget)| (id, filled_in(widget, &pieces)))
                .collect();
        }
        widgets
            .values_mut()
            .for_each(|widget| foreign::of_widget(id, widget));
        let mut found = Self {
            id: id.to_string(),
            widgets,
            pieces,
            themes: kind("themes", "theme.json"),
            screens: BTreeMap::new(),
            values,
            plugin_problem,
            plugin,
            whole: OnceLock::new(),
            shown: OnceLock::new(),
        };
        let mut screens = kind("screens", "screen.json");
        screens
            .values_mut()
            .for_each(|screen| foreign::of_screen(id, screen, &[&found]));
        found.screens = screens;
        found
    }

    /// What comes with Sidegrid.
    pub fn builtin() -> &'static Self {
        embedded_known()
    }

    /// What its plugin can do: each command by the name it has in the plugin, with what is said of it there.
    pub fn commands(&self) -> impl Iterator<Item = (&String, &Value)> {
        let commands = self.plugin.as_ref().and_then(|p| p.get("commands"));
        commands.and_then(Value::as_object).into_iter().flatten()
    }

    /// What its plugin connects to, as it says it there.
    pub fn connections(&self) -> impl Iterator<Item = &Value> {
        let connections = self.plugin.as_ref().and_then(|p| p.get("connections"));
        connections.and_then(Value::as_array).into_iter().flatten()
    }

    /// What its plugin is called among the sources in [`Known::whole`]: as a screen names it, so a value of it goes by one name.
    pub(crate) fn source(&self) -> String {
        format!("pkg.{}", self.id)
    }

    /// Everything a widget of this package can name: what is Sidegrid's, and what its own plugin brings.
    pub(crate) fn whole(&self) -> &Catalog {
        self.whole.get_or_init(|| self.with_ours(&self.source()))
    }

    /// The same for a card that a display shows.
    pub(crate) fn shown(&self) -> &Catalog {
        self.shown.get_or_init(|| self.with_ours(OWN))
    }

    fn with_ours(&self, source: &str) -> Catalog {
        let own = self.plugin.as_ref().map(|plugin| {
            let mut own = as_source(plugin, source);
            own["title"] = self.id.clone().into();
            own
        });
        let ours = embedded_sources()
            .iter()
            .map(|(id, doc)| (id.as_str(), doc));
        Catalog::from_sources(ours.chain(own.iter().map(|own| (source, own))))
    }

    /// The packages that are installed in the data folder `root` and still are what the user said yes to. Whatever else lies there is
    /// not among them.
    pub fn installed(root: &Path) -> Vec<Self> {
        Self::installed_of(root, |_| true)
    }

    /// The same, of those that `wanted` says yes to: nothing is read of the others.
    pub(crate) fn installed_of(root: &Path, wanted: impl Fn(&str) -> bool) -> Vec<Self> {
        let ids = installed::usable(root, wanted).into_iter();
        ids.map(|id| Self::read(&root.join("packages").join(&id), &id))
            .collect()
    }

    /// Those of the packages in the data folder `root` that the widgets of these were made from, and that aren't among them.
    pub fn behind(root: &Path, known: &[Self]) -> Vec<Self> {
        Self::installed_of(root, |id| Self::is_behind(id, known))
    }

    /// Whether a widget of these was made from this package, and it isn't among them.
    pub fn is_behind(id: &str, known: &[Self]) -> bool {
        let mut widgets = known.iter().flat_map(|own| own.widgets.values());
        !known.iter().any(|own| own.id == id) && widgets.any(|own| plugin_of(own) == Some(id))
    }

    /// From a package folder, or from a folder of them.
    pub fn load(path: &Path) -> Vec<Self> {
        let folders = Self::folders(path).into_iter();
        folders.map(|(id, path)| Self::read(&path, &id)).collect()
    }

    /// The packages there, by id: this folder, or each folder in it with a sidegrid.json. One is named as its folder is.
    pub fn folders(path: &Path) -> Vec<(String, PathBuf)> {
        let name = |p: &Path| {
            p.canonicalize()
                .unwrap_or_else(|_| p.to_path_buf())
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default()
        };
        if path.join("sidegrid.json").is_file() {
            return vec![(name(path), path.to_path_buf())];
        }
        entries(path)
            .into_iter()
            .flatten()
            .filter(|e| e.folder && !e.link && e.path.join("sidegrid.json").is_file())
            .map(|e| (e.name, e.path))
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
