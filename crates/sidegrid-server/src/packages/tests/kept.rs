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
