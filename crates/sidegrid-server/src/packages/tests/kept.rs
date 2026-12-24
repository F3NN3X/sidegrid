//! What a plugin kept is here when its package isn't: the next one of that name gets it only when the user says so.
use super::*;

/// The package by this author.
fn by(scratch: &Scratch, author: &str, version: &str) -> Vec<u8> {
    scratch.file(ID, version, "cpu.load");
    let folder = scratch.0.join("made").join(ID);
    let mut doc = parsed(&folder.join("sidegrid.json"));
    doc["author"] = author.into();
    fs::write(folder.join("sidegrid.json"), doc.to_string()).expect("written");
    packed(&folder, &setup()).expect("packed")
}

#[test]
fn what_one_kept_is_no_gift_to_the_next_of_its_name() {
    let scratch = Scratch::new("kept");
    let packages = scratch.open();
    let kept = swap::data(&scratch.data(), ID);
    let keep = || {
        fs::create_dir_all(&kept).expect("made");
        fs::write(kept.join("notes.json"), "{}").expect("written");
    };
    let offered = |author: &str, version: &str| {
        let told = packages.offer(&by(&scratch, author, version));
        let told = told.expect("a package");
        (told["offer"].as_str().expect("a name").to_string(), told)
    };
    let from =
        |author: &str, delete: bool| json!({ "title": "Dial", "author": author, "delete": delete });
    let (name, told) = offered("Acme", "1.0.0");
    assert!(told.get("kept").is_none());
    packages.install(&name, true, None).expect("installed");
    keep();
    // A newer one of the same author goes on with it, whatever is said.
    let (name, told) = offered("Acme", "1.1.0");
    assert!(told.get("kept").is_none());
    packages
        .install(&name, true, Some(true))
        .expect("installed");
    assert!(kept.exists());

    // Taken away and put back by the same one: it is chosen before that it stays.
    packages.remove(ID, false).expect("removed");
    let (name, told) = offered("Acme", "1.1.0");
    assert_eq!(told["kept"], from("Acme", false));
    packages.install(&name, true, None).expect("installed");
    assert!(kept.exists() && scratch.list().kept.is_empty());

    // By somebody else it goes, unless the user keeps it. After a new start too.
    packages.remove(ID, false).expect("removed");
    drop(packages);
    let packages = scratch.open();
    let offered = |author: &str, version: &str| {
        let told = packages.offer(&by(&scratch, author, version));
        let told = told.expect("a package");
        (told["offer"].as_str().expect("a name").to_string(), told)
    };
    let (name, told) = offered("Somebody", "2.0.0");
    assert_eq!(told["kept"], from("Acme", true));
    // It can't go now, so nothing of it is done.
    let held = held::hold(&kept.join("notes.json"));
    assert!(matches!(
        packages.install(&name, true, None),
        Err(Not::Held(_))
    ));
    assert!(kept.join("notes.json").exists());
    assert_eq!(scratch.version(), None);
    drop(held);
    packages.install(&name, true, None).expect("installed");
    assert!(!kept.exists());

    // One that takes the place of another author's.
    keep();
    let (name, told) = offered("Acme", "3.0.0");
    assert_eq!(told["kept"], from("Somebody", true));
    packages
        .install(&name, true, Some(false))
        .expect("installed");
    assert!(kept.exists());

    // Whose it was is on no list any more.
    fs::write(scratch.data().join(INSTALLED), "{").expect("broken");
    packages.start_over().expect("an empty one");
    let (_, told) = offered("Acme", "3.0.0");
    let nobodys = json!({ "title": "", "author": "", "delete": true });
    assert_eq!(told["kept"], nobodys);
}

/// Its plugin noted nothing, so its connections and their keys are all there is of it.
#[test]
fn the_same_author_gets_back_what_was_only_connected() {
    let scratch = Scratch::new("kept-connected");
    let packages = scratch.open();
    let offered = |author: &str| {
        let told = packages.offer(&by(&scratch, author, "1.0.0"));
        told.expect("a package")
    };
    let install = |told: Value| {
        let name = told["offer"].as_str().expect("a name");
        packages
            .install(name, true, Some(false))
            .expect("installed");
    };
    install(offered("Acme"));
    let one = json!({ "format": 1, "connections": [{ "id": "home", "title": "Home", "for": format!("{ID}/box") }] });
    fs::create_dir_all(scratch.data().join("state")).expect("made");
    fs::write(
        scratch.data().join("state/connections.json"),
        one.to_string(),
    )
    .expect("written");
    packages.remove(ID, false).expect("removed");
    let acmes = |delete: bool| json!({ "title": "Dial", "author": "Acme", "delete": delete });
    assert_eq!(offered("Acme")["kept"], acmes(false));
    assert_eq!(offered("Somebody")["kept"], acmes(true));

    // Anybody can say that they are Acme: what a signed one kept is only for the next signed one.
    let themelys = || {
        let own = signed(&scratch, (ID, "1.0.0"), by(&scratch, "Acme", "1.0.0"));
        packages.offer_signed(&[own]).expect("a package")
    };
    install(themelys());
    packages.remove(ID, false).expect("removed");
    assert_eq!(offered("Acme")["kept"], acmes(true));
    assert_eq!(themelys()["kept"], acmes(false));
    // A list from before says nothing of that.
    let list = scratch.data().join(INSTALLED);
    let mut old = parsed(&list);
    let own = old["kept"][ID].as_object_mut().expect("what was kept");
    assert_eq!(own.remove("signed"), Some(true.into()));
    fs::write(&list, old.to_string()).expect("written");
    assert_eq!(offered("Acme")["kept"], acmes(true));
}

