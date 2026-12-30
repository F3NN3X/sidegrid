//! What must never go wrong with someone's screens.
use super::*;
use serde_json::json;
use std::fs;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("sidegrid-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("state")).expect("made");
        Self(root)
    }

    fn put(&self, file: &str, text: &str) {
        disk::write(&self.0, &self.0.join(file), text.as_bytes()).expect("written");
    }

    fn text(&self, file: &str) -> String {
        fs::read_to_string(self.0.join(file)).unwrap_or_default()
    }

    fn open(&self) -> Store {
        Store::open(&self.0, "1")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn settings() -> Doc {
    Doc::new(Kind::Settings, None).expect("a document")
}

fn screen(id: &str) -> Doc {
    Doc::new(Kind::Screens, Some(id)).expect("a document")
}

fn a_screen(title: &str) -> Vec<u8> {
    json!({
        "format": 1, "title": title, "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 4 },
        "theme": "sidegrid/classic", "pages": [{ "id": "one", "title": "One", "cards": [] }],
    })
    .to_string()
    .into_bytes()
}

#[test]
fn of_two_writers_with_one_version_one_wins() {
    let scratch = Scratch::new("writers");
    let store = scratch.open();
    let first = store
        .write(&screen("desk"), &a_screen("First"), &MadeFrom::Nothing)
        .expect("written")
        .version;
    let write = |title: &str| {
        let from = MadeFrom::Version(first.clone());
        store.write(&screen("desk"), &a_screen(title), &from)
    };
    let done = std::thread::scope(|s| {
        let writers = ["Left", "Right"].map(|title| s.spawn(move || write(title)));
        writers.map(|w| w.join().expect("no panic"))
    });
    let won: Vec<_> = done.iter().filter_map(|d| d.as_ref().ok()).collect();
    assert_eq!(won.len(), 1, "one of them wins");
    let now = store.read(&screen("desk")).expect("read").version;
    assert_eq!(now.as_ref(), Some(&won[0].version));
    let lost = done.iter().find_map(|d| d.as_ref().err());
    assert!(
        matches!(lost, Some(Refused::Stale(version)) if *version == now),
        "{lost:?}"
    );
    let again = store.write(&screen("desk"), &a_screen("New"), &MadeFrom::Nothing);
    assert!(matches!(again, Err(Refused::Stale(Some(_)))));
}

#[test]
fn an_edit_by_hand_is_a_new_version() {
    let scratch = Scratch::new("by-hand");
    let store = scratch.open();
    let written = store.write(&settings(), br#"{"format":1}"#, &MadeFrom::Nothing);
    let version = written.expect("written").version;
    scratch.put("state/settings.json", r#"{ "format": 1, "debug": true }"#);
    let late = store.write(
        &settings(),
        br#"{"format":1,"debug":false}"#,
        &MadeFrom::Version(version),
    );
    assert!(matches!(late, Err(Refused::Stale(Some(_)))), "{late:?}");
    assert!(scratch.text("state/settings.json").contains("true"));
}

#[test]
fn a_write_cut_off_leaves_the_old_file() {
    let scratch = Scratch::new("cut-off");
    scratch.put("state/settings.json", r#"{ "format": 1, "debug": true }"#);
    let new = disk::make_new(
        &scratch.0,
        &scratch.0.join("state/settings.json"),
        b"{ \"form",
    )
    .expect("made");
    let read = scratch.open().read(&settings()).expect("read");
    assert_eq!(read.json, br#"{ "format": 1, "debug": true }"#);
    assert!(!new.exists(), "what was left behind is taken away");
}

#[test]
fn a_broken_file_is_put_aside_and_never_written_over() {
    let scratch = Scratch::new("broken");
    let broken = "{ \"format\": 1, \"displays\": [";
    scratch.put("state/displays.json", broken);
    scratch.put("mine/screens/desk/screen.json", "{ \"format\": 1 }");
    scratch.put("mine/screens/desk/files/a.png", "a picture");
    // This names a screen that is gone: no reason to lose the display.
    let settings_text = r#"{ "format": 1, "screen": "mine/gone" }"#;
    scratch.put("state/settings.json", settings_text);
    let store = scratch.open();

    let aside = store.aside();
    let files: Vec<_> = aside.iter().map(|a| a.file.as_str()).collect();
    assert_eq!(aside.len(), 2, "{aside:?}");
    assert!(files.contains(&"mine/screens/desk"), "{files:?}");
    let displays = aside.iter().find(|a| a.file == "state/displays.json");
    let now = &displays.expect("the displays").now;
    assert_eq!(scratch.text(now), broken, "as it was");
    let displays = Doc::new(Kind::Displays, None).expect("a document");
    let read = store.read(&displays).expect("the usual");
    assert!(read.version.is_none());
    assert_eq!(scratch.text("state/settings.json"), settings_text);

    // Broken by hand while the server runs: a change made from it puts it aside first.
    scratch.put("state/settings.json", "{ not json");
    let Err(Refused::Broken(_, version)) = store.read(&settings()) else {
        panic!("it cannot be read")
    };
    let from = MadeFrom::Version(version);
    let written = store.write(&settings(), br#"{"format":1}"#, &from);
    written.expect("written");
    let now = &store.aside()[0].now;
    let kept: Vec<_> = store.aside().iter().map(|a| scratch.text(&a.now)).collect();
    assert!(kept.iter().any(|t| t == "{ not json"), "{now}");

    // Or the last ones that were right come back, and nothing is done to a file that is right.
    let debug = br#"{"format":1,"debug":true}"#;
    let version = store.read(&settings()).expect("read").version;
    let from = MadeFrom::Version(version.expect("a version"));
    store.write(&settings(), debug, &from).expect("written");
    scratch.put("state/settings.json", "{ not json either");
    store.last_good_back().expect("back");
    assert_eq!(store.settings(Duration::ZERO).0.debug, Some(true));
    assert!(!scratch.text("state/settings.json").contains("1.0"));
    assert!(matches!(store.last_good_back(), Err(Refused::Stale(_))));
    let kept: Vec<_> = store.aside().iter().map(|a| scratch.text(&a.now)).collect();
    assert!(kept.iter().any(|t| t == "{ not json either"));

    // Also when it was put aside at a start, and nothing was chosen since.
    drop(store);
    scratch.put("state/settings.json", "{ nor this");
    let store = scratch.open();
    assert_eq!(store.settings(Duration::ZERO).0.debug, None);
    store.last_good_back().expect("back");
    assert_eq!(store.settings(Duration::ZERO).0.debug, Some(true));
}

#[test]
fn what_was_written_by_hand_is_good_too_and_a_broken_file_lets_nothing_run_again() {
    let scratch = Scratch::new("good-by-hand");
    let store = scratch.open();
    let now = |store: &Store| store.settings(Duration::ZERO).0;
    let scripts = |store: &Store| now(store).safety.and_then(|safety| safety.scripts);
    assert_eq!(scripts(&store), None);
    let by_hand = r#"{ "format": 1, "debug": true, "safety": { "scripts": false } }"#;
    scratch.put("state/settings.json", by_hand);
    assert_eq!(scripts(&store), Some(false));
    // Broken after that, it is what was written by hand that counts.
    scratch.put("state/settings.json", "{ not json");
    assert_eq!(
        (now(&store).debug, scripts(&store)),
        (Some(true), Some(false))
    );

    // At a start it is put aside, and the rest is as usual. The studio is told the same, and whatever is saved after that keeps it.
    drop(store);
    let store = scratch.open();
    assert_eq!((now(&store).debug, scripts(&store)), (None, Some(false)));
    assert_eq!(settings_of(&scratch.0), Some(false), "for the app too");
    let read = store.read(&settings()).expect("the usual");
    let read: Value = serde_json::from_slice(&read.json).expect("JSON");
    assert_eq!(read, json!({ "format": 1, "safety": { "scripts": false } }));
    let more = |doc: &mut Value| doc["debug"] = true.into();
    store.amend(&settings(), &more).expect("written");
    assert_eq!(scripts(&store), Some(false));
}

fn settings_of(root: &Path) -> Option<bool> {
    let (settings, _) = super::settings::settings(root, Duration::ZERO);
    settings.safety.and_then(|safety| safety.scripts)
}

#[test]
fn a_file_another_program_holds_is_left_alone() {
    use std::os::windows::fs::OpenOptionsExt;
    let scratch = Scratch::new("in-use");
    scratch.put("state/settings.json", "{ \"format\": 1 }");
    scratch.put("mine/screens/desk/screen.json", "{}");
    let _held_too = fs::File::options()
        .read(true)
        .share_mode(0)
        .open(scratch.0.join("mine/screens/desk/screen.json"))
        .expect("held");
    let held = fs::File::options()
        .read(true)
        .share_mode(0)
        .open(scratch.0.join("state/settings.json"))
        .expect("held");
    let store = scratch.open();
    assert_eq!(store.list(Kind::Screens).expect("listed")[0].version, None);
    let write = |from| store.write(&settings(), br#"{"format":1,"debug":true}"#, &from);
    assert!(matches!(write(MadeFrom::Nothing), Err(Refused::Busy)));
    drop(held);
    assert!(store.aside().is_empty());
    assert_eq!(scratch.text("state/settings.json"), "{ \"format\": 1 }");
}

#[test]
fn a_document_with_mistakes_is_refused() {
    let scratch = Scratch::new("checked");
    let store = scratch.open();
    let wrong = store.write(
        &settings(),
        br#"{"format":1,"screen":"sidegrid/no-such"}"#,
        &MadeFrom::Nothing,
    );
    assert!(matches!(wrong, Err(Refused::Wrong(_))), "{wrong:?}");
    assert!(!scratch.0.join("state/settings.json").exists());
}

#[test]
fn no_name_from_outside_leaves_the_folder() {
    for id in [
        "..", "../state", "a/b", "a\\b", "C:", "con", "", "Desk", "a.b", ".hidden", "a%2fb",
    ] {
        let doc = Doc::new(Kind::Screens, Some(id));
        assert!(matches!(doc, Err(Refused::Name)), "{id}");
    }
    for id in [
        "classic",
        "other/classic",
        "../classic",
        "acme.nas/..",
        "acme.nas/a/b",
        "a.b.c/dark",
        "con.nas/dark",
        "acme.nas/con",
        "acme.nas/",
        "/dark",
    ] {
        let doc = Doc::new(Kind::Changes, Some(id));
        assert!(matches!(doc, Err(Refused::Name)), "{id}");
    }
}

#[test]
fn changes_to_a_theme_lie_under_its_package_and_come_back_from_a_backup() {
    let scratch = Scratch::new("changes");
    let store = scratch.open();
    let doc = |id| Doc::new(Kind::Changes, Some(id)).expect("a document");
    let json = |theme: &str| json!({ "format": 1, "theme": theme }).to_string();
    for id in ["sidegrid/classic", "acme.nas/dark"] {
        store
            .write(&doc(id), json(id).as_bytes(), &MadeFrom::Nothing)
            .expect("written");
        store.keep_draft(&doc(id), b"{}").expect("kept");
    }
    let file = "mine/changes/acme.nas/dark.json";
    let version = disk::version(scratch.text(file).as_bytes());
    let other = json("sidegrid/classic");
    let wrong = store.write(
        &doc("acme.nas/dark"),
        other.as_bytes(),
        &MadeFrom::Version(version),
    );
    assert!(matches!(wrong, Err(Refused::Wrong(_))), "{wrong:?}");
    let listed = store.list(Kind::Changes).expect("listed");
    let ids: Vec<_> = listed.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["acme.nas/dark", "sidegrid/classic"]);
    assert_eq!(drafts::all(&scratch.0).len(), 2);

    store
        .write(&screen("desk"), &a_screen("Desk"), &MadeFrom::Nothing)
        .expect("written");
    let picture = store.picture(&screen("desk"), b"\x89PNG\r\n\x1a\n and more");
    let picture = format!("mine/screens/desk/{}", picture.expect("kept"));
    let was = scratch.text(file);
    let made = store.back_up().expect("a backup");
    assert!(made.left.is_empty(), "{:?}", made.left);
    fs::remove_dir_all(scratch.0.join("mine")).expect("gone");
    store.restore(&made.name, false).expect("restored");
    assert_eq!(scratch.text(file), was);
    assert!(scratch.0.join(picture).is_file());
}

fn connections() -> Doc {
    Doc::new(Kind::Connections, None).expect("a document")
}

/// A password in every place one can be: a field of a source, a secret that is listed, a number, and an address.
const WITH_SECRETS: &str = r#"{ "format": 1, "connections": [
    { "id": "obs", "title": "OBS", "for": "obs", "secrets": ["pin"], "address": "http://me:hunter1@obs.example:4455",
      "fields": { "phrase": "hunter2", "pin": 4711, "port": 4455, "fast": true } },
    { "id": "nas", "title": "NAS", "for": "acme.nas/box", "address": "https://nas.example",
      "fields": { "user": "me", "key": "hunter3", "note": "hunter4" } }] }"#;

fn put_a_plugin(scratch: &Scratch) {
    let plugin = json!({ "connections": [{ "id": "box", "fields": [
        { "id": "user", "type": "text" }, { "id": "key", "type": "secret" } ] }] });
    scratch.put("packages/acme.nas/plugin/plugin.json", &plugin.to_string());
}

#[test]
fn a_secret_is_never_told_and_a_save_keeps_it() {
    let scratch = Scratch::new("secrets");
    put_a_plugin(&scratch);
    scratch.put("state/connections.json", WITH_SECRETS);
    let store = scratch.open();
    let read = store.read(&connections()).expect("read");
    let told = String::from_utf8(read.json.clone()).expect("text");
    assert!(!told.contains("hunter") && !told.contains("4711"), "{told}");
    let mut doc: Value = serde_json::from_str(&told).expect("JSON");
    let kept = json!({ "kept": true });
    assert_eq!(doc["connections"][0]["address"], kept);
    let fields = json!({ "phrase": kept, "pin": kept, "port": 4455, "fast": true });
    assert_eq!(doc["connections"][0]["fields"], fields);
    let fields = json!({ "user": "me", "key": kept, "note": kept });
    assert_eq!(doc["connections"][1]["fields"], fields);

    doc["connections"][1]["title"] = "Cellar".into();
    let from = MadeFrom::Version(read.version.expect("a version"));
    let said = store
        .write(&connections(), doc.to_string().as_bytes(), &from)
        .expect("written");
    assert!(!format!("{said:?}").contains("hunter"), "{said:?}");
    let mut now: Value =
        serde_json::from_str(&scratch.text("state/connections.json")).expect("JSON");
    assert_eq!(now["connections"][1]["title"].take(), "Cellar");
    let mut was: Value = serde_json::from_str(WITH_SECRETS).expect("JSON");
    was["connections"][1]["title"].take();
    was["savedBy"] = sidegrid_formats::VERSION.into();
    assert_eq!(now, was, "nothing else is another");

    // One that is new and says something is kept.
    let now = store.read(&connections()).expect("read").version;
    doc["connections"][1]["id"] = "other".into();
    let from = MadeFrom::Version(now.expect("a version"));
    let new = store.write(&connections(), doc.to_string().as_bytes(), &from);
    assert!(matches!(new, Err(Refused::Unusable(_))), "{new:?}");
}

#[test]
fn what_is_wrong_is_told_without_what_is_there() {
    let scratch = Scratch::new("quotes");
    scratch.put(
        "state/connections.json",
        r#"{ "format": 1, "connections": [{ "id": "obs", "title": "OBS", "for": "obs", "address": "hunter1" }] }"#,
    );
    let store = scratch.open();
    let aside = store.aside();
    assert_eq!(aside.len(), 1);
    assert!(aside[0].why.starts_with("connections[0].address: "));
    let why = aside[0].now.replace("state/connections.json", "why.json");
    assert!(!scratch.text(&why).contains("hunter1"));
    for (doc, json) in [
        (
            connections(),
            r#"{"format":1,"connections":[{"id":"hunter2 ","title":"x","for":"hunter2","address":"hunter2"}]}"#,
        ),
        (
            settings(),
            r#"{"format":1,"screen":"mine/hunter2","network":{"names":["hunter2 !"],"data":{"address":"hunter2"}}}"#,
        ),
    ] {
        let refused = store.write(&doc, json.as_bytes(), &MadeFrom::Nothing);
        let Err(Refused::Wrong(findings)) = refused else {
            panic!("{refused:?}")
        };
        assert!(!format!("{findings:?}").contains("hunter2"), "{findings:?}");
    }
}

/// A junction, which anyone can make.
fn link(at: &Path, to: &Path) {
    let made = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([at, to].map(|p| p.to_string_lossy().replace('/', "\\")))
        .output()
        .expect("ran");
    assert!(made.status.success(), "{made:?}");
}

#[test]
fn nothing_goes_through_a_link() {
    let scratch = Scratch::new("links");
    let outside = Scratch::new("links-outside");
    outside.put("20200101-000000/precious.txt", "mine");
    outside.put("desk.json", "{}");
    outside.put(
        "desk/screen.json",
        &String::from_utf8_lossy(&a_screen("Theirs")),
    );
    for folder in ["mine", "drafts", "state/replaced"] {
        fs::create_dir_all(scratch.0.join(folder)).expect("made");
    }
    for at in [
        "state/trash",
        "state/set-aside",
        "drafts/screens",
        "backups",
        "logs",
        "mine/screens",
    ] {
        link(&scratch.0.join(at), &outside.0);
    }
    let store = scratch.open();
    let is_link =
        |done: Result<(), Refused>| assert!(matches!(done, Err(Refused::Link)), "{done:?}");
    is_link(store.read(&screen("desk")).map(|_| ()));
    is_link(
        store
            .write(&screen("new"), &a_screen("New"), &MadeFrom::Nothing)
            .map(|_| ()),
    );
    is_link(store.draft(&screen("desk")).map(|_| ()));
    is_link(store.keep_draft(&screen("desk"), b"{}"));
    is_link(store.drop_draft(&screen("desk")));
    is_link(store.back_up().map(|_| ()));
    assert!(store.aside().is_empty());
    assert!(trash::all(&scratch.0).is_empty() && drafts::all(&scratch.0).is_empty());
    let left = |root: &Path| disk::names(root, root).expect("there");
    assert_eq!(
        left(&outside.0),
        ["20200101-000000", "desk", "desk.json", "state"]
    );

    // One inside a folder that is taken away.
    let old = scratch.0.join("old");
    fs::create_dir_all(&old).expect("made");
    link(&old.join("inside"), &outside.0);
    disk::remove(&scratch.0, &old).expect("gone");
    assert!(!old.exists());
    assert_eq!(outside.text("20200101-000000/precious.txt"), "mine");
}

#[test]
fn an_edit_by_hand_during_a_save_is_never_lost() {
    use std::io::{Seek, Write};
    use std::os::windows::fs::OpenOptionsExt;
    let scratch = Scratch::new("during");
    let store = scratch.open();
    let doc = settings();
    let first = store
        .write(&doc, br#"{"format":1}"#, &MadeFrom::Nothing)
        .expect("written")
        .version;
    let file = doc.file(&scratch.0);
    let new = |text: &[u8]| disk::make_new(&scratch.0, &file, text).expect("made");

    // Saved after the save has looked, and before it puts its own there.
    scratch.put("state/settings.json", "by hand");
    let late = replaced::put(&scratch.0, &doc, &new(b"ours"), &MadeFrom::Version(first));
    assert!(matches!(late, Err(Refused::Stale(Some(_)))), "{late:?}");
    assert_eq!(scratch.text("state/settings.json"), "by hand");

    // Still open in an editor, which writes to it once it is replaced.
    let mut editor = fs::File::options()
        .write(true)
        .share_mode(7)
        .open(&file)
        .expect("open");
    let from = MadeFrom::Version(disk::version(b"by hand"));
    let old = replaced::put(&scratch.0, &doc, &new(b"ours"), &from).expect("replaced");
    assert!(!old.by_hand);
    editor.rewind().expect("at the start");
    editor.write_all(b"later still").expect("written");
    drop(editor);
    assert_eq!(scratch.text("state/settings.json"), "ours");
    assert_eq!(
        fs::read(old.path.expect("kept")).expect("there"),
        b"later still"
    );

    // The next save sees that, and keeps it apart.
    let now = MadeFrom::Version(disk::version(b"ours"));
    replaced::put(&scratch.0, &doc, &new(b"ours too"), &now).expect("replaced");
    let copies = store.copies();
    assert_eq!(copies.len(), 1);
    assert_eq!(scratch.text(&copies[0].now), "later still");

    // The last twenty are kept, in order.
    for n in 0..25 {
        let now = disk::version(scratch.text("state/settings.json").as_bytes());
        let text = format!("number {n}");
        replaced::put(
            &scratch.0,
            &doc,
            &new(text.as_bytes()),
            &MadeFrom::Version(now),
        )
        .expect("replaced");
    }
    let kept = disk::names(&scratch.0, &scratch.0.join("state/replaced/settings")).expect("there");
    assert_eq!(kept.len(), 21, "and the one by hand");
    let newest = format!("state/replaced/settings/{}", kept[20]);
    assert_eq!(scratch.text(&newest), "number 23");
}

/// A write that came to a stop with the old one gone and the new one not there: what is on the disk then. Gives the text that was
/// there and the paths of the new one and the old one.
fn cut_off(scratch: &Scratch, id: &str) -> (String, PathBuf, PathBuf) {
    let file = format!("mine/screens/{id}/screen.json");
    let before = String::from_utf8(a_screen("Before")).expect("text");
    let new = format!("mine/screens/{id}/.screen.json.1-0.new");
    let name = "000007-20260101-000000.json";
    let old = format!("state/replaced/screens/{id}/{name}");
    let from = disk::version(before.as_bytes());
    let mark = json!({ "new": ".screen.json.1-0.new", "old": name, "from": from });
    scratch.put(&new, &String::from_utf8(a_screen("After")).expect("text"));
    scratch.put(&old, &before);
    scratch.put(
        &format!("state/replacing/screens+{id}.json"),
        &mark.to_string(),
    );
    let _ = fs::remove_file(scratch.0.join(file));
    (before, scratch.0.join(new), scratch.0.join(old))
}

/// Another program that has it open: with 1 others can read it, with 0 they can't.
fn hold(file: &Path, share: u32) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    let mut open = fs::File::options();
    open.read(true).share_mode(share).open(file).expect("open")
}

fn title_of(store: &Store, doc: &Doc) -> String {
    let json = store.read(doc).expect("there").json;
    let doc: Value = serde_json::from_slice(&json).expect("JSON");
    doc["title"].as_str().expect("a title").to_string()
}

#[test]
fn a_document_that_lost_its_file_comes_back_and_is_never_gone() {
    let scratch = Scratch::new("lost");
    // At a start, and at the next read.
    let (before, new, _) = cut_off(&scratch, "desk");
    let store = scratch.open();
    assert_eq!(scratch.text("mine/screens/desk/screen.json"), before);
    assert!(!new.exists() && replaced::marked(&scratch.0).is_empty());
    let (_, new, _) = cut_off(&scratch, "side");
    assert_eq!(title_of(&store, &screen("side")), "Before");
    assert!(!new.exists() && replaced::marked(&scratch.0).is_empty());

    // The old one can be read and not moved: then it is the new one.
    let (_, _, old) = cut_off(&scratch, "held");
    let held = hold(&old, 1);
    assert_eq!(title_of(&store, &screen("held")), "After");
    drop(held);

    // Neither: it is busy, also for a list, a save and three starts, until it is free.
    let (_, _, old) = cut_off(&scratch, "shut");
    let held = hold(&old, 0);
    let shut = screen("shut");
    for _ in 0..3 {
        let store = scratch.open();
        assert!(matches!(store.read(&shut), Err(Refused::Busy)));
    }
    let listed = store.list(Kind::Screens).expect("listed");
    let listed = listed.iter().find(|l| l.id == "shut").expect("there");
    assert_eq!(listed.version, None);
    let new = store.write(&shut, &a_screen("New"), &MadeFrom::Nothing);
    assert!(matches!(new, Err(Refused::Busy)), "{new:?}");
    drop(held);
    assert_eq!(title_of(&store, &shut), "Before");

    // Thrown away after the write was done: the mark that stayed brings nothing back.
    let (_, new, old) = cut_off(&scratch, "gone");
    fs::remove_file(new).expect("in its place, and thrown away");
    assert!(matches!(store.read(&screen("gone")), Err(Refused::Missing)));
    assert!(old.exists());
}

#[test]
fn a_save_waits_for_a_file_that_is_held_and_then_leaves_it_as_it_was() {
    let scratch = Scratch::new("held-save");
    let store = scratch.open();
    let doc = settings();
    let write = |json: &[u8], from: &str| {
        let from = MadeFrom::Version(from.to_string());
        store.write(&doc, json, &from)
    };
    let first = store
        .write(&doc, br#"{"format":1}"#, &MadeFrom::Nothing)
        .expect("written")
        .version;
    let was = scratch.text("state/settings.json");
    let file = doc.file(&scratch.0);
    let held = hold(&file, 1);
    let late = write(br#"{"format":1,"debug":true}"#, &first);
    assert!(matches!(late, Err(Refused::Busy)), "{late:?}");
    assert_eq!(store.state(), WireDataState::Ok, "in use is not read-only");
    assert_eq!(scratch.text("state/settings.json"), was);
    assert!(replaced::marked(&scratch.0).is_empty());
    let left = disk::names(&scratch.0, &scratch.0.join("state")).expect("there");
    assert!(!left.iter().any(|n| disk::is_new(n)), "{left:?}");

    let done = std::thread::scope(|s| {
        s.spawn(move || {
            std::thread::sleep(Duration::from_millis(1200));
            drop(held);
        });
        write(br#"{"format":1,"debug":true}"#, &first)
    });
    let second = done.expect("written once it is free").version;
    assert_ne!(first, second);
}

#[test]
fn a_text_by_hand_is_told_until_it_is_seen() {
    let scratch = Scratch::new("told");
    // Written just before the file was replaced.
    let (_, new, old) = cut_off(&scratch, "desk");
    fs::write(&old, "by hand").expect("written");
    fs::rename(&new, scratch.0.join("mine/screens/desk/screen.json")).expect("in its place");
    let store = scratch.open();
    let copies = store.copies();
    assert_eq!(copies.len(), 1);
    assert_eq!(copies[0].file, "mine/screens/desk/screen.json");
    assert_eq!(scratch.text(&copies[0].now), "by hand");
    assert!(store.seen("state/settings.json").is_err());
    store.seen(&copies[0].now).expect("seen");
    assert!(store.copies().is_empty());
    assert_eq!(replaced::all_by_hand(&scratch.0).len(), 1, "it is kept");
}

#[test]
fn a_secret_goes_nowhere_else_and_no_copy_has_it() {
    let scratch = Scratch::new("elsewhere");
    put_a_plugin(&scratch);
    scratch.put("state/connections.json", WITH_SECRETS);
    let store = scratch.open();
    let read = || {
        let read = store.read(&connections()).expect("read");
        let doc: Value = serde_json::from_slice(&read.json).expect("JSON");
        (doc, MadeFrom::Version(read.version.expect("a version")))
    };
    let write = |doc: &Value, from: &MadeFrom| {
        store.write(&connections(), doc.to_string().as_bytes(), from)
    };
    for (key, other) in [
        ("address", "https://evil.example"),
        ("address", "http://nas.example"),
        ("address", "https://nas.example:444"),
        ("for", "obs"),
    ] {
        let (mut doc, from) = read();
        doc["connections"][1][key] = other.into();
        let done = write(&doc, &from);
        assert!(
            matches!(done, Err(Refused::Unusable(_))),
            "{other}: {done:?}"
        );
    }
    let (mut doc, from) = read();
    doc["connections"][1]["address"] = "https://NAS.example:443/other".into();
    write(&doc, &from).expect("the same place");
    // Only a secret is gone: no copy.
    let (mut doc, from) = read();
    doc["connections"][1]["fields"]["key"] = "".into();
    write(&doc, &from).expect("written");
    let folder = scratch.0.join("state/replaced/connections");
    let copies = disk::names(&scratch.0, &folder).expect("there");
    assert_eq!(copies.len(), 1, "{copies:?}");
    let copy = scratch.text(&format!("state/replaced/connections/{}", copies[0]));
    assert!(
        copy.contains("nas.example") && !copy.contains("hunter"),
        "{copy}"
    );
    // What a stop left with its secrets. With a mark it can be the only file there is, and nothing touches it.
    let left = format!("state/replaced/connections/{}", copies[0]);
    scratch.put(&left, WITH_SECRETS);
    scratch.put("state/replacing/connections.json", "{}");
    replaced::blank_all(&scratch.0);
    assert_eq!(scratch.text(&left), WITH_SECRETS);
    scratch.put(
        &format!("state/replaced/connections/{}", copies[0]),
        WITH_SECRETS,
    );
    scratch.open();
    let copy = scratch.text(&format!("state/replaced/connections/{}", copies[0]));
    assert!(
        copy.contains("nas.example") && !copy.contains("hunter"),
        "{copy}"
    );

    let (mut doc, from) = read();
    doc["connections"][1]["address"] = "https://nas.example/?key=hunter6".into();
    doc["connections"][1]["fields"] = json!({});
    write(&doc, &from).expect("written");
    assert_eq!(
        read().0["connections"][1]["address"],
        json!({ "kept": true })
    );
}

#[test]
fn a_save_goes_on_while_a_backup_is_made() {
    let scratch = Scratch::new("meanwhile");
    let store = scratch.open();
    let desk = screen("desk");
    let write = |title: &str, from: &MadeFrom| store.write(&desk, &a_screen(title), from);
    let first = write("Before", &MadeFrom::Nothing).expect("written");
    let made = store.make_backup(Why::You, None, || {
        write("After", &MadeFrom::Version(first.version.clone())).expect("it doesn't wait");
    });
    let made = made.expect("a backup");
    assert!(made.left.is_empty(), "{:?}", made.left);
    assert_eq!(title_of(&store, &desk), "After");
    store.restore(&made.name, false).expect("restored");
    assert_eq!(title_of(&store, &desk), "Before");
}

#[test]
fn a_backup_has_the_screen_that_is_between_the_two_moves_of_a_save() {
    let scratch = Scratch::new("between");
    let store = scratch.open();
    store
        .write(&screen("desk"), &a_screen("Desk"), &MadeFrom::Nothing)
        .expect("written");
    let file = scratch.0.join("mine/screens/desk/screen.json");
    let old = scratch.0.join("old.json");
    let made = std::thread::scope(|threads| {
        let moves = disk::MOVES.read().expect("a save");
        fs::rename(&file, &old).expect("the first move");
        let made = threads.spawn(|| store.back_up().expect("a backup"));
        std::thread::sleep(Duration::from_millis(300));
        fs::rename(&old, &file).expect("the second");
        drop(moves);
        made.join().expect("made")
    });
    fs::remove_file(&file).expect("gone");
    store.restore(&made.name, false).expect("restored");
    assert_eq!(title_of(&store, &screen("desk")), "Desk");
}

#[test]
fn a_backup_without_connections_leaves_rust_panel_paired() {
    let scratch = Scratch::new("no-connections");
    let store = scratch.open();
    let panel = json!({ "id": "rp", "title": "RP", "for": "rust-panel", "address": "http://pc.example", "secrets": ["key"] });
    let here = json!({ "format": 1, "connections": [panel] });
    scratch.put("state/connections.json", &here.to_string());
    let broken = "sidegrid-backup/state/connections.json";
    for more in [None, Some((broken, &b"{ not"[..]))] {
        let about = Some(("sidegrid-backup/backup.json", ABOUT));
        let file: Vec<_> = about.into_iter().chain(more).collect();
        let name = store.take_in_backup(&a_zip(&file)[..]).expect("taken in");
        store.restore(&name, true).expect("restored");
        let now: Value =
            serde_json::from_str(&scratch.text("state/connections.json")).expect("JSON");
        assert_eq!(now["connections"], here["connections"]);
    }
}

#[test]
fn a_lock_that_nobody_holds_goes() {
    let scratch = Scratch::new("locks");
    let store = scratch.open();
    let held = store.own(&screen("held"));
    for n in 0..1000 {
        let _ = store.read(&screen(&format!("gone-{n}")));
    }
    assert!(lock(&store.locks).len() <= MOST_LOCKS);
    assert!(Arc::ptr_eq(&held, &store.own(&screen("held"))));
}

/// The question before one is put back says when that lets others in.
#[test]
fn a_backup_says_that_it_lets_other_devices_connect() {
    let scratch = Scratch::new("lets-in");
    let (lets, not) = (
        r#"{ "format": 1, "network": { "others": true } }"#,
        r#"{ "format": 1 }"#,
    );
    scratch.put("state/settings.json", lets);
    let store = scratch.open();
    store.back_up().expect("a backup");
    scratch.put("state/settings.json", not);
    let (all, now) = store.backups().expect("listed");
    let others = |inside: &super::inside::Inside| inside.counts.others;
    assert!(all[0].inside.as_ref().is_ok_and(others));
    assert!(now.is_some_and(|now| now.settings && !now.others));
}

/// Nothing of what was there is touched, and nothing half is left, whichever document it is.
#[test]
fn a_full_disk_leaves_what_was_there_and_is_said() {
    let scratch = Scratch::new("full");
    let store = scratch.open();
    let desk = screen("desk");
    let first = store.write(&desk, &a_screen("Before"), &MadeFrom::Nothing);
    let first = first.expect("written").version;
    let files = || {
        let mut all = Vec::new();
        let mut folders = vec![scratch.0.clone()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).expect("read").flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    all.push((path.clone(), fs::read(path).ok()));
                }
            }
        }
        all.sort();
        all
    };
    let before = files();
    let from = MadeFrom::Version(first);
    disk::full::now(true);
    let old = store.write(&desk, &a_screen("After"), &from).map(drop);
    let new = store.write(&screen("new"), &a_screen("New"), &MadeFrom::Nothing);
    let own = store.write(&settings(), br#"{ "format": 1 }"#, &MadeFrom::Nothing);
    disk::full::now(false);
    for done in [old, new.map(drop), own.map(drop)] {
        assert!(matches!(done, Err(Refused::Full)), "{done:?}");
    }
    assert!(files() == before);
    store.write(&desk, &a_screen("After"), &from).expect("room");
    assert_eq!(title_of(&store, &desk), "After");
}

#[test]
fn what_is_aside_is_listed_with_or_without_a_reason() {
    let scratch = Scratch::new("reasons");
    scratch.put("state/alerts.json", "{ not");
    scratch.put("state/set-aside/20200101-000000/state/settings.json", "old");
    let aside = scratch.open().aside();
    let files: Vec<_> = aside.iter().map(|a| a.file.as_str()).collect();
    assert_eq!(files, ["state/alerts.json", "state"]);
    assert_eq!(aside[1].now, "state/set-aside/20200101-000000/state");
}

/// The names of the backups there are, the newest first.
fn names(store: &Store) -> Vec<String> {
    let (all, _) = store.backups().expect("listed");
    all.into_iter().map(|backup| backup.name).collect()
}

#[test]
fn only_backups_that_nobody_asked_for_go_and_never_the_one_that_is_kept() {
    let scratch = Scratch::new("order");
    let store = scratch.open();
    let put = |name: &str| scratch.put(&format!("backups/{name}.zip"), "a zip");
    // Made while the clock was years ahead.
    let automatic = |number: u32| format!("{number:06}-20990101-000000-update");
    let theirs = [
        "000001-20990101-000000-you",
        "000002-20990101-000000-file",
        "000003-20990101-000000",
    ];
    theirs.iter().for_each(|name| put(name));
    (4..=14).for_each(|number| put(&automatic(number)));
    scratch.put("backups/notes.zip", "not ours");
    let oldest = automatic(4);
    let made = store.make_backup(Why::Restore, Some(&oldest), || {});
    let made = made.expect("a backup").name;
    assert!(made.starts_with("000015-") && made.ends_with("-restore"));
    let all = names(&store);
    assert_eq!(all[0], made);
    assert!(all.contains(&oldest) && !all.contains(&automatic(5)));
    assert_eq!(all.len(), 3 + 1 + 9 + 1);
    let yours = store.back_up().expect("a backup").name;
    assert_eq!(names(&store).len(), all.len() + 1);
    assert!(theirs.iter().all(|name| all.iter().any(|one| one == name)));
    assert_eq!(scratch.text("backups/notes.zip"), "not ours");
    // One that can't be read says so, and can be deleted like the others.
    let (listed, now) = store.backups().expect("listed");
    assert!(now.is_some() && listed[0].inside.is_ok() && listed[2].inside.is_err());
    for name in [&yours, &oldest] {
        store.delete_backup(name).expect("deleted");
    }
    let gone = store.delete_backup("../../state/settings");
    assert!(matches!(gone, Err(Refused::Missing)));
    assert_eq!(names(&store).len(), all.len() - 1);
}

#[test]
fn a_missed_time_is_made_up_once_and_only_scheduled_backups_go() {
    let scratch = Scratch::new("schedule");
    let set = |json: &str| scratch.put("state/settings.json", json);
    let theirs = [
        "000001-20260101-000000-you",
        "000002-20260101-000000-update",
        "000003-20260101-000000-file",
        "000004-20260101-000000",
    ];
    for name in theirs {
        scratch.put(&format!("backups/{name}.zip"), "a zip");
    }
    let store = scratch.open();
    let day = 86_400;
    let noon = clock::of_here("2026-12-23T12:00").expect("a time");
    let look = |store: &Store, at: u64| {
        store.keep_schedule(at, |_| "why".into());
        names(store).len() - theirs.len()
    };
    assert_eq!(look(&store, noon + 60), 0, "nobody asked for any");
    set(r#"{ "format": 1, "backups": { "every": "day", "keep": 3 } }"#);
    assert_eq!(look(&store, noon + 60), 0, "none for before it was chosen");
    assert_eq!(look(&store, noon + day - 3700), 0);
    assert_eq!(look(&store, noon + day), 1);
    assert_eq!(look(&store, noon + day + 30), 1);
    // Off for five days, and started again.
    let store = scratch.open();
    assert_eq!(look(&store, noon + 6 * day + 7200), 2);
    assert_eq!(look(&store, noon + 6 * day + 7230), 2);
    let first = names(&store)[1].clone();
    assert_eq!(look(&store, noon + 7 * day), 3);
    assert_eq!(look(&store, noon + 7 * day + 13 * 3600), 3);
    assert_eq!(look(&store, noon + 8 * day), 3);
    let all = names(&store);
    assert!(!all.contains(&first) && all[0].ends_with("-schedule"));
    assert!(theirs.iter().all(|name| all.iter().any(|one| one == name)));

    // One that fails says so, takes nothing away, and is tried again after a while.
    let folder = scratch.0.join("backups");
    fs::rename(&folder, scratch.0.join("moved")).expect("moved");
    scratch.put("backups", "in the way");
    store.keep_schedule(noon + 9 * day, |_| "why".into());
    let trouble = store.trouble().expect("it says so");
    assert!(trouble.say.contains("failed. why") && trouble.since == noon + 9 * day);
    fs::remove_file(&folder).expect("gone");
    fs::rename(scratch.0.join("moved"), &folder).expect("back");
    assert_eq!(names(&store), all);
    look(&store, noon + 9 * day + 30);
    assert_eq!(names(&store), all, "it waits");
    look(&store, noon + 9 * day + 3600);
    assert!(names(&store) != all && store.trouble().is_none());

    // The clock was years ahead for a moment.
    look(&store, noon + 9000 * day);
    let all = names(&store);
    look(&store, noon + 10 * day);
    assert_eq!(names(&store), all);
    look(&store, noon + 11 * day);
    assert_ne!(names(&store), all);

    // Every week only on Mondays, and none once it is off.
    set(r#"{ "format": 1, "backups": { "every": "week" } }"#);
    let monday = noon + 19 * day;
    assert_eq!(look(&store, monday - 6 * day), 3);
    assert_eq!(look(&store, monday - day), 3);
    assert_eq!(look(&store, monday), 4);
    set(r#"{ "format": 1 }"#);
    assert_eq!(look(&store, monday + 30 * day), 4);
    assert!(!scratch.0.join("state/backup-times.json").exists());
}

/// A store with four backups on a schedule, that is due again a day later and keeps three. With the moment when the last one was made.
fn on_schedule(scratch: &Scratch) -> (Store, u64) {
    let every = r#"{ "format": 1, "backups": { "every": "day", "keep": 3 } }"#;
    scratch.put("state/settings.json", every);
    for number in 1..=4 {
        let name = format!("backups/{number:06}-20260101-000000-schedule.zip");
        scratch.put(&name, "a zip");
    }
    let store = scratch.open();
    let noon = clock::of_here("2026-12-23T12:00").expect("a time");
    store.keep_schedule(noon, |_| String::new());
    assert_eq!(names(&store).len(), 4);
    (store, noon)
}

#[test]
fn a_scheduled_backup_that_lacks_something_deletes_none() {
    let day = 86_400;
    let look = |store: &Store, at: u64| {
        store.keep_schedule(at, |why| format!("{why:?}"));
        names(store).len()
    };
    let scratch = Scratch::new("schedule-lacks");
    let outside = Scratch::new("schedule-lacks-outside");
    let (store, noon) = on_schedule(&scratch);
    scratch.put("mine/Thumbs.db", "nobody's");
    fs::create_dir_all(scratch.0.join("mine/files")).expect("made");
    let linked = scratch.0.join("mine/files/pictures");
    link(&linked, &outside.0);
    assert_eq!(look(&store, noon + day), 5);
    let first = store.trouble().expect("it says so");
    assert!(
        first.say.contains("mine/files/pictures") && !first.say.contains("Thumbs"),
        "{}",
        first.say
    );
    fs::remove_dir(&linked).expect("unlinked");
    scratch.put("state/connections.json", "{ not");
    assert_eq!(look(&store, noon + 2 * day), 6);
    let second = store.trouble().expect("it says so");
    assert!(second.say.contains("unreadable: state/connections.json"));
    assert_eq!(second.since, first.since, "it goes on");
    fs::remove_file(scratch.0.join("state/connections.json")).expect("gone");
    // It is still said after a restart, once it is looked whether one is due.
    drop(store);
    let store = scratch.open();
    assert_eq!(look(&store, noon + 2 * day + 60), 6);
    let still = store.trouble().expect("it says so");
    assert!(still.say == second.say && still.since == second.since);
    // One that broke while the server runs, and a name that no zip here has.
    let named = format!("mine/files/{}.txt", "a".repeat(200));
    scratch.put(&named, "long");
    scratch.put("mine/screens/desk/screen.json", "{ not");
    assert_eq!(look(&store, noon + 3 * day), 7);
    let say = store.trouble().expect("it says so").say;
    assert!(
        say.contains("unreadable: mine/screens/desk/screen.json"),
        "{say}"
    );
    assert!(say.contains("not allowed: mine/files/aaa"), "{say}");
    fs::remove_file(scratch.0.join(&named)).expect("gone");
    fs::remove_dir_all(scratch.0.join("mine/screens/desk")).expect("gone");
    // A file this app doesn't know is no reason to keep them all.
    assert_eq!(look(&store, noon + 4 * day), 3);
    assert!(store.trouble().is_none());
}

#[test]
fn a_scheduled_backup_that_has_no_room_is_not_begun() {
    let scratch = Scratch::new("schedule-room");
    let (store, noon) = on_schedule(&scratch);
    let before = names(&store);
    lock(&store.schedule).free = |_| Ok(200 * 1024 * 1024);
    let day = 86_400;
    store.keep_schedule(noon + day, |why| format!("{why:?}"));
    let trouble = store.trouble().expect("it says so");
    assert!(
        trouble.say.contains("Not enough disk space"),
        "{}",
        trouble.say
    );
    assert_eq!(names(&store), before);
    // Another choice is another beginning.
    let weekly = r#"{ "format": 1, "backups": { "every": "week", "keep": 3 } }"#;
    scratch.put("state/settings.json", weekly);
    store.keep_schedule(noon + day + 30, |_| String::new());
    assert!(store.trouble().is_none());
}

#[test]
fn no_backup_brings_back_its_schedule() {
    let scratch = Scratch::new("schedule-restored");
    let store = scratch.open();
    let few = json!({ "every": "day", "keep": 3 });
    let many = json!({ "every": "week", "keep": 30 });
    let put = |backups: &Value| {
        let all = json!({ "format": 1, "debug": true, "backups": backups });
        scratch.put("state/settings.json", &all.to_string());
    };
    let now = || serde_json::from_str::<Value>(&scratch.text("state/settings.json")).expect("json");
    scratch.put("state/settings.json", r#"{ "format": 1 }"#);
    let without = store.back_up().expect("a backup").name;
    put(&few);
    let with = store.back_up().expect("a backup").name;
    put(&many);
    store.restore(&with, false).expect("restored");
    assert_eq!(now()["backups"], many);
    store.restore(&without, false).expect("restored");
    assert_eq!(now(), json!({ "format": 1, "backups": many }));
    scratch.put("state/settings.json", r#"{ "format": 1 }"#);
    store.restore(&with, false).expect("restored");
    assert_eq!(now(), json!({ "format": 1, "debug": true }));
}

/// A zip with these files, as somebody else could make it.
fn a_zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, bytes) in files {
        zip.start_file(*name, options).expect("begun");
        std::io::Write::write_all(&mut zip, bytes).expect("written");
    }
    zip.finish().expect("done").into_inner()
}

/// Bytes that no other place has, in blocks: what is cut off, doubled or swapped is seen.
fn block(of: u64) -> Vec<u8> {
    let words = (0..1 << 17).map(|at: u64| (of << 32 | at).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    words.flat_map(u64::to_le_bytes).collect()
}

/// A file of so many bytes, written or compared.
fn large(file: &Path, size: u64, is_new: bool) {
    use std::io::{Read, Write};
    let mut own = match is_new {
        true => fs::File::create(file).expect("made"),
        false => fs::File::open(file).expect("there"),
    };
    let mut left = size;
    for of in 0.. {
        let mut block = block(of);
        block.truncate(left.min(block.len() as u64) as usize);
        if block.is_empty() {
            break;
        }
        if is_new {
            own.write_all(&block).expect("written");
        } else {
            let mut there = vec![0; block.len()];
            own.read_exact(&mut there).expect("as long");
            assert!(there == block, "block {of} is another one");
        }
        left -= block.len() as u64;
    }
    assert_eq!(fs::metadata(file).expect("there").len(), size);
}

/// To the byte as much as there may be, made and put back, and one byte more, refused before anything is written.
///   cargo test -p sidegrid-server --lib -- --ignored the_largest_backup
#[test]
#[ignore = "it writes 12 GB into the temp folder and takes minutes"]
fn the_largest_backup_is_put_back_and_one_byte_more_is_refused() {
    let scratch = Scratch::new("largest");
    let store = scratch.open();
    scratch.put("mine/files/a.txt", "some text");
    let files = scratch.0.join("mine/files");
    let (first, second) = (files.join("first.mp4"), files.join("second.mp4"));
    let half = backup::LIMITS.bytes / 2;
    large(&first, half, true);
    let rest = backup::LIMITS.bytes - backup::most(&scratch.0).expect("counted");
    large(&second, rest, true);
    let made = store.back_up().expect("a backup").name;

    scratch.put("mine/files/b.txt", "1");
    let backups = || backup::all(&scratch.0).expect("a list").len();
    let before = backups();
    let more = store.back_up().map(|_| ());
    assert!(
        matches!(&more, Err(Refused::Failed(why)) if why.contains("4 GB")),
        "{more:?}"
    );
    assert_eq!(backups(), before);

    for file in [&first, &second, &files.join("b.txt")] {
        fs::remove_file(file).expect("gone");
    }
    store.restore(&made, false).expect("restored");
    large(&first, half, false);
    large(&second, rest, false);
    assert_eq!(scratch.text("mine/files/a.txt"), "some text");
}

const ABOUT: &[u8] = br#"{ "format": 1, "program": "2.0.0", "left": [], "packages": [] }"#;

#[test]
fn a_file_that_is_no_backup_leaves_nothing_here() {
    let scratch = Scratch::new("hostile");
    let store = scratch.open();
    let about = ("sidegrid-backup/backup.json", ABOUT);
    let large = vec![b' '; 17 * 1024 * 1024];
    let mut damaged = a_zip(&[about, ("sidegrid-backup/mine/files/a.txt", b"some text")]);
    let at = damaged.windows(9).position(|part| part == b"some text");
    // In the data of the file, or in its packed form.
    let at = at.unwrap_or_else(|| {
        let name = b"mine/files/a.txt";
        let found = damaged.windows(name.len()).position(|part| part == name);
        found.expect("its name") + name.len() + 1
    });
    damaged[at] ^= 0xff;
    let mut cut = a_zip(&[about]);
    cut.truncate(cut.len() - 5);
    let files = [
        a_zip(&[about, ("sidegrid-backup/../../out.txt", b"out")]),
        a_zip(&[
            about,
            ("sidegrid-backup/mine/files/../../../out.txt", b"out"),
        ]),
        a_zip(&[about, ("C:/out.txt", b"out")]),
        a_zip(&[about, ("sidegrid-backup/state/secrets.json", b"{}")]),
        a_zip(&[about, ("sidegrid-backup/state/remotes.json", b"{}")]),
        a_zip(&[about, ("sidegrid-backup/state/displays.json", &large)]),
        a_zip(&[("sidegrid-backup/backup.json", br#"{ "format": 2 }"#)]),
        a_zip(&[("sidegrid-backup/mine/files/a.txt", b"no word of itself")]),
        a_zip(&[("begun", b"")]),
        damaged,
        cut,
        b"not a zip".to_vec(),
        Vec::new(),
    ];
    for (number, file) in files.iter().enumerate() {
        let taken = store.take_in_backup(&file[..]);
        assert!(matches!(taken, Err(Refused::Unusable(_))), "{number}");
        let left = fs::read_dir(scratch.0.join("backups")).expect("the folder");
        assert_eq!(left.count(), 0, "{number}");
    }
    let above = scratch.0.parent().expect("a folder");
    assert!(!above.join("out.txt").exists() && !scratch.0.join("out.txt").exists());
}

#[test]
fn a_backup_from_a_file_allows_nothing_and_has_no_key() {
    let scratch = Scratch::new("brought");
    // With the mark that some editors put in front.
    let safe = "\u{feff}{ \"format\": 1, \"safety\": { \"scripts\": false }, \"network\": { \"port\": 4001 } }";
    scratch.put("state/settings.json", safe);
    let decks = |gone: &str, sum: char| {
        let nas = json!({
            "id": "home", "title": "Home", "for": "home-assistant", "address": "https://home.example",
            "certificate": format!("sha256:{}", sum.to_string().repeat(64)),
        });
        let deck = json!({ "id": "deck", "title": "Deck", "for": "deck", "fields": { "gone": [{ "name": gone, "at": 5 }] } });
        json!({ "format": 1, "connections": [nas, deck] })
    };
    scratch.put("state/connections.json", &decks("Mine", 'a').to_string());
    let here = json!({ "format": 1, "displays": [{ "id": "desk", "title": "Desk", "kind": "page", "answer": true, "panel": { "port": "here" }, "taken": { "monitor": "Example", "path": "here" } }] });
    scratch.put("state/displays.json", &here.to_string());
    let store = scratch.open();
    let settings = br#"{ "format": 1, "units": { "wind": "kn" }, "safety": { "agents": true, "stream": true },
        "network": { "others": true, "port": 4002, "pages": ["http://192.168.1.20"] }, "notices": { "apps": ["Mail"], "every": true }, "start": { "login": true }, "updates": { "packages": true }, "backups": { "every": "day", "keep": 1 } }"#;
    let theirs = |id: &str| json!({ "id": id, "title": id, "kind": "page", "press": true, "answer": true, "panel": { "port": "there" }, "taken": { "monitor": "Example", "path": "there" }, "key": format!("sha256:{}", "0".repeat(64)) });
    let window = |id: &str, path: Option<&str>| {
        let mut one = json!({ "id": id, "title": id, "kind": "window", "monitor": "Example 27" });
        if let Some(path) = path {
            one["path"] = path.into();
        }
        one
    };
    let displays = json!({ "format": 1, "displays": [theirs("desk"), theirs("wall"), window("named", None), window("known", Some("b"))] }).to_string();
    let mut connections = decks("Theirs", 'b');
    let secret: Value = serde_json::from_str(WITH_SECRETS).expect("JSON");
    let secret = secret["connections"].as_array().expect("a list").clone();
    connections["connections"]
        .as_array_mut()
        .expect("a list")
        .extend(secret.into_iter().chain([
        json!({ "id": "rp", "title": "RP", "for": "rust-panel", "address": "http://pc.example" }),
    ]));
    let top = "sidegrid-backup/state";
    let file = a_zip(&[
        ("sidegrid-backup/backup.json", ABOUT),
        (&format!("{top}/settings.json"), settings),
        (
            &format!("{top}/connections.json"),
            connections.to_string().as_bytes(),
        ),
        (&format!("{top}/displays.json"), displays.as_bytes()),
    ]);
    let name = store.take_in_backup(&file[..]).expect("taken in");
    assert!(name.ends_with("-file"));
    assert_eq!(scratch.text("state/settings.json"), safe, "only listed");
    store.restore(&name, true).expect("restored");
    let read = |file: &str| -> Value { serde_json::from_str(&scratch.text(file)).expect("JSON") };
    let now = read("state/settings.json");
    assert_eq!(now["units"]["wind"], "kn");
    assert_eq!(now["safety"], json!({ "scripts": false }));
    assert_eq!(now["network"], json!({ "port": 4001 }));
    assert!(
        ["notices", "start", "updates", "backups"]
            .iter()
            .all(|name| now.get(name).is_none())
    );
    assert!(!scratch.text("state/connections.json").contains("hunter"));
    // Where Rust Panel is belongs to the choice in "network", which comes from no file.
    assert!(
        !scratch
            .text("state/connections.json")
            .contains("rust-panel")
    );
    let now = read("state/connections.json");
    // The Stream Deck's app deletes what is said to be gone: only what was said here.
    let gone = &now["connections"][1]["fields"]["gone"];
    assert_eq!(gone, &json!([{ "name": "Mine", "at": 5 }]));
    // Accepted here, and not there.
    let accepted = now["connections"][0]["certificate"].as_str();
    assert_eq!(
        accepted,
        Some(format!("sha256:{}", "a".repeat(64)).as_str())
    );
    let own = json!([
        { "id": "desk", "title": "desk", "kind": "page", "answer": true, "panel": { "port": "here" }, "taken": { "monitor": "Example", "path": "here" } },
        { "id": "wall", "title": "wall", "kind": "page" },
        // By its name alone it could open here.
        { "id": "named", "title": "named", "kind": "page" },
        window("known", Some("b")),
    ]);
    assert_eq!(read("state/displays.json")["displays"], own);

    // Nor does one from elsewhere that is called like one made here allow anything, or one that was made here before.
    let backups = scratch.0.join("backups");
    let renamed = name.replace("-file", "-you");
    let zip = |name: &str| backups.join(format!("{name}.zip"));
    fs::copy(zip(&name), zip(&renamed)).expect("copied");
    store.restore(&renamed, true).expect("restored");
    let now = read("state/settings.json");
    assert_eq!(now["safety"], json!({ "scripts": false }));
    assert_eq!(now["network"]["port"], 4002, "the rest is as it was");
    let before = r#"{ "format": 1, "debug": true, "safety": { "commands": true } }"#;
    scratch.put("state/settings.json", before);
    let made = store.back_up().expect("a backup").name;
    scratch.put("state/settings.json", r#"{ "format": 1 }"#);
    store.restore(&made, true).expect("restored");
    let now = read("state/settings.json");
    assert_eq!(now, json!({ "format": 1, "debug": true }));

    // That every program may be read is held for each time, also when the backup is one of this PC.
    let notices = |notices: Value| json!({ "format": 1, "notices": notices }).to_string();
    let [every, some] = [
        json!({ "apps": ["Mail"], "every": true }),
        json!({ "apps": ["Chat"] }),
    ];
    scratch.put("state/settings.json", &notices(every));
    let with = store.back_up().expect("a backup").name;
    scratch.put("state/settings.json", &notices(some));
    let without = store.back_up().expect("a backup").name;
    store.restore(&with, false).expect("restored");
    let now = read("state/settings.json");
    assert_eq!(now["notices"], json!({ "apps": ["Mail"] }));
    scratch.put("state/settings.json", &notices(json!({ "every": true })));
    store.restore(&without, false).expect("restored");
    let now = read("state/settings.json");
    assert_eq!(now["notices"], json!({ "apps": ["Chat"], "every": true }));

    // One that was made here brings back which touchscreen it had.
    scratch.put("state/displays.json", &here.to_string());
    let made = store.back_up().expect("a backup").name;
    let mut without = here.clone();
    let desk = without["displays"][0].as_object_mut();
    desk.expect("a display").remove("panel");
    scratch.put("state/displays.json", &without.to_string());
    store.restore(&made, false).expect("restored");
    let now = read("state/displays.json");
    assert_eq!(now["displays"][0]["panel"], json!({ "port": "here" }));
}

#[test]
fn a_backup_is_put_back_whole_or_not_at_all() {
    use std::os::windows::fs::OpenOptionsExt;
    let scratch = Scratch::new("whole");
    let store = scratch.open();
    let write = |title: &str, from: &MadeFrom| {
        let saved = store.write(&screen("desk"), &a_screen(title), from);
        MadeFrom::Version(saved.expect("written").version)
    };
    let first = write("Before", &MadeFrom::Nothing);
    scratch.put("state/alerts.json", r#"{ "format": 1, "alerts": [] }"#);
    let made = store.back_up().expect("a backup").name;
    let second = write("After", &first);
    let after = r#"{ "format": 1, "alerts": [], "off": true }"#;
    scratch.put("state/alerts.json", after);
    let title = |store: &Store| {
        let read = store.read(&screen("desk")).expect("there");
        let read: Value = serde_json::from_slice(&read.json).expect("JSON");
        read["title"].as_str().expect("a title").to_string()
    };
    // It can be read, and neither written nor moved: the last of the places, when the others have changed already.
    let held = fs::File::options()
        .read(true)
        .share_mode(1)
        .open(scratch.0.join("state/alerts.json"))
        .expect("held");
    assert!(store.restore(&made, false).is_err());
    assert_eq!(
        (title(&store), scratch.text("state/alerts.json")),
        ("After".into(), after.into())
    );
    assert!(!scratch.0.join("restore").exists());
    assert!(
        store
            .read(&screen("desk"))
            .expect("there")
            .restored
            .is_none()
    );
    drop(held);
    store.restore(&made, false).expect("restored");
    assert_eq!(title(&store), "Before");
    assert!(!scratch.text("state/alerts.json").contains("off"));
    // A window that didn't hear of it can't write over it, whatever it goes by.
    for from in [&first, &second] {
        let late = store.write_knowing(&screen("desk"), &a_screen("Late"), from, Some(""));
        assert!(matches!(late, Err(Refused::Stale(_))));
    }
    // Nor after the server has started again.
    drop(store);
    let store = scratch.open();
    let late = store.write_knowing(&screen("desk"), &a_screen("Late"), &first, Some(""));
    assert!(matches!(late, Err(Refused::Stale(_))));
    let knows = store.read(&screen("desk")).expect("there").restored;
    let saved = store.write_knowing(&screen("desk"), &a_screen("New"), &first, knows.as_deref());
    assert!(saved.is_ok());
    // What was there is in a backup of its own.
    let before = names(&store).remove(0);
    assert!(before.ends_with("-restore"));
    store.restore(&before, false).expect("restored");
    assert_eq!(title(&store), "After");
}

#[test]
fn a_backup_says_what_it_leaves_out_before_it_is_put_back() {
    let scratch = Scratch::new("leaves-out");
    scratch.put("state/Connections.JSON", WITH_SECRETS);
    scratch.put("mine/notes.txt", "my own");
    let store = scratch.open();
    store
        .write(&screen("desk"), &a_screen("Desk"), &MadeFrom::Nothing)
        .expect("written");
    let made = store.back_up().expect("a backup");
    let Err(Refused::LeavesOut(left)) = store.restore(&made.name, false) else {
        panic!("it goes on")
    };
    assert_eq!(left, made.left);
    let said = left.join(" ");
    for part in [
        "mine/notes.txt",
        "connections[0].fields.phrase",
        "connections[0].address",
    ] {
        assert!(said.contains(part), "{said}");
    }
    assert_eq!(
        scratch.text("mine/notes.txt"),
        "my own",
        "nothing has changed"
    );

    let done = store.restore(&made.name, true).expect("restored");
    let old = |file: &str| scratch.text(&format!("{}/{file}", done.before));
    assert_eq!(old("mine/notes.txt"), "my own");
    assert_eq!(old("state/connections.json"), WITH_SECRETS);
    let now = scratch.text("state/connections.json");
    assert!(
        !now.contains("hunter") && now.contains("\"phrase\": \"\""),
        "{now}"
    );
    assert!(store.read(&screen("desk")).is_ok());
}

#[test]
fn a_restore_brings_back_what_was_and_another_version_makes_a_backup() {
    let scratch = Scratch::new("restore-all");
    let store = scratch.open();
    let desk = screen("desk");
    let version = store
        .write(&desk, &a_screen("Before"), &MadeFrom::Nothing)
        .expect("written")
        .version;
    let made = store.back_up().expect("a backup");
    store
        .delete(&desk, &MadeFrom::Version(version.clone()))
        .expect("thrown away");
    assert!(matches!(store.read(&desk), Err(Refused::Missing)));
    store.restore(&made.name, false).expect("restored");
    assert_eq!(store.read(&desk).expect("back").version, Some(version));
    assert_eq!(names(&store).len(), 2);
    drop(store);

    let store = Store::open(&scratch.0, "2");
    assert_eq!(names(&store).len(), 2);
    store.settle(|| {});
    let all = names(&store);
    assert!(all.len() == 3 && all[0].ends_with("-update"));
}

#[test]
fn an_update_leaves_one_backup_with_what_was_saved_last() {
    let scratch = Scratch::new("update");
    let store = scratch.open();
    let desk = screen("desk");
    let write = |title: &str, from: &MadeFrom| store.write(&desk, &a_screen(title), from);
    let first = write("Before", &MadeFrom::Nothing).expect("written");
    let made = store.back_up_before_update().expect("a backup").name;
    write("Saved while leaving", &MadeFrom::Version(first.version)).expect("written");
    drop(store);

    let store = Store::open(&scratch.0, "2");
    store.settle(|| {});
    let all = names(&store);
    assert!(all.len() == 1 && all[0] != made && all[0].ends_with("-update"));
    let now = store.read(&desk).expect("read").version.expect("a version");
    let from = MadeFrom::Version(now);
    store
        .write(&desk, &a_screen("After"), &from)
        .expect("written");
    store.restore(&all[0], false).expect("restored");
    assert_eq!(title_of(&store, &desk), "Saved while leaving");

    // It wasn't installed after all, and a later version has nothing to take away.
    let kept = store.back_up_before_update().expect("a backup").name;
    drop(store);
    drop(Store::open(&scratch.0, "2"));
    let store = Store::open(&scratch.0, "3");
    store.settle(|| {});
    assert!(names(&store).contains(&kept));
}

#[test]
fn an_update_keeps_the_whole_backup_when_the_new_one_lacks_something() {
    let scratch = Scratch::new("update-lacks");
    let store = scratch.open();
    let desk = screen("desk");
    store
        .write(&desk, &a_screen("Whole"), &MadeFrom::Nothing)
        .expect("written");
    let whole = store.back_up_before_update().expect("a backup").name;
    drop(store);
    // It is broken at each of many updates. A start puts it aside.
    for version in 2..15 {
        by_hand_is(&scratch, "{ not");
        let store = Store::open(&scratch.0, &version.to_string());
        store.settle(|| {});
        let all = names(&store);
        assert!(all.contains(&whole), "{version}: {all:?}");
    }
    // Once one is whole again the old ones go.
    by_hand(&scratch, "Mended");
    let store = Store::open(&scratch.0, "15");
    store.settle(|| {});
    let all = names(&store);
    assert!(all.len() == 10 && !all.contains(&whole), "{all:?}");
    store.restore(&all[0], false).expect("restored");
    assert_eq!(title_of(&store, &desk), "Mended");
}

/// Writes a screen by hand, as an editor does, past the store.
fn by_hand(scratch: &Scratch, title: &str) {
    by_hand_is(scratch, a_screen(title));
}

fn by_hand_is(scratch: &Scratch, json: impl AsRef<[u8]>) {
    let folder = scratch.0.join("mine/screens/desk");
    fs::create_dir_all(&folder).expect("made");
    fs::write(folder.join("screen.json"), json).expect("written");
}

#[test]
fn a_file_is_told_when_two_looks_agree() {
    let scratch = Scratch::new("looks");
    let store = scratch.open();
    store
        .write(&screen("desk"), &a_screen("One"), &MadeFrom::Nothing)
        .expect("written");
    let mut hears = store.hear();
    for title in ["Half", "The whole of it"] {
        by_hand(&scratch, title);
        store.look_for_changes();
        assert_eq!(hears.changed(), [], "{title}");
    }
    store.look_for_changes();
    assert_eq!(hears.changed().len(), 1);
}

#[test]
fn a_link_among_the_screens_stops_no_other_from_being_told() {
    let scratch = Scratch::new("linked");
    let outside = Scratch::new("linked-outside");
    outside.put(
        "theirs/screen.json",
        &String::from_utf8_lossy(&a_screen("Theirs")),
    );
    let store = scratch.open();
    store
        .write(&screen("desk"), &a_screen("One"), &MadeFrom::Nothing)
        .expect("written");
    link(
        &scratch.0.join("mine/screens/aside"),
        &outside.0.join("theirs"),
    );
    let mut hears = store.hear();
    // All of them were seen at the first look: none is new now.
    store.look_for_changes();
    store.look_for_changes();
    assert_eq!(hears.changed(), []);
    by_hand(&scratch, "Changed by hand");
    store.look_for_changes();
    store.look_for_changes();
    let told = hears.changed();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].0.id, "desk");
}

#[test]
fn a_script_is_written_only_over_the_one_it_was_made_from_and_that_stays() {
    let scratch = Scratch::new("script");
    let drawn = json!({ "format": 1, "title": "Drawn", "icon": "cpu", "script": "view.js", "reads": ["cpu.load"] });
    scratch.put("mine/widgets/drawn/widget.json", &drawn.to_string());
    scratch.put("mine/widgets/drawn/view.js", "first");
    let store = scratch.open();
    let widget = Doc::new(Kind::Widgets, Some("drawn")).expect("a document");
    let read = store.script(&widget).expect("read");
    assert_eq!(read.json, br#"{"text":"first"}"#);
    let from = MadeFrom::Version(read.version.expect("a version"));
    let write = |text: &str| {
        let json = json!({ "text": text }).to_string();
        store.write_script(&widget, json.as_bytes(), &from, Some(""))
    };
    let backup = store.back_up().expect("a backup").name;
    write("second").expect("written");
    assert!(matches!(write("third"), Err(Refused::Stale(Some(_)))));
    assert_eq!(scratch.text("mine/widgets/drawn/view.js"), "second");
    let kept = "state/replaced/widgets/drawn/script";
    let names = disk::names(&scratch.0, &scratch.0.join(kept)).expect("listed");
    assert_eq!(names.len(), 1);
    assert_eq!(scratch.text(&format!("{kept}/{}", names[0])), "first");
    // The same version again, and not for a window that didn't hear why.
    store.restore(&backup, false).expect("restored");
    assert!(matches!(write("late"), Err(Refused::Stale(Some(_)))));
    assert!(store.script(&widget).expect("read").restored.is_some());
}

/// Every document of the user's, as a version to come could save it.
const OF_LATER: [(&str, &str); 9] = [
    (
        "state/settings.json",
        r#""network":{"port":4100,"new":1},"safety":{"scripts":false},"new":1"#,
    ),
    (
        "state/displays.json",
        r#""displays":[{"id":"desk","title":"Desk","new":1}]"#,
    ),
    ("state/connections.json", r#""connections":[],"new":1"#),
    ("state/alerts.json", r#""alerts":[],"new":1"#),
    ("state/library.json", r#""files":[],"new":1"#),
    ("mine/screens/desk/screen.json", r#""title":"Desk","new":1"#),
    ("mine/widgets/own/widget.json", r#""title":"Own","new":1"#),
    ("mine/themes/own/theme.json", r#""title":"Own","new":1"#),
    ("mine/changes/mine/own.json", r#""new":1"#),
];

#[test]
fn what_a_later_version_saved_stays_where_it_is_and_is_never_written_over() {
    let scratch = Scratch::new("later");
    let of = |rest: &str| format!(r#"{{"format":1,"savedBy":"9999.1.0",{rest}}}"#);
    for (file, rest) in OF_LATER {
        scratch.put(file, &of(rest));
    }
    let store = scratch.open();
    let (now, _) = store.settings(Duration::ZERO);
    let network = now.network.and_then(|network| network.port);
    let scripts = now.safety.and_then(|safety| safety.scripts);
    assert_eq!(
        (network, scripts),
        (Some(4100), Some(false)),
        "what is known holds"
    );
    for (file, _) in OF_LATER {
        let doc = Doc::at(file).expect("a document");
        let Err(Refused::OfLater(why, version)) = store.read(&doc) else {
            panic!("{file} can be read");
        };
        let what = doc.kind.said();
        assert_eq!(
            why,
            format!(
                "Sidegrid 9999.1 saved {what} ({file}), and this version can't read that file. Update Sidegrid, or put back a backup from before the update."
            )
        );
        let over = doc
            .default()
            .unwrap_or_else(|| json!({ "format": 1 }))
            .to_string();
        for from in [MadeFrom::Version(version), MadeFrom::Nothing] {
            assert!(store.write(&doc, over.as_bytes(), &from).is_err(), "{file}");
        }
        assert!(store.amend(&doc, &|_| {}).is_err(), "{file}");
    }
    assert!(store.last_good_back().is_err());
    assert!(
        store
            .change_settings(&|doc| doc["start"] = json!({}))
            .is_err()
    );
    let told: Vec<_> = store
        .later()
        .into_iter()
        .map(|one| (one.file, one.by))
        .collect();
    for (file, rest) in OF_LATER {
        assert_eq!(scratch.text(file), of(rest));
        assert!(
            told.contains(&(file.into(), Some("9999.1".into()))),
            "{file}"
        );
    }
    assert!(store.aside().is_empty());
}

/// A page can have kept changes in its browser since before an update.
#[test]
fn what_is_saved_by_names_from_before_gets_those_of_now_and_is_told() {
    let scratch = Scratch::new("saved-old");
    let store = scratch.open();
    let mut doc: Value = serde_json::from_slice(&a_screen("Desk")).expect("JSON");
    let save = |doc: &Value, from: &MadeFrom| {
        let saved = store.write(&screen("desk"), doc.to_string().as_bytes(), from);
        saved.expect("saved")
    };
    let saved = save(&doc, &MadeFrom::Nothing);
    assert_eq!(saved.renamed, None);
    // The file has the new name by then, and what was kept puts the old one beside it.
    doc["island"] = json!({ "every": 5, "turn": 9 });
    let saved = save(&doc, &MadeFrom::Version(saved.version));
    let text = scratch.text("mine/screens/desk/screen.json");
    assert_eq!(saved.renamed.as_deref(), Some(text.as_bytes()));
    assert_eq!(saved.version, disk::version(text.as_bytes()));
    let now: Value = serde_json::from_str(&text).expect("JSON");
    assert_eq!(now["island"], json!({ "every": 9 }));
}

#[test]
fn what_is_saved_says_which_version_did_and_what_a_later_one_saved_can_be_used() {
    let scratch = Scratch::new("saved-by");
    let mut doc: Value = serde_json::from_slice(&a_screen("Desk")).expect("JSON");
    doc["savedBy"] = json!("9999.1.0");
    scratch.put("mine/screens/desk/screen.json", &doc.to_string());
    let store = scratch.open();
    let read = store.read(&screen("desk")).expect("it can be used");
    assert!(store.later().is_empty());
    let from = MadeFrom::Version(read.version.expect("there is one"));
    let saved = store.write(&screen("desk"), &read.json, &from);
    let text = scratch.text("mine/screens/desk/screen.json");
    assert_eq!(
        saved.expect("saved").version,
        disk::version(text.as_bytes())
    );
    let by = |file: &str| {
        let doc: Value = serde_json::from_str(&scratch.text(file)).expect("JSON");
        doc["savedBy"].as_str().map(str::to_string)
    };
    let own = Some(sidegrid_formats::VERSION.to_string());
    assert_eq!(by("mine/screens/desk/screen.json"), own);
    let draft = br#"{"doc":{"title":""}}"#;
    store.keep_draft(&screen("desk"), draft).expect("kept");
    assert_eq!(by("drafts/screens/desk.json"), own);

    // Unsaved work is nowhere else, so a later version's isn't written over, whichever part of it says whose it is.
    for later in [
        r#"{"doc":{"title":""},"savedBy":"9999.1.0"}"#,
        r#"{"doc":{"savedBy":"9999.1.0"}}"#,
    ] {
        scratch.put("drafts/screens/desk.json", later);
        let Err(Refused::OfLater(why, _)) = store.keep_draft(&screen("desk"), draft) else {
            panic!("it is written over");
        };
        assert!(
            why.starts_with(
                "Sidegrid 9999.1 saved work that isn't finished (drafts/screens/desk.json), "
            ),
            "{why}"
        );
        assert_eq!(scratch.text("drafts/screens/desk.json"), later);
    }
}
