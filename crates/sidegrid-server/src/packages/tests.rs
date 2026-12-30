//! What must never go wrong with a package: half of one, one that nobody said yes to, or another one lost by it.
mod alerts;
mod given;
mod held;
mod kept;
mod needed;
mod others;
mod sent_names;
mod whole;

use super::offer::setup;
use super::swap::{MARKS, Mark, Marks, new_old, write_marks};
use super::*;
use sha2::{Digest, Sha256};
use sidegrid_formats::installed::INSTALLED;
use sidegrid_formats::signed::{MARKET, Market, SIGNED};
use sidegrid_formats::{Kind, Known, create, digest, packed, unpack_in};
use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const ID: &str = "acme.dial";
const MORE: &str = "calendar.next";

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("sidegrid-pkg-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("made");
        Self(root)
    }

    fn data(&self) -> PathBuf {
        self.0.join("data")
    }

    fn open(&self) -> Arc<Packages> {
        Packages::open(Arc::new(Store::open(&self.data(), "1")))
    }

    /// The file of a package with one widget that shows this value.
    fn file(&self, id: &str, version: &str, value: &str) -> Vec<u8> {
        let folder = self.0.join("made").join(id);
        if !folder.exists() {
            fs::create_dir_all(self.0.join("made")).expect("made");
            create(Kind::Widget, id, &self.0.join("made")).expect("a package");
        }
        let (_, name) = id.split_once('.').expect("a name");
        let widget = folder.join(format!("widgets/{name}/widget.json"));
        let mut doc = parsed(&widget);
        doc["settings"][0]["default"] = value.into();
        fs::write(&widget, doc.to_string()).expect("written");
        let mut doc = parsed(&folder.join("sidegrid.json"));
        doc["version"] = version.into();
        fs::write(folder.join("sidegrid.json"), doc.to_string()).expect("written");
        packed(&folder, &setup()).expect("packed")
    }

    fn list(&self) -> List {
        list::read(&self.data()).expect("a list")
    }

    /// What is installed by the list and by the folder, and whether they are of one version.
    fn version(&self) -> Option<String> {
        let list = self.list();
        let folder = self.data().join(PACKAGES).join(ID);
        assert_eq!(list.packages.contains_key(ID), folder.exists());
        let own = list.packages.get(ID)?;
        assert_eq!(
            parsed(&folder.join("sidegrid.json"))["version"],
            own.version
        );
        assert_eq!(digest(&folder), Ok(own.folder.clone()));
        Some(own.version.clone())
    }

    /// Waits until nothing lies beside the packages.
    fn is_cleared(&self) {
        let began = Instant::now();
        let left = || {
            // Before the first package there is no folder.
            let names = fs::read_dir(self.data().join(PACKAGES)).into_iter();
            let names = names.flatten().flatten().map(|e| e.file_name());
            names
                .filter(|n| n != ID && n != ".sidegrid")
                .collect::<Vec<_>>()
        };
        while !left().is_empty() {
            assert!(began.elapsed() < Duration::from_secs(20), "{:?}", left());
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn parsed(file: &Path) -> Value {
    serde_json::from_slice(&fs::read(file).expect("read")).expect("JSON")
}

/// What Themely would have said of a file. Its signature is looked at before a package is.
fn said(file: &str) -> Value {
    json!({ "statement": { "sourceHash": file, "packageId": ID, "version": "2.0.0" }, "minisign": "" })
}

/// One with a plugin is chosen as a folder: nobody signed it.
fn offered(packages: &Packages, bytes: &[u8]) -> Value {
    let told = match packages.offer(bytes) {
        Err(Not::Unsigned { .. }) => packages.look_at(bytes, Came::Folder),
        told => told,
    };
    told.expect("a package")
}

fn install(packages: &Packages, bytes: &[u8]) -> Value {
    let told = offered(packages, bytes);
    let name = told["offer"].as_str().expect("a name");
    packages.install(name, true, None).expect("installed");
    told
}

#[test]
fn a_stop_at_any_moment_leaves_the_old_one_or_the_new_one() {
    // The first one, a newer one, one that the kept things go for, and none in the place of one.
    for (what, old, new) in [
        ("first", None, Some("2.0.0")),
        ("newer", Some("1.0.0"), Some("2.0.0")),
        ("other", Some("1.0.0"), Some("2.0.0")),
        ("gone", Some("1.0.0"), None),
    ] {
        for stop in 0..=4 {
            let scratch = Scratch::new(&format!("stop-{what}"));
            let packages = scratch.open();
            if let Some(old) = old {
                install(&packages, &scratch.file(ID, old, "cpu.load"));
            }
            scratch.is_cleared();
            let root = scratch.data();
            let folder = root.join(PACKAGES).join(ID);
            let mut list = scratch.list();
            if let Some(own) = list.packages.get(ID) {
                vouched::keep(&root, ID, Some(&said(&own.file))).expect("kept");
            }
            let offer = new.map(|new| {
                let file = scratch.file(ID, new, "cpu.load");
                let here = Here::now(&packages.store).expect("a list");
                let looked = offer::look(&packages.store, &here, &file, Came::File);
                looked.expect("one").0
            });
            let kept = swap::data(&root, ID);
            fs::create_dir_all(&kept).expect("made");
            let mark = Mark {
                old: old.map(|_| new_old()),
                data: (new.is_none() || what == "other").then(new_old),
                new: offer.as_ref().and_then(|o| o.change.new.clone()),
                word: offer
                    .as_ref()
                    .and_then(|o| Some(said(&o.change.new.as_ref()?.file))),
                connections: false,
            };
            let (is_leaving, new_record) = (mark.data.is_some(), mark.new.clone());
            let marks = Marks::from([(ID.to_string(), mark)]);
            write_marks(&root, &marks).expect("begun");
            let mark = &marks[ID];
            for (from, to) in [(&folder, &mark.old), (&kept, &mark.data)] {
                if let Some(to) = to.as_ref().filter(|_| stop > 0) {
                    fs::rename(from, root.join(PACKAGES).join(to)).expect("moved");
                }
            }
            if let Some(offer) = offer.filter(|_| stop > 1) {
                assert!(offer.package.move_to(&folder).is_ok());
            }
            if stop > 2 {
                match &new_record {
                    Some(new) => _ = list.packages.insert(ID.into(), new.clone()),
                    None => _ = list.packages.remove(ID),
                }
                list::write(&root, &list).expect("written");
            }
            // As it is when the start after that is cut off too.
            if stop == 4 {
                swap::go_on(&packages.store, PATIENCE);
                write_marks(&root, &marks).expect("begun");
            }
            let left = root.join("packages/sidegrid-unpack-1-2-3");
            fs::create_dir_all(left.join(ID)).expect("made");
            fs::write(left.join(".lock"), "").expect("written");
            drop(packages);

            scratch.open();
            let want = if stop > 2 { new } else { old };
            assert_eq!(scratch.version().as_deref(), want, "{what} at {stop}");
            assert_eq!(kept.exists(), !is_leaving || stop <= 2);
            assert!(!root.join(MARKS).exists());
            // Themely's word is always the one for what is there.
            let own = scratch.list().packages.get(ID).cloned();
            let word = own.map(|own| vouched::word(&root, ID, &own).is_some());
            assert_eq!(word, want.map(|_| true), "{what} at {stop}");
            assert_eq!(
                root.join(SIGNED).join(format!("{ID}.json")).exists(),
                want.is_some()
            );
            scratch.is_cleared();
        }
    }
}

#[test]
fn one_that_is_held_stays_and_a_display_never_sees_none() {
    let scratch = Scratch::new("held");
    let packages = scratch.open();
    install(&packages, &scratch.file(ID, "1.0.0", "cpu.load"));
    let told = packages.offer(&scratch.file(ID, "2.0.0", "cpu.load"));
    let told = told.expect("a package");
    assert_eq!(told["ask"], "no", "it may do nothing more");
    let name = told["offer"].as_str().expect("a name");

    let file = scratch.data().join("packages/acme.dial/README.md");
    let mut open = fs::File::options();
    let held = open.read(true).share_mode(1).open(file).expect("held");
    let busy = packages.install(name, false, None);
    assert!(
        matches!(&busy, Err(Not::Held(say)) if say.contains("Dial")),
        "{busy:?}"
    );
    assert_eq!(scratch.version().as_deref(), Some("1.0.0"));
    drop(held);
    packages.install(name, false, None).expect("now it is free");
    assert_eq!(scratch.version().as_deref(), Some("2.0.0"));

    let done = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            while !done.load(std::sync::atomic::Ordering::Relaxed) {
                let known = packages.store.within(Known::installed);
                assert!(known.len() == 1 && known[0].widgets.contains_key("dial"));
            }
        });
        for n in 3..13 {
            install(
                &packages,
                &scratch.file(ID, &format!("{n}.0.0"), "cpu.load"),
            );
        }
        done.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    scratch.is_cleared();
}

