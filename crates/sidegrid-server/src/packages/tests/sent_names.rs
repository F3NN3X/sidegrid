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

    // Nor does a backup of now count as a whole one. The one that has the names brings them back, and the damaged file is kept.
    scratch.has(INSTALLED, b"{");
    let made = packages.store.back_up().expect("a backup");
    let lists = [INSTALLED, sent::FILE];
    assert!(!made.has_all_read());
    assert_eq!(made.left, lists);
    let restored = packages.store.restore(&backup, true).expect("put back");
    packages.expect(&restored.packages, &restored.sent);
    let list = packages.store.within(sent::read).expect("a list");
    let names = &list.packages["acme.desk"].names.widgets;
    assert_eq!(names["mine/z"], "heat");
    let aside = packages.store.aside();
    let aside = aside.iter().find(|one| one.file == sent::FILE);
    let aside = scratch.data().join(&aside.expect("put aside").now);
    assert_eq!(fs::read(aside).expect("read"), b"{");
}

#[test]
fn a_theme_that_was_sent_is_called_the_same_with_another_font() {
    let scratch = Scratch::new("sent-theme");
    let packages = scratch.open();
    scratch.says(
        "mine/themes/neon/theme.json",
        &json!({
            "format": 1, "title": "Neon",
            "colors": { "screen": "#101418", "card": "#1a2027", "text": "#f1f4f7", "accent": "#4fb3a5" }
        }),
    );
    let ready = |names: &sent::Names| {
        let cover = Cover {
            id: Some("acme.neon".into()),
            license: "MIT".into(),
            names: names.clone(),
            ..Cover::shared("Neon", "acme")
        };
        let wanted = Wanted {
            name: "mine/neon".into(),
            kind: crate::store::Kind::Themes,
            ..screen(None)
        };
        let ready = packages.ready(&wanted, cover, "TOWER-PC");
        ready.expect("it is ready")
    };
    let first = ready(&sent::Names::default());
    scratch.says(
        "mine/changes/mine/neon.json",
        &json!({ "format": 1, "theme": "mine/neon", "font": "serif" }),
    );
    let second = ready(&first.names);
    assert_eq!(second.names, first.names);
    let files = unpacked(&second.bytes);
    assert!(
        files.contains_key("acme.neon/themes/neon/theme.json"),
        "{:?}",
        files.keys()
    );
}

#[test]
fn only_addresses_of_themely_come_out_of_a_file() {
    let scratch = Scratch::new("sent-addresses");
    let packages = scratch.open();
    let last = json!({
        "version": "1.0.0", "submission": "a", "at": 1, "state": "live",
        "productUrl": "https://themely.dev.evil.example/x", "editUrl": "https://themely.dev/author/products/1/edit"
    });
    scratch.says(
        "state/sent.json",
        &json!({ "format": 1, "packages": { "acme.load": { "of": "widgets mine/load", "names": {}, "last": last } } }),
    );
    let list = packages.store.within(sent::read).expect("a list");
    let last = list.packages["acme.load"]
        .last
        .clone()
        .expect("the last one");
    assert_eq!(last.product_url, None);
    assert!(last.edit_url.is_some());
}
