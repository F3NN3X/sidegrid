//! Another program holds something, a link lies in the way, or the list breaks: nothing is lost, and nobody else's package waits.
use super::*;
use std::process::Command;

/// Opens a file as a program does that lets others only read it: neither it nor its folder can be moved.
pub(super) fn hold(file: &Path) -> fs::File {
    let mut open = fs::File::options();
    open.read(true).share_mode(1).open(file).expect("held")
}

fn is_held(done: Result<(), Not>, name: &str) -> bool {
    matches!(&done, Err(Not::Held(say)) if say.starts_with(name))
}

/// A folder with a file in it.
fn folder(path: &Path) -> PathBuf {
    fs::create_dir_all(path).expect("made");
    let file = path.join("a.txt");
    fs::write(&file, "a").expect("written");
    file
}

#[test]
fn a_list_that_cant_be_written_keeps_what_was_chosen() {
    let scratch = Scratch::new("list-held");
    let packages = scratch.open();
    install(&packages, &scratch.file(ID, "1.0.0", "cpu.load"));
    let told = packages.offer(&scratch.file(ID, "2.0.0", MORE));
    let told = told.expect("a package");
    let name = told["offer"].as_str().expect("a name");

    let held = hold(&scratch.data().join(INSTALLED));
    assert!(is_held(packages.install(name, true, None), "Dial"));
    assert_eq!(scratch.version().as_deref(), Some("1.0.0"));
    drop(held);
    packages
        .install(name, true, None)
        .expect("the next yes works");
    assert_eq!(scratch.version().as_deref(), Some("2.0.0"));
    scratch.is_cleared();
}

#[test]
fn one_that_is_held_stops_only_itself_and_is_not_removed_later() {
    let scratch = Scratch::new("stray");
    let (packages, root) = (scratch.open(), scratch.data());
    let stray = root.join("packages/acme.stray");
    let held = hold(&folder(&stray));
    let kept = folder(&swap::data(&root, "acme.stray"));
    assert!(is_held(packages.remove("acme.stray", true), "acme.stray"));
    assert!(!root.join(MARKS).exists());

    // Everybody else goes on, and at once.
    let began = Instant::now();
    install(&packages, &scratch.file(ID, "1.0.0", "cpu.load"));
    packages.remove(ID, false).expect("removed");
    assert!(began.elapsed() < Duration::from_secs(10));
    assert!(stray.exists() && kept.exists());

    // It was said that it stays, so it does.
    drop(held);
    packages.go_on();
    drop(packages);
    let packages = scratch.open();
    assert!(stray.exists() && kept.exists());
    packages.remove("acme.stray", true).expect("now it goes");
    assert!(!stray.exists() && !kept.exists());

    // One that can't even be put back waits alone, until it can.
    install(&packages, &scratch.file(ID, "1.0.0", "cpu.load"));
    let new = scratch.list().packages[ID].clone();
    let half = root.join("packages/acme.half");
    let held = hold(&folder(&half));
    let mark = Mark {
        old: None,
        data: None,
        new: Some(new),
        word: None,
        connections: false,
    };
    let marks = Marks::from([("acme.half".to_string(), mark)]);
    write_marks(&root, &marks).expect("begun");
    packages.go_on();
    assert!(root.join(MARKS).exists() && half.exists());
    install(&packages, &scratch.file(ID, "2.0.0", MORE));
    assert_eq!(scratch.version().as_deref(), Some("2.0.0"));
    assert!(root.join(MARKS).exists() && half.exists());
    drop(held);
    packages.go_on();
    assert!(!root.join(MARKS).exists() && !half.exists());
}

#[test]
fn a_list_that_breaks_while_running_counts_for_nothing_and_a_busy_one_goes_on() {
    let scratch = Scratch::new("list-broken");
    let (packages, root) = (scratch.open(), scratch.data());
    install(&packages, &scratch.file(ID, "1.0.0", "cpu.load"));
    // In somebody's folder there can be one that nobody installed.
    folder(&root.join("packages/acme.stray"));
    let used = || Known::installed(&root).len();
    assert_eq!(used(), 1);

    let list = root.join(INSTALLED);
    let held = fs::File::options().read(true).share_mode(0).open(&list);
    assert_eq!(used(), 1, "the last good one goes on");
    drop(held);
    fs::write(&list, "{").expect("broken");
    assert_eq!(used(), 0);
    let told = packages.told().expect("told");
    assert_eq!(told["packages"], json!([]));
    assert!(told["broken"].is_string());
    // Not by the way, when something else is installed.
    let other = packages.offer(&scratch.file("acme.other", "1.0.0", "cpu.load"));
    assert!(matches!(other, Err(Not::Files(Refused::Unusable(_)))));

    packages.start_over().expect("an empty one");
    let told = packages.told().expect("told");
    assert!(told["broken"].is_null() && told["packages"][0]["state"] == "unknown");
    assert!(root.join("packages/acme.dial/sidegrid.json").exists());
    assert_eq!(packages.store.notes().len(), 1);
    install(&packages, &scratch.file(ID, "1.0.0", "cpu.load"));
    assert!((used(), packages.store.notes().len()) == (1, 0));
}

