//! What helps when Sidegrid doesn't start: one setting is changed, the last good ones come back, or everything begins anew. The app does it
//! while no server has the folder. Beginning anew is a route of the server too.
use super::backup::{self, Instead, Why};
use super::{
    Doc, Kind, LAST_GOOD, MadeFrom, Refused, Saved, Store, aside, disk, replaced, restore,
    settings, sites,
};
use crate::clock;
use crate::packages::sent;
use serde_json::Value;
use std::path::Path;
use std::sync::PoisonError;
use std::sync::atomic::Ordering;
use std::time::UNIX_EPOCH;

const FILE: &str = "state/settings.json";

/// Settings that can't be read, or that were put aside for that.
pub struct Lost {
    pub why: String,
    /// Where they are, from the data folder down.
    pub now: String,
    /// The last ones that could be used: where they are, and when they were written.
    pub good: Option<(&'static str, String)>,
}

/// None when they can be read, when there never were any, and while another program holds them.
pub fn lost_settings(root: &Path) -> Option<Lost> {
    let (why, now) = match disk::read(root, &root.join(FILE)).ok()? {
        Some(json) => (super::text::usable(&json, "Settings").err()?, FILE.into()),
        None => {
            let aside = aside::all(root).into_iter().find(|one| one.file == FILE)?;
            (aside.why, aside.now)
        }
    };
    let good = settings::last_good_json(root).and_then(|_| {
        let written = std::fs::metadata(root.join(LAST_GOOD)).and_then(|file| file.modified());
        let since = written.ok()?.duration_since(UNIX_EPOCH).ok()?;
        Some((LAST_GOOD, clock::iso(since.as_secs())))
    });
    Some(Lost { why, now, good })
}

/// What was there before everything began anew.
pub struct Before {
    /// Where all of it is for 30 days, from the data folder down.
    pub before: String,
    pub backup: String,
}

impl Store {
    /// Changes one thing in the settings, and leaves the rest as it is. Settings that can't be read are put aside, and it is the last good
    /// ones that are changed: they are what counts then, and would be written over otherwise.
    pub fn change_settings(&self, change: &dyn Fn(&mut Value)) -> Result<Saved, Refused> {
        let doc = Doc::new(Kind::Settings, None)?;
        let good = lost_settings(&self.root).and_then(|_| settings::last_good_json(&self.root));
        let Some(good) = good else {
            return self.amend(&doc, change);
        };
        let from = match self.read(&doc) {
            Err(Refused::Broken(_, version)) => MadeFrom::Version(version),
            Ok(read) if read.version.is_none() => MadeFrom::Nothing,
            // Somebody has put them right just now.
            Ok(_) => return self.amend(&doc, change),
            Err(why) => return Err(why),
        };
        let mut new = good.clone();
        change(&mut new);
        let _inside = self.enter_to_change()?;
        self.change(|| self.save(&doc, new.to_string().as_bytes(), &from, Some(&good)))
    }

    /// Takes away what a restore would bring back, and nothing else, after a backup of it. Without that backup nothing is done. What isn't
    /// in it is said first, and it only goes on with `accept`.
    pub fn begin_anew(&self, accept: bool) -> Result<Before, Refused> {
        let _one = self.my_turn();
        self.can_change()?;
        let old: Vec<_> = restore::old_settings(&self.root)
            .filter(|name| name != LAST_GOOD)
            .collect();
        let made = self.change(|| self.pack(Why::Reset, Some(self.instead(&old)), || {}))?;
        // Everything is as it was, so it is of no use.
        let undo = |_: &Refused| _ = backup::delete(&self.root, &made.name);
        // The keys stay where they are, and so does what Sidegrid doesn't know in `state/`.
        let goes = |left: &&String| restore::goes(left) || old.contains(left);
        let left: Vec<_> = made.left.iter().filter(goes).cloned().collect();
        if !accept && !left.is_empty() {
            let why = Refused::LeavesOut(left);
            undo(&why);
            return Err(why);
        }
        let _change = self.change_alone().inspect_err(undo)?;
        let _alone = self.gate.write().unwrap_or_else(PoisonError::into_inner);
        for doc in replaced::marked(&self.root) {
            replaced::recover(&self.root, &doc).inspect_err(undo)?;
        }
        sent::all_replaced(&self.root).inspect_err(undo)?;
        // It is a restore of nothing, so one that is cut off goes on at the next start. What is left of another one is not nothing.
        restore::forget(&self.root);
        if !disk::is_missing(&restore::new(&self.root, "")) {
            undo(&Refused::Busy);
            return Err(Refused::Busy);
        }
        let before = restore::swap(&self.root, true).map_err(|stopped| {
            self.halfway.store(stopped.halfway, Ordering::SeqCst);
            if stopped.halfway {
                return Refused::Halfway;
            }
            undo(&stopped.why);
            stopped.why
        })?;
        // The app can still have them open: then they go when it lets go of them.
        let _ = sites::finish(&self.root);
        // What isn't saved in an open window is offered, and doesn't come back by itself.
        self.note("restore", None);
        self.has_restored();
        Ok(Before {
            before,
            backup: made.name,
        })
    }