/// It takes the place of the signed one that is still installed.
#[test]
fn an_unsigned_one_over_a_signed_one_asks_what_happens_to_what_is_kept() {
    let scratch = Scratch::new("kept-over");
    let packages = scratch.open();
    let kept = swap::data(&scratch.data(), ID);
    let install = |packages: &Packages, told: &Value| {
        let name = told["offer"].as_str().expect("a name");
        packages.install(name, true, None).expect("installed");
    };
    let own = signed(&scratch, (ID, "1.0.0"), by(&scratch, "Acme", "1.0.0"));
    install(
        &packages,
        &packages.offer_signed(&[own]).expect("a package"),
    );
    fs::create_dir_all(&kept).expect("made");

    // The same one as the user changed it, which is seen after a new start, goes on with what it has.
    let manifest = scratch.data().join(PACKAGES).join(ID).join("sidegrid.json");
    drop(packages);
    let mut doc = parsed(&manifest);
    doc["about"] = "Mine now.".into();
    fs::write(&manifest, doc.to_string()).expect("written");
    let packages = scratch.open();
    let told = packages.offer_changed(ID).expect("a package");
    assert!(told.get("kept").is_none(), "{told}");
    install(&packages, &told);
    assert!(kept.exists());

    let own = signed(&scratch, (ID, "1.1.0"), by(&scratch, "Acme", "1.1.0"));
    install(
        &packages,
        &packages.offer_signed(&[own]).expect("a package"),
    );
    assert!(kept.exists());
    let unsigned = |version: &str| {
        let told = packages.offer(&by(&scratch, "Acme", version));
        told.expect("a package")
    };
    let told = unsigned("1.2.0");
    let acmes = json!({ "title": "Dial", "author": "Acme", "delete": true });
    assert_eq!(told["kept"], acmes);
    install(&packages, &told);
    assert!(!kept.exists());
    // From here on nobody signed either of them.
    fs::create_dir_all(&kept).expect("made");
    let told = unsigned("1.3.0");
    assert!(told.get("kept").is_none());
    install(&packages, &told);
    assert!(kept.exists());
}

/// The question was asked before there was anything to keep, so it never said whose that is.
#[test]
fn an_older_question_gives_nobody_what_was_kept_since() {
    let scratch = Scratch::new("kept-since");
    let packages = scratch.open();
    let offered = |author: &str| {
        let told = packages.offer(&by(&scratch, author, "1.0.0"));
        let told = told.expect("a package");
        assert!(told.get("kept").is_none());
        told["offer"].as_str().expect("a name").to_string()
    };
    let old = [offered("Somebody"), offered("Somebody")];
    packages
        .install(&offered("Acme"), true, None)
        .expect("installed");
    packages.remove(ID, false).expect("removed");
    let is_stale = |done: Result<(), Not>| matches!(done, Err(Not::Files(Refused::Stale(None))));
    // What is connected to it, and what its plugin noted.
    let connections = scratch.data().join("state/connections.json");
    let one = json!({ "format": 1, "connections": [{ "id": "home", "title": "Home", "for": format!("{ID}/box") }] });
    fs::create_dir_all(scratch.data().join("state")).expect("made");
    fs::write(&connections, one.to_string()).expect("written");
    assert!(is_stale(packages.install(&old[0], true, None)));
    fs::remove_file(&connections).expect("gone");
    let kept = swap::data(&scratch.data(), ID);
    fs::create_dir_all(&kept).expect("made");
    assert!(is_stale(packages.install(&old[1], true, None)));
    assert_eq!(scratch.version(), None);

    // While nobody can say what there is, nobody else's goes in.
    fs::remove_dir(&kept).expect("gone");
    let new = offered("Somebody");
    fs::write(&connections, one.to_string()).expect("written");
    let mut open = fs::File::options();
    let held = open.read(true).share_mode(0).open(&connections);
    let done = packages.install(&new, true, None);
    assert!(matches!(done, Err(Not::Held(_))), "{done:?}");
    drop(held.expect("held"));
    assert_eq!(scratch.version(), None);
}
