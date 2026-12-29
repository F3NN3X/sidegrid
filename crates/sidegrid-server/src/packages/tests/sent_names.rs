//! What is sent to Themely keeps its names: whoever has the package has cards that name what is in it.
use super::given::{is_clean, screen, unpacked};
use super::*;
use serde_json::json;

impl Scratch {
    fn has_widget(&self, id: &str, title: &str) {
        let doc =
            json!({ "format": 1, "title": title, "icon": "cpu", "view": { "number": "cpu.load" } });
        self.says(&format!("mine/widgets/{id}/widget.json"), &doc);
    }

    fn shows(&self, widgets: &[&str]) {
        let card = |(at, name): (usize, &&str)| json!({ "id": format!("c{at}"), "widget": name, "at": [0, at * 2, 2, 2] });
        let cards: Vec<_> = widgets.iter().enumerate().map(card).collect();
        self.says("mine/screens/desk/screen.json", &json!({
            "format": 1, "title": "Desk", "size": { "width": 1920, "height": 480 }, "grid": { "columns": 12, "rows": 8 },
            "theme": "sidegrid/classic", "pages": [{ "id": "main", "title": "Main", "cards": cards }]
        }));
    }
}

/// Sends the desk, and gives the title of each widget in the package by its name there.
fn sent(packages: &Packages) -> Value {
    let list = packages.store.within(sent::read).expect("a list");
    let own = list.packages.get("acme.desk").cloned().unwrap_or_default();
    let cover = Cover {
        id: Some("acme.desk".into()),
        license: "MIT".into(),
        version: "1.2.0".into(),
        names: own.names,
        ..Cover::shared("Desk", "acme")
    };
    let ready = packages.ready(&screen(None), cover, "TOWER-PC");
    let ready = ready.expect("it is ready");
    assert_eq!(
        [&ready.manifest["license"], &ready.manifest["version"]],
        ["MIT", "1.2.0"]
    );
    let files = unpacked(&ready.bytes);
    is_clean(&files);
    let one = |(name, bytes): (&String, &Vec<u8>)| {
        let name = name.strip_prefix("acme.desk/widgets/")?;
        let name = name.strip_suffix("/widget.json")?;
        let doc: Value = serde_json::from_slice(bytes).expect("JSON");
        Some((name.to_string(), doc["title"].clone()))
    };
    let own = sent::Own {
        of: "screens mine/desk".into(),
        names: ready.names,
        ..Default::default()
    };
    let keep = |list: &mut sent::List| _ = list.packages.insert("acme.desk".into(), own);
    sent::change(&packages.store, keep).expect("kept");
    Value::Object(files.iter().filter_map(one).collect())
}

#[test]
fn a_widget_that_was_sent_is_called_the_same_in_the_next_version() {
    let scratch = Scratch::new("sent-names");
    let packages = scratch.open();
    scratch.has_widget("m", "Load");
    scratch.has_widget("z", "Heat");
    scratch.shows(&["mine/z", "mine/m"]);
    assert_eq!(sent(&packages), json!({ "load": "Load", "heat": "Heat" }));

    // One comes before the others, one has another title, and one is gone while another is called as it was.
    scratch.has_widget("a", "Heat");
    scratch.has_widget("m", "Processor");
    scratch.shows(&["mine/a", "mine/m"]);
    let second = json!({ "heat-2": "Heat", "load": "Processor" });
    assert_eq!(sent(&packages), second);

    // Lost here, a backup has them, and a new one beside them is added to what is there.
    let backup = packages.store.back_up().expect("a backup").name;
    fs::remove_file(scratch.data().join("state/sent.json")).expect("lost");
    let restored = packages.store.restore(&backup, true).expect("put back");
    packages.expect(&restored.packages, &restored.sent);
    scratch.shows(&["mine/z", "mine/a", "mine/m"]);
    let all = json!({ "heat": "Heat", "heat-2": "Heat", "load": "Processor" });
    assert_eq!(sent(&packages), all);

    // One that can't be read never counts as none.
    scratch.has("state/sent.json", b"{");
    assert!(packages.store.within(sent::read).is_err());
    assert!(sent::change(&packages.store, |list| list.packages.clear()).is_err());
}