    /// The last good settings go into the backup in the place of those that can't be read. `old` are the ones that were put aside.
    fn instead(&self, old: &[String]) -> Instead {
        let lost = lost_settings(&self.root);
        let good = lost.as_ref().and_then(|_| {
            let good = settings::last_good_json(&self.root)?;
            Some(super::text::tidy(good.to_string().as_bytes()))
        });
        // Broken ones in their place are in it as they are when there are no others.
        let now = lost.map(|lost| lost.now).filter(|_| good.is_some());
        let mut lost = old.to_vec();
        lost.extend(now.filter(|now| !old.contains(now)));
        Instead { good, lost }
    }
}

#[cfg(test)]
mod tests {
    use super::super::SECRETS;
    use super::*;
    use std::fs::{self, File};
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let name = format!("sidegrid-rescue-{name}-{}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&root);
        root
    }

    fn put(root: &Path, file: &str, text: &str) {
        disk::write(root, &root.join(file), text.as_bytes()).expect("written");
    }

    fn json(root: &Path, file: &str) -> Value {
        let text = fs::read(root.join(file)).expect("there");
        serde_json::from_slice(&text).expect("JSON")
    }

    fn port(to: u16) -> impl Fn(&mut Value) {
        move |settings| settings["network"]["port"] = to.into()
    }

    const OWN: &str = r#"{ "format": 1, "debug": true, "screen": "mine/gone", "network": { "names": ["desk.lan"], "port": 5000 } }"#;