#[test]
fn a_link_goes_and_what_it_leads_to_stays() {
    let scratch = Scratch::new("links");
    let (packages, root) = (scratch.open(), scratch.data());
    let outside = folder(&scratch.0.join("outside"));
    let link = |at: &Path| {
        fs::create_dir_all(at.parent().expect("a folder")).expect("made");
        let mut make = Command::new("cmd");
        // It takes a slash for a switch.
        let plain = |path: &Path| path.to_string_lossy().replace('/', "\\");
        make.args(["/c", "mklink", "/J", &plain(at)]);
        let made = make.arg(plain(&scratch.0.join("outside"))).output();
        let made = made.expect("ran");
        assert!(made.status.success(), "{made:?}");
    };
    let is_gone = |at: &Path| fs::symlink_metadata(at).is_err();
    let stray = root.join("packages/acme.linked");
    link(&stray);
    packages.remove("acme.linked", false).expect("removed");
    assert!(is_gone(&stray) && outside.exists());

    // In the place of one that is to come, and in the place of what its plugin kept.
    link(&root.join("packages/acme.dial"));
    install(&packages, &scratch.file(ID, "1.0.0", "cpu.load"));
    let kept = swap::data(&root, ID);
    link(&kept);
    packages.remove(ID, true).expect("removed");
    assert!(is_gone(&kept) && is_gone(&root.join("packages/acme.dial")) && outside.exists());
    scratch.is_cleared();
    assert!(outside.exists());

    // What it kept can't go, so neither goes, and that is what is said.
    install(&packages, &scratch.file(ID, "1.0.0", "cpu.load"));
    let held = hold(&folder(&kept));
    assert!(is_held(packages.remove(ID, true), "Dial"));
    assert!(kept.join("a.txt").exists());
    assert_eq!(scratch.version().as_deref(), Some("1.0.0"));
    drop(held);
    packages.remove(ID, true).expect("removed");
    assert!(is_gone(&kept));

    // A digest is of a folder, and never of where a link leads.
    link(&stray);
    assert!(digest(&stray).is_err_and(|why| why.link));
}

#[test]
fn what_is_connected_goes_after_the_package_and_not_before() {
    let scratch = Scratch::new("connected");
    let root = scratch.data();
    let start = || {
        let packages = scratch.open();
        let saved = Saved::new(Arc::clone(&packages.store));
        assert!(packages.saved.set(Arc::new(saved)).is_ok());
        packages.disconnect();
        packages
    };
    let packages = start();
    install(&packages, &scratch.file(ID, "1.0.0", "cpu.load"));
    let connections = root.join("state/connections.json");
    let one = json!({ "format": 1, "connections": [
        { "id": "home", "title": "Home", "for": format!("{ID}/box") },
        { "id": "obs", "title": "OBS", "for": "obs" },
    ] });
    fs::create_dir_all(root.join("state")).expect("made");
    fs::write(&connections, one.to_string()).expect("written");
    let is_there = || fs::read_to_string(&connections).is_ok_and(|text| text.contains("home"));

    // While a file of it is held it is tried again, and a stop then leaves both.
    let file = root.join("packages").join(ID).join("sidegrid.json");
    let held = hold(&file);
    std::thread::scope(|threads| {
        let removes = threads.spawn(|| packages.remove(ID, true));
        std::thread::sleep(Duration::from_millis(400));
        assert!(root.join(MARKS).exists() || !removes.is_finished());
        assert!(is_there());
        assert!(is_held(removes.join().expect("it ran"), "Dial"));
    });
    drop(held);
    drop(packages);
    let packages = start();
    assert!(is_there() && scratch.version().is_some());

    // Once the package is gone they go, also after a stop.
    let held = hold(&connections);
    packages.remove(ID, true).expect("removed");
    assert!(is_there() && root.join(MARKS).exists());
    assert_eq!(packages.store.notes().len(), 1);
    drop(packages);
    drop(held);
    let packages = start();
    assert!(!is_there() && !root.join(MARKS).exists());
    assert!(parsed(&connections)["connections"][0]["id"] == "obs");
    assert!(packages.store.notes().is_empty());
}
