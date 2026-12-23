//! A data folder with files of its own, and sources that are made up.
use super::super::files::Files;
use super::super::*;
use crate::history::History as Readings;
use serde_json::json;
use sidegrid_sources::{Context, Host, Reading, Source, State};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The timer, in this state after this long. Like the real ones it says that it reads before it has read anything.
pub struct Late(pub Duration, pub &'static str);

impl Source for Late {
    fn id(&self) -> &'static str {
        "timer"
    }

    fn declares(&self) -> &'static [&'static str] {
        &["timer"]
    }

    fn run<'a>(&'a self, context: &'a Context) -> sidegrid_sources::Run<'a> {
        Box::pin(async move {
            context.state(State::Ok { note: None });
            tokio::time::sleep(self.0).await;
            context.publish(vec![Reading::new("timer.state", self.1)]);
            while context.command().await.is_some() {}
            Ok(())
        })
    }
}

/// A folder that goes when nothing uses it any more.
#[derive(Default)]
pub struct Root(PathBuf);

impl std::ops::Deref for Root {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A data folder and what goes with it.
pub struct World {
    pub parts: Parts,
    pub readings: Arc<Readings>,
    /// After the parts, which hold the history's file.
    pub root: Root,
}

impl World {
    pub fn new(name: &str, sources: &[Arc<dyn Source>]) -> Self {
        let root =
            std::env::temp_dir().join(format!("sidegrid-logic-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Self::on(Root(root), sources)
    }

    pub fn on(root: Root, sources: &[Arc<dyn Source>]) -> Self {
        let store = Arc::new(Store::open(&root, "2.0.0"));
        let readings = Arc::new(Readings::open(Arc::clone(&store)));
        let values = Values::new(Arc::clone(&store), Arc::clone(&readings), sources);
        let displays = Arc::new(Displays::new(Arc::clone(&store), Arc::clone(&values), 1));
        let parts = Parts {
            store,
            values,
            displays,
        };
        Self {
            parts,
            readings,
            root,
        }
    }

    pub fn put(&self, file: &str, doc: &Value) {
        let file = self.root.join(file);
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("made");
        std::fs::write(file, doc.to_string()).expect("written");
    }

    /// One display, `desk`, with these settings beside its name.
    pub fn display(&self, more: &Value) {
        let mut display = json!({ "id": "desk", "title": "Desk", "kind": "page" });
        for (key, value) in more.as_object().into_iter().flatten() {
            display[key] = value.clone();
        }
        let displays = json!({ "format": 1, "displays": [display] });
        self.put("state/displays.json", &displays);
    }

    pub fn screen(&self, id: &str, title: &str, rules: &Value) {
        let page = |id: &str| json!({ "id": id, "title": id, "cards": [] });
        let screen = json!({
            "format": 1, "title": title, "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
            "theme": "sidegrid/classic", "pages": [page("one"), page("two"), page("three")], "rules": rules
        });
        self.put(&format!("mine/screens/{id}/screen.json"), &screen);
    }

    pub fn alerts(&self, quiet: &Value, alerts: &Value) {
        let mut doc = json!({ "format": 1, "alerts": alerts });
        if !quiet.is_null() {
            doc["quiet"] = quiet.clone();
        }
        self.put("state/alerts.json", &doc);
    }

    pub fn files(&self) -> Files {
        let parts = self.parts.clone();
        let mut files = Files::new(parts.store, parts.values, parts.displays);
        files.look(&BTreeSet::new(), true);
        files
    }

    /// The timer is in this state now.
    pub fn timer(&self, state: &str) {
        let values = &self.parts.values;
        values.publish("timer", vec![Reading::new("timer.state", state)]);
        values.state("timer", State::Ok { note: None });
    }
}

pub fn timer() -> Vec<Arc<dyn Source>> {
    vec![Arc::new(Late(Duration::ZERO, "off"))]
}
