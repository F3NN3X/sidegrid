//! A package that needs another one, one that was changed by hand, and one that says it is somebody it isn't.
use super::*;

const DESK: &str = "acme.desk";

fn name(told: &Value) -> &str {
    told["offer"].as_str().expect("a name")
}

fn says(done: Result<Value, Not>, part: &str) -> bool {
    matches!(&done, Err(Not::Say(say)) if say.contains(part))
}

impl Scratch {
    /// The file of a package with a screen, whose one card is the widget of the other package.
    fn desk(&self, version: &str, needs: &str, card: &Value) -> Vec<u8> {
        let folder = self.0.join("made").join(DESK);
        if !folder.exists() {
            fs::create_dir_all(self.0.join("made")).expect("made");
            create(Kind::Screen, DESK, &self.0.join("made")).expect("a package");
        }
        let write = |file: &str, change: &dyn Fn(&mut Value)| {
            let mut doc = parsed(&folder.join(file));
            change(&mut doc);
            fs::write(folder.join(file), doc.to_string()).expect("written");
        };
        write("sidegrid.json", &|doc| {
            doc["version"] = version.into();
            doc["needs"] = json!({ "packages": { ID: needs } });
        });
        write("screens/desk/screen.json", &|doc| {
            let mut card = card.clone();
            (card["id"], card["at"]) = ("a".into(), json!([0, 0, 2, 2]));
            card["widget"] = "acme.dial/dial".into();
            doc["pages"][0]["cards"] = json!([card]);
        });
        packed(&folder, &setup()).expect("packed")
    }
}

#[test]
fn what_it_does_with_another_package_is_asked_and_that_one_has_to_be_there() {
    let scratch = Scratch::new("needs");
    let packages = scratch.open();
    let private = json!({ "settings": { "value": MORE } });
    let first = scratch.desk("1.0.0", "2.0.0", &private);
    assert!(says(
        packages.offer(&first),
        "It needs acme.dial 2.0.0. Install that first."
    ));
    install(&packages, &scratch.file(ID, "1.0.0", "cpu.load"));
    assert!(
        says(packages.offer(&first), "Install that first."),
        "too old"
    );
    install(&packages, &scratch.file(ID, "2.0.0", "cpu.load"));

    let told = packages.offer(&first).expect("one");
    let asks = told["asks"].as_array().expect("a list");
    assert!(
        asks[0]["say"]
            .as_str()
            .is_some_and(|say| say.starts_with("Can show")),
        "{asks:?}"
    );
    assert_eq!(asks.len(), 2);
    // The other one is another by now, so what was asked about is too.
    install(&packages, &scratch.file(ID, "2.1.0", "gpu.temp"));
    let late = packages.install(name(&told), true, None);
    assert!(
        matches!(late, Err(Not::Files(Refused::Stale(_)))),
        "{late:?}"
    );
    install(&packages, &first);

    // The same with a newer number goes in, and one that does more asks.
    let same = packages.offer(&scratch.desk("1.1.0", "2.0.0", &private));
    assert_eq!(same.expect("one")["ask"], "no");
    let more = json!({ "settings": { "value": MORE }, "tap": { "do": "obs.stream" } });
    let more = packages
        .offer(&scratch.desk("1.2.0", "2.0.0", &more))
        .expect("one");
    assert_eq!(
        (&more["ask"], more["asks"].as_array().map(Vec::len)),
        (&"yes".into(), Some(1))
    );
}

#[test]
fn one_that_was_changed_is_used_after_a_yes_to_what_it_is_now() {
    let scratch = Scratch::new("changed");
    let packages = scratch.open();
    let root = scratch.data();
    install(&packages, &scratch.file(ID, "1.0.0", "cpu.load"));
    // What Windows puts in a folder that somebody looks at is no change.
    for name in ["Thumbs.db", "widgets/dial/desktop.ini"] {
        fs::write(root.join("packages/acme.dial").join(name), "x").expect("written");
    }
    drop(packages);
    let packages = scratch.open();
    assert!(
        matches!(packages.offer_changed(ID), Err(Not::Missing)),
        "it is what it was"
    );
    drop(packages);
    let widget = root.join("packages/acme.dial/widgets/dial/widget.json");
    let mut doc = parsed(&widget);
    doc["settings"][0]["default"] = MORE.into();
    fs::write(&widget, doc.to_string()).expect("written");

    let packages = scratch.open();
    assert!(Known::installed(&root).is_empty());
    let first = scratch.desk("1.0.0", "1.0.0", &json!({}));
    assert!(says(packages.offer(&first), "It needs acme.dial"));
    let told = packages.offer_changed(ID).expect("one");
    assert_eq!(
        (&told["ask"], &told["changed"]),
        (&"yes".into(), &true.into())
    );
    let asks = told["asks"].as_array().expect("a list");
    assert!(
        asks.contains(&json!({ "say": "Can show: Next appointment." })),
        "{asks:?}"
    );
    assert!(matches!(
        packages.install(name(&told), false, None),
        Err(Not::Ask)
    ));
    packages
        .install(name(&told), true, None)
        .expect("installed");
    assert_eq!(Known::installed(&root).len(), 1);
    assert_eq!(scratch.version().as_deref(), Some("1.0.0"));
}

#[test]
fn nobody_else_is_sidegrid() {
    let scratch = Scratch::new("author");
    let packages = scratch.open();
    scratch.file(ID, "1.0.0", "cpu.load");
    let folder = scratch.0.join("made").join(ID);
    let mut doc = parsed(&folder.join("sidegrid.json"));
    doc["author"] = "Side Gr\u{456}d".into();
    fs::write(folder.join("sidegrid.json"), doc.to_string()).expect("written");
    let typed = folder.to_string_lossy().to_string();
    assert!(says(packages.offer_folder(&typed), "says it was made by"));
    (doc["author"], doc["title"]) = ("Somebody".into(), "Themely Clock".into());
    fs::write(folder.join("sidegrid.json"), doc.to_string()).expect("written");
    assert!(says(packages.offer_folder(&typed), "is called"));
}