#[test]
fn what_goes_in_is_what_the_user_said_yes_to() {
    let scratch = Scratch::new("yes");
    let packages = scratch.open();
    let first = scratch.file(ID, "1.0.0", "cpu.load");
    let name = |told: &Value| told["offer"].as_str().expect("a name").to_string();
    let (one, two) = (
        packages.offer(&first).expect("one"),
        packages.offer(&first).expect("two"),
    );
    assert!(matches!(
        packages.install(&name(&one), false, None),
        Err(Not::Ask)
    ));
    packages
        .install(&name(&one), true, None)
        .expect("installed");
    let late = packages.install(&name(&two), true, None);
    assert!(matches!(late, Err(Not::Files(Refused::Stale(_)))));

    // The yes was to 1.0.0 as it was. This one shows more, and one by somebody else is a first one.
    let more = packages
        .offer(&scratch.file(ID, "2.0.0", MORE))
        .expect("one");
    assert_eq!(
        (&more["ask"], more["asks"].as_array().map(Vec::len)),
        (&"yes".into(), Some(1))
    );
    let older = packages.offer(&scratch.file(ID, "0.9.0", "cpu.load"));
    let older = older.expect("one");
    assert_eq!(
        (&older["ask"], &older["before"]["older"]),
        (&"yes".into(), &true.into())
    );
    let own = scratch.0.join("made").join(ID).join("sidegrid.json");
    let mut doc = parsed(&own);
    doc["author"] = "Somebody else".into();
    fs::write(&own, doc.to_string()).expect("written");
    let other = packages.offer(&scratch.file(ID, "3.0.0", "cpu.load"));
    assert_eq!(other.expect("one")["ask"], "yes");

    // Changed while the user thinks.
    let folders = fs::read_dir(scratch.data().join(PACKAGES)).expect("listed");
    for folder in folders.flatten().map(|e| e.path().join(ID)) {
        if folder.is_dir() {
            fs::write(folder.join("README.md"), "another").expect("written");
        }
    }
    let changed = packages.install(&name(&more), true, None);
    assert!(matches!(changed, Err(Not::Say(_))));
    assert_eq!(scratch.version().as_deref(), Some("1.0.0"));
}

