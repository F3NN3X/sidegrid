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
    scratch.put("mine/screens/desk/screen.json", "{ \"format\": 2 }");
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
    let made = store.make_backup(None, || {
        write("After", &MadeFrom::Version(first.version.clone())).expect("it doesn't wait");
    });
    let made = made.expect("a backup");
    assert!(made.left.is_empty(), "{:?}", made.left);
    assert_eq!(title_of(&store, &desk), "After");
    store.restore(&made.name, false).expect("restored");
    assert_eq!(title_of(&store, &desk), "Before");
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

#[test]
fn a_backup_is_ordered_by_when_it_was_made_and_never_the_one_that_goes() {
    let scratch = Scratch::new("order");
    let store = scratch.open();
    // Made while the clock was years ahead.
    for number in 1..=10 {
        scratch.put(&format!("backups/{number:06}-20990101-000000.zip"), "a zip");
    }
    scratch.put("backups/notes.zip", "not ours");
    let made = store.back_up().expect("a backup").name;
    assert!(made.starts_with("000011-"), "{made}");
    let all = store.backups().expect("listed");
    assert_eq!((all.len(), &all[0].0), (10, &made));
    assert!(!all.iter().any(|(name, _)| name.starts_with("000001-")));
    assert_eq!(scratch.text("backups/notes.zip"), "not ours");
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
    assert_eq!(store.backups().expect("listed").len(), 2);
    drop(store);

    let store = Store::open(&scratch.0, "2");
    assert_eq!(store.backups().expect("listed").len(), 2);
    store.settle(|| {});
    assert_eq!(store.backups().expect("listed").len(), 3);
    for _ in 0..9 {
        store.back_up().expect("a backup");
    }
    assert_eq!(store.backups().expect("listed").len(), 10);
}

/// Writes a screen by hand, as an editor does, past the store.
fn by_hand(scratch: &Scratch, title: &str) {
    let file = scratch.0.join("mine/screens/desk/screen.json");
    fs::write(file, a_screen(title)).expect("written");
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