    #[test]
    fn one_setting_leaves_the_rest_and_a_broken_file_as_they_were() {
        let root = folder("one");
        put(&root, FILE, OWN);
        let store = Store::open(&root, "1");
        let mut want: Value = serde_json::from_str(OWN).expect("JSON");
        store.change_settings(&port(5001)).expect("changed");
        want["network"]["port"] = 5001.into();
        want["savedBy"] = sidegrid_formats::VERSION.into();
        assert_eq!(json(&root, FILE), want);
        assert!(lost_settings(&root).is_none());

        // What can't be used changes nothing.
        let wrong = store.change_settings(&|settings| settings["network"]["port"] = "x".into());
        assert!(wrong.is_err());
        assert_eq!(json(&root, FILE), want);

        // Broken while nothing runs, and put aside by a start before anybody changes it. One has a field nobody knows.
        for (i, broken) in ["{ not json", r#"{ "format": 1, "later": 2 }"#]
            .iter()
            .enumerate()
        {
            put(&root, FILE, broken);
            let store = Store::open(&root, "1");
            let lost = lost_settings(&root).expect("lost");
            assert_eq!(
                fs::read_to_string(root.join(&lost.now)).ok().as_deref(),
                Some(*broken)
            );
            assert!(lost.good.is_some());
            let to = 5002 + u16::try_from(i).expect("small");
            store.change_settings(&port(to)).expect("changed");
            want["network"]["port"] = to.into();
            assert_eq!(json(&root, FILE), want, "the last good ones go on");
            assert_eq!(
                fs::read_to_string(root.join(&lost.now)).ok().as_deref(),
                Some(*broken)
            );
        }
        // The same while they are still in their place.
        put(&root, FILE, "{ nor this");
        store.change_settings(&port(5009)).expect("changed");
        want["network"]["port"] = 5009.into();
        assert_eq!(json(&root, FILE), want);
        let kept = store.aside();
        let is_kept = |one: &aside::Aside| {
            fs::read_to_string(root.join(&one.now)).is_ok_and(|text| text == "{ nor this")
        };
        assert!(kept.iter().any(is_kept));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_reset_that_went_through_is_not_undone_by_the_next_one() {
        let root = folder("twice");
        let signed_in = "cache/sites/EBWebView/Cookies";
        put(&root, FILE, OWN);
        put(&root, signed_in, "who=me");
        let store = Store::open(&root, "1");
        let hold = |file: &str| {
            let mut open = File::options();
            open.read(true).share_mode(1).open(root.join(file))
        };
        let used = hold(signed_in).expect("as the app has it");
        store.begin_anew(true).expect("done");
        assert!(sites::is_marked(&root) && root.join(signed_in).is_file());
        put(&root, FILE, OWN);
        let last = hold("state/restored").expect("there");
        assert!(store.begin_anew(true).is_err());
        drop((last, used));
        assert!(sites::is_marked(&root));
        sites::finish(&root).expect("gone");
        assert!(!root.join(signed_in).exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn nothing_begins_anew_without_a_backup() {
        let root = folder("anew");
        const PICTURE: &str = "mine/files/a.txt";
        put(&root, FILE, OWN);
        put(&root, PICTURE, "mine");
        put(&root, SECRETS, "a key");
        put(&root, "packages/acme.nas/sidegrid.json", "{}");
        let store = Store::open(&root, "1");

        // A file that can't be read can't be in it.
        let mut open = File::options();
        let held = open.read(true).share_mode(0).open(root.join(PICTURE));
        assert!(store.begin_anew(true).is_err());
        drop(held);
        assert!(root.join(PICTURE).is_file() && root.join(FILE).is_file());
        // Nor is one that Sidegrid doesn't know: that is said first.
        put(&root, "mine/notes.txt", "of somebody");
        // This one stays, so nobody is asked about it.
        put(&root, "state/notes.txt", "of somebody");
        let Err(Refused::LeavesOut(left)) = store.begin_anew(false) else {
            panic!("it is said first")
        };
        assert_eq!(left, ["mine/notes.txt"]);
        assert!(root.join(PICTURE).is_file() && root.join(FILE).is_file());
        assert!(store.backups().expect("listed").0.is_empty());

        let signed_in = "cache/sites/EBWebView/Cookies";
        put(&root, signed_in, "who=me");
        let done = store.begin_anew(true).expect("done");
        assert!(!root.join(signed_in).exists(), "nobody stays signed in");
        assert!(!root.join("mine").exists() && !root.join(FILE).exists());
        assert!(!root.join(LAST_GOOD).exists() && lost_settings(&root).is_none());
        assert!(root.join(SECRETS).is_file());
        assert!(root.join("packages/acme.nas/sidegrid.json").is_file());
        assert!(done.backup.ends_with("-reset") && store.restored().is_some());
        let before = root.join(&done.before);
        assert!(before.join("mine/notes.txt").is_file() && root.join("state/notes.txt").is_file());
        let store = Store::open(&root, "1");
        store.restore(&done.backup, true).expect("back");
        assert_eq!(fs::read(root.join(PICTURE)).expect("there"), b"mine");
        assert_eq!(json(&root, FILE)["debug"], true);

        // Settings that broke: the last good ones are in the backup, and it says that the others aren't.
        put(&root, FILE, "{ broken");
        let store = Store::open(&root, "1");
        let broken = lost_settings(&root).expect("lost").now;
        let Err(Refused::LeavesOut(left)) = store.begin_anew(false) else {
            panic!("it is said first")
        };
        assert_eq!(left, [broken.as_str()]);
        // The last good ones can't go, so nothing does.
        let mut open = File::options();
        let held = open.read(true).share_mode(1).open(root.join(LAST_GOOD));
        put(&root, signed_in, "who=me");
        assert!(store.begin_anew(true).is_err());
        drop(held);
        assert!(!sites::is_marked(&root));
        sites::finish(&root).expect("nothing to do");
        assert!(root.join(signed_in).is_file(), "nothing was reset");
        // Nor when it is stopped by the very last step.
        let last = root.join("state/restored");
        let held = open.read(true).share_mode(1).open(last);
        assert!(store.begin_anew(true).is_err());
        drop(held);
        assert!(!sites::is_marked(&root) && root.join(signed_in).is_file());
        assert!(root.join(PICTURE).is_file() && root.join(&broken).is_file());
        assert!(root.join(LAST_GOOD).is_file());
        assert_eq!(
            aside::restored(&root).len(),
            2,
            "one a reset, one a restore"
        );
        let done = store.begin_anew(true).expect("done");
        assert!(!root.join(LAST_GOOD).exists() && lost_settings(&root).is_none());
        store.restore(&done.backup, true).expect("back");
        assert_eq!(json(&root, FILE)["debug"], true);

        // The PC goes off right after its mark: the next start takes the last good ones away too.
        let before = aside::before_restore(&root).expect("a folder");
        let before = aside::within(&root, &before);
        let mark = serde_json::json!({ "before": before, "new": [], "reset": true });
        put(&root, "restore/begun", &mark.to_string());
        put(&root, signed_in, "who=me");
        sites::mark(&root).expect("marked");
        assert!(!sites::is_marked(&root), "the reset can still be undone");
        assert!(sites::finish(&root).is_err() && root.join(signed_in).is_file());
        Store::open(&root, "1");
        assert!(!root.join(signed_in).exists());
        assert!(!root.join("mine/files").exists() && !root.join(FILE).exists());
        assert!(!root.join(LAST_GOOD).exists() && root.join(before).join(LAST_GOOD).is_file());
        let _ = fs::remove_dir_all(&root);
    }
}