#[test]
fn a_list_that_is_wrong_or_of_another_pc_gives_nothing_a_yes() {
    let scratch = Scratch::new("lists");
    let root = scratch.data();
    let packages = scratch.open();
    install(&packages, &scratch.file(ID, "1.0.0", MORE));
    let backup = packages.store.back_up().expect("a backup").name;
    let state = |packages: &Packages, id: &str| {
        let told = packages.told().expect("told");
        let all = told["packages"].as_array().cloned().unwrap_or_default();
        let own = all.into_iter().find(|p| p["id"] == id);
        own.map(|p| p["state"].as_str().unwrap_or_default().to_string())
    };

    // A package that is broken by hand is said, and stops nothing.
    install(&packages, &scratch.file("acme.other", "1.0.0", "cpu.load"));
    fs::write(
        root.join("packages/acme.other/widgets/other/widget.json"),
        "{",
    )
    .expect("broken");
    let packages = scratch.open();
    let used: Vec<_> = Known::installed(&root).into_iter().map(|k| k.id).collect();
    assert_eq!(used, [ID], "one that was changed isn't used");
    let began = Instant::now();
    while state(&packages, "acme.other").as_deref() != Some("changed") {
        assert!(began.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(state(&packages, ID).as_deref(), Some("ok"));

    fs::write(root.join(INSTALLED), "{").expect("broken");
    let packages = scratch.open();
    assert_eq!(state(&packages, ID).as_deref(), Some("unknown"));
    assert!(Known::installed(&root).is_empty());
    assert_eq!(packages.store.notes().len(), 1);
    install(&packages, &scratch.file(ID, "1.0.0", MORE));
    let aside = packages.store.aside();
    assert!(aside.iter().any(|a| a.file == "packages/acme.dial"));

    // The backup knows it, and this PC has it no more.
    packages.remove(ID, false).expect("removed");
    assert_eq!(state(&packages, ID), None);
    let restored = packages.store.restore(&backup, true).expect("put back");
    packages.expect(&restored.packages, &restored.sent);
    assert_eq!(state(&packages, ID).as_deref(), Some("missing"));
    // Whatever lies there since: nobody said yes to it.
    let made = scratch.0.join("made").join(ID);
    fs::rename(&made, root.join(PACKAGES).join(ID)).expect("moved");
    assert_eq!(state(&packages, ID).as_deref(), Some("missing"));
    assert!(Known::installed(&root).iter().all(|k| k.id != ID));
    assert_eq!(installed::state(&root, ID), installed::Use::Missing);
    let again = packages.offer(&scratch.file(ID, "1.0.0", MORE));
    let again = again.expect("a package");
    assert_eq!((&again["ask"], again.get("before")), (&"yes".into(), None));
}

#[test]
fn what_themely_took_back_is_off_after_a_start_and_another_file_is_not() {
    let scratch = Scratch::new("off");
    let packages = scratch.open();
    install(&packages, &scratch.file(ID, "1.0.0", "cpu.load"));
    let root = scratch.data();
    let mut market = Market::default();
    let off = Off {
        file: scratch.list().packages[ID].file.clone(),
        state: State::Pulled,
        why: "It was broken".into(),
    };
    market.off.insert(ID.into(), off);
    fs::write(
        root.join(MARKET),
        serde_json::to_vec(&market).expect("JSON"),
    )
    .expect("written");
    let packages = scratch.open();
    let told = packages.told().expect("told");
    let own = &told["packages"][0];
    assert_eq!(own["state"], "pulled");
    assert!(
        own["say"]
            .as_str()
            .is_some_and(|say| say.contains("It was broken"))
    );
    assert!(Known::installed(&root).is_empty());
    install(&packages, &scratch.file(ID, "1.0.1", "cpu.load"));
    assert_eq!(installed::state(&root, ID), installed::Use::Yes);
}

/// This file as it comes from Themely.
fn signed(scratch: &Scratch, (id, version): (&str, &str), bytes: Vec<u8>) -> Signed {
    let file = disk::hex(&Sha256::digest(&bytes));
    let unpacked = unpack_in(&bytes, &scratch.0.join("made")).expect("a package");
    Signed {
        id: id.into(),
        version: version.into(),
        publisher: "acme".into(),
        folder: unpacked.digest().into(),
        word: json!({ "statement": { "sourceHash": file, "packageId": id, "version": version } }),
        bytes,
    }
}

#[test]
fn what_themely_signed_is_what_goes_in() {
    let scratch = Scratch::new("signed");
    let packages = scratch.open();
    let root = scratch.data();
    let signed = |id: &str, version: &str, value: &str| {
        signed(&scratch, (id, version), scratch.file(id, version, value))
    };
    let good = signed(ID, "1.0.0", "cpu.load");
    let other = |change: &dyn Fn(&mut Signed)| {
        let mut own = signed(ID, "1.0.0", "cpu.load");
        change(&mut own);
        own
    };
    for wrong in [
        other(&|own| own.folder = "0".repeat(64)),
        other(&|own| own.version = "1.0.1".into()),
        other(&|own| own.id = "acme.other".into()),
    ] {
        let told = packages.offer_signed(&[wrong]);
        assert!(matches!(told, Err(Not::Say(_))), "{told:?}");
    }
    scratch.is_cleared();
    let install = |own: Signed| {
        let told = packages.offer_signed(&[own]).expect("a package");
        let name = told["offer"].as_str().expect("a name").to_string();
        packages.install(&name, true, None).expect("installed");
        told
    };
    assert_eq!(install(good)["signed"], true);
    let word = || vouched::word(&root, ID, &scratch.list().packages[ID]);
    assert!(word().is_some());
    // It goes along in a backup, and is back with the package on a PC that doesn't have that.
    let backup = packages.store.back_up().expect("a backup").name;
    assert_eq!(install(signed(ID, "1.1.0", "cpu.load"))["ask"], "no");

    // The next one is nobody's word: it is asked about in full, and what was said of the one before goes.
    let told = packages
        .offer(&scratch.file(ID, "1.2.0", "cpu.load"))
        .expect("a package");
    assert_eq!(
        (&told["ask"], &told["signed"]),
        (&"yes".into(), &false.into())
    );
    let name = told["offer"].as_str().expect("a name");
    packages.install(name, true, None).expect("installed");
    assert!(word().is_none());

    packages.remove(ID, false).expect("removed");
    let restored = packages.store.restore(&backup, true).expect("put back");
    packages.expect(&restored.packages, &restored.sent);
    let kept = parsed(&root.join(SIGNED).join(format!("{ID}.json")));
    assert_eq!(kept["statement"]["version"], "1.0.0");
    assert!(word().is_none(), "nothing is installed");
}
