//! Made-up folders in a temp folder: the preview's, and 1.x's, in whose folder the new one has its place.
use super::copy::{Step, Why, come};
use super::*;
use crate::folder;
use crate::{clock, store};
use serde_json::{Value, json};
use sidegrid_build::{Build, PREVIEW};
use sidegrid_formats::VERSION;
use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::os::windows::fs::OpenOptionsExt;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::time::Duration;

const REAL: Build = Build {
    folder: "dev.themely.sidegrid",
    ..PREVIEW
};
const PORT: u16 = 3932;

type All = BTreeMap<String, Vec<u8>>;

/// Every file and folder from here down, with what is in it.
fn all(root: &Path) -> All {
    fn look(root: &Path, folder: &Path, found: &mut All) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = path.strip_prefix(root).expect("in it").to_string_lossy();
            found.insert(name.replace('\\', "/"), fs::read(&path).unwrap_or_default());
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                look(root, &path, found);
            }
        }
    }
    let mut found = All::new();
    look(root, root, &mut found);
    found
}

struct World {
    local: PathBuf,
    from: PathBuf,
    to: PathBuf,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.local);
    }
}

impl World {
    fn new(name: &str) -> Self {
        let name = format!("sidegrid-came-{name}-{}", std::process::id());
        let local = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&local);
        let world = Self {
            from: folder::of(&PREVIEW, &local),
            to: folder::of(&REAL, &local),
            local,
        };
        let large = vec![7; 600 * 1024];
        let of_1x: [(&str, &[u8]); 3] = [
            ("Dashboard/dashboard.json", b"{ \"mine\": 1 }"),
            ("EBWebView/Default/Cookies", b"1.x"),
            ("agent-hook.key", b"key"),
        ];
        for (name, bytes) in of_1x {
            write(&world.local.join(REAL.folder).join(name), bytes);
        }
        let desk = screen("Desk");
        let of_preview: [(&str, &[u8]); 16] = [
            (SCREEN, desk.as_bytes()),
            ("mine/files/film.mp4", &large),
            ("state/settings.json", b"{ \"format\": 1, \"start\": { \"login\": true } }"),
            ("state/displays.json", b"{ \"format\": 1, \"displays\": [] }"),
            ("state/ports.json", b"{ \"format\": 1, \"port\": 3932, \"left\": [] }"),
            ("state/agents.json", b"{ \"on\": true, \"limits\": true, \"codex\": \"C:/made-up/codex.exe\", \"files\": { \"claude\": { \"made\": true, \"empty\": {} } } }"),
            ("state/agents.key", b"sealed"),
            ("state/run.json", b"{ \"port\": 3932 }"),
            ("state/.settings.json.12-3.new", b"half"),
            ("packages/acme.nas/sidegrid.json", b"{}"),
            ("drafts/screens/desk.json", b"{ not yet"),
            ("backups/000001-20261222-180001-you.zip", b"zip"),
            ("agents-before/claude-1.json", b"{ \"key\": \"private\" }"),
            ("logs/server.log", b"lines"),
            ("cache/webview/EBWebView/Default/Local Storage/leveldb/1.log", b"laid out"),
            ("cache/webview/EBWebView/Default/Cache/1", b"much"),
        ];
        for (name, bytes) in of_preview {
            write(&world.from.join(name), bytes);
        }
        fs::create_dir_all(world.from.join("mine/themes")).expect("made");
        world
    }

    /// All of it but what is the new one's.
    fn others(&self) -> All {
        let own = format!("{}/v2", REAL.folder);
        let mut all = all(&self.local);
        all.retain(|name, _| !name.starts_with(&own));
        all
    }

    fn come(&self, hears: &mut dyn FnMut(Step) -> io::Result<()>) -> Result<(), Why> {
        come(&self.from, &self.to, PORT, |_| None, hears)
    }

    fn json(&self, name: &str) -> Value {
        serde_json::from_slice(&fs::read(self.to.join(name)).expect(name)).expect("JSON")
    }

    /// As a save leaves it that was ended between its two moves: the old one has gone to its place, and the new one is still beside it.
    fn cut_off(&self, file: &str, name: &str, kept: &str, new: &str) {
        let place = self.from.join(file);
        let old = fs::read(&place).expect("the old one");
        fs::remove_file(&place).expect("it has gone");
        let title = place.file_name().expect("a name").to_string_lossy();
        let half = format!(".{title}.77-1.new");
        write(&place.with_file_name(&half), new.as_bytes());
        let (stamp, version) = (clock::stamp(clock::now()), disk::version(&old));
        let gone = format!("000001-{stamp}.{}.json", &version[..8]);
        write(
            &self.from.join("state/replaced").join(kept).join(&gone),
            &old,
        );
        let mark = json!({ "new": half, "old": gone, "from": version }).to_string();
        let marks = self.from.join("state/replacing");
        write(&marks.join(format!("{name}.json")), mark.as_bytes());
    }
}

const SCREEN: &str = "mine/screens/desk/screen.json";

fn screen(title: &str) -> String {
    json!({
        "format": 1, "title": title, "size": { "width": 800, "height": 480 },
        "grid": { "columns": 4, "rows": 2 }, "theme": "sidegrid/classic",
        "pages": [{ "id": "one", "title": "One", "icon": "home", "cards": [] }]
    })
    .to_string()
}

fn write(file: &Path, bytes: &[u8]) {
    fs::create_dir_all(file.parent().expect("a folder")).expect("made");
    fs::write(file, bytes).expect("written");
}

const WELL: fn(Step) -> io::Result<()> = |_| Ok(());

/// Everything is there, and fits.
fn is_whole(world: &World) {
    let (had, has) = (all(&world.from), all(&world.to));
    let others = [
        "state/settings.json",
        "state/agents.json",
        "state/run.json",
        "state/agents.key",
        "state/.settings.json.12-3.new",
    ];
    for (name, bytes) in &had {
        let is_left = ["cache", "logs"].iter().any(|one| name.starts_with(one));
        if !is_left && !others.contains(&name.as_str()) {
            assert_eq!(has.get(name), Some(bytes), "{name}");
        }
    }
    for gone in [
        "state/run.json",
        "state/agents.key",
        "state/.settings.json.12-3.new",
        "logs",
    ] {
        assert!(!has.contains_key(gone), "{gone}");
    }
    let studio = "cache/webview/EBWebView/Default/Local Storage/leveldb/1.log";
    assert_eq!(has.get(studio), had.get(studio));
    assert!(!has.contains_key("cache/webview/EBWebView/Default/Cache"));

    let settings = json!({ "format": 1, "savedBy": VERSION, "start": { "login": true }, "network": { "port": PORT } });
    assert_eq!(world.json("state/settings.json"), settings);
    let good = world.json("state/last-good/settings.json");
    assert_eq!(good["network"]["port"], PORT);
    let agents = world.json("state/agents.json");
    assert_eq!(
        (&agents["on"], &agents["limits"]),
        (&json!(false), &json!(false))
    );
    assert_eq!(agents.get("codex"), None, "nobody has let it start here");
    assert_eq!(
        agents["files"]["claude"]["made"], true,
        "how the file was before"
    );
    let came = Came::read(&world.to).expect("it says so");
    assert!(came.from == world.from && !came.settled && !came.seen);
    assert!(!folder::coming(&world.to).exists());
}

#[test]
fn the_power_goes_after_each_step_and_nothing_is_lost() {
    let mut steps = 0;
    let world = World::new("count");
    world
        .come(&mut |_| {
            steps += 1;
            Ok(())
        })
        .expect("it comes");
    is_whole(&world);
    drop(world);
    assert!(steps > 20, "{steps}");

    let world = World::new("cut");
    let others = world.others();
    let within = world.to.parent().expect("a folder").to_path_buf();
    for cut in 1..=steps {
        let mut left = cut;
        // Nothing that would tidy up runs after it, as with the power.
        let ended = catch_unwind(AssertUnwindSafe(|| {
            world.come(&mut |_| {
                left -= 1;
                if left == 0 {
                    resume_unwind(Box::new("the power goes"));
                }
                Ok(())
            })
        }));
        assert!(ended.is_err(), "{cut}");
        assert!(world.others() == others, "{cut}: somebody else's");
        if cut < steps {
            assert!(!world.to.exists(), "{cut}: a part of it is there");
        } else {
            is_whole(&world);
        }
        world.come(&mut { WELL }).expect("the next start");
        is_whole(&world);
        assert!(world.others() == others, "{cut}: somebody else's");
        fs::remove_dir_all(&world.to).expect("for the next one");
        assert_eq!(fs::read_dir(&within).expect("1.x's").count(), 3);
    }
}

#[test]
fn it_comes_once_and_what_was_changed_since_stays() {
    let world = World::new("once");
    world.come(&mut { WELL }).expect("it comes");
    write(&world.to.join("mine/screens/desk/screen.json"), b"changed");
    write(&world.from.join("mine/screens/more/screen.json"), b"later");
    // Somebody ended another one halfway before that.
    write(&folder::coming(&world.to).join("mine/a.txt"), b"half");
    let before = all(&world.to);
    let never = &mut |_| panic!("nothing is done");
    world.come(never).expect("the second start");
    assert!(all(&world.to) == before && !folder::coming(&world.to).exists());
}

#[test]
fn what_goes_wrong_changes_nothing_and_is_said() {
    let world = World::new("wrong");
    let before = all(&world.local);
    let same = |what: &str| assert!(all(&world.local) == before, "{what}");

    // The disk is full, sooner or later.
    for at in [1, 4, 20] {
        let mut left = at;
        let full = world.come(&mut |_| {
            left -= 1;
            if left == 0 {
                Err(ErrorKind::StorageFull.into())
            } else {
                Ok(())
            }
        });
        assert!(full.is_err(), "{at}");
        same("full");
    }
    let no_room = come(&world.from, &world.to, PORT, |_| Some(1000), &mut { WELL });
    assert!(matches!(no_room, Err(Why::Full(Some(less))) if less > 500_000));
    same("no room");

    // Somebody ends it, also when all of it is copied.
    let ends = |step: Step| {
        if step == Step::Whole {
            Err(ErrorKind::Interrupted.into())
        } else {
            Ok(())
        }
    };
    assert!(matches!(world.come(&mut { ends }), Err(Why::Ended)));
    same("ended");

    // Another program holds one of them for itself.
    let film = world.from.join("mine/files/film.mp4");
    let held = fs::File::options().read(true).share_mode(0).open(&film);
    let held = held.expect("opened");
    let busy = world.come(&mut { WELL });
    assert!(matches!(busy, Err(Why::Cannot(file, _)) if file == film));
    drop(held);
    same("held");

    // What the disk gives back is something else.
    let half = folder::coming(&world.to).join("mine/files/film.mp4");
    let differs = world.come(&mut |step| match step {
        Step::Read(..) if half.exists() => fs::write(&half, b"rot"),
        _ => Ok(()),
    });
    assert!(matches!(differs, Err(Why::Differs(file)) if file == half));
    same("rot");
    world.come(&mut { WELL }).expect("the next try");
    is_whole(&world);
}

#[test]
fn the_displays_find_the_server_whatever_the_settings_are_like() {
    let good = r#"{ "format": 1, "start": { "login": true }, "network": { "port": 5000 } }"#;
    let ports = r#"{ "format": 1, "port": 5000, "left": [] }"#;
    let marked = "\u{feff}{ \"format\": 1, \"start\": { \"login\": true } }";
    // What the file has, which version of the program had the folder, and the port then.
    let same = env!("CARGO_PKG_VERSION");
    for (at, (settings, program, port)) in [
        (good, same, 5000),
        // As some editors write it.
        (marked, same, PORT),
        (marked, "1.9.0", PORT),
        // Nobody can read it, and the preview was at a port of its own until then.
        ("{ damaged", same, 5000),
        ("{ damaged", "1.9.0", 5000),
    ]
    .into_iter()
    .enumerate()
    {
        let world = World::new(&format!("settings-{at}"));
        let put = |name: &str, text: &str| write(&world.from.join(name), text.as_bytes());
        put("state/settings.json", settings);
        put("state/last-good/settings.json", good);
        put("state/ports.json", ports);
        let program = json!({ "version": program }).to_string();
        put("state/program.json", &program);
        fs::remove_file(world.from.join("state/agents.json")).expect("gone");
        world.come(&mut { WELL }).expect("it comes");
        let (now, is_held) = store::settings(&world.to, Duration::ZERO);
        let now = (now.network.and_then(|n| n.port), now.start);
        let login = now.1.and_then(|start| start.login);
        assert_eq!(
            (now.0, login, is_held),
            (Some(i64::from(port)), Some(true), false),
            "{at}"
        );
        let kept = world.json("state/last-good/settings.json");
        assert_eq!(kept["network"]["port"], port, "{at}");
        assert!(!world.to.join("state/agents.json").exists());
        let aside = world.to.join("state/set-aside").exists();
        assert_eq!(
            aside,
            settings == "{ damaged",
            "{at}: nothing is thrown away"
        );
    }
}

/// The preview's server was ended while it saved: neither the screen nor the settings have a file then.
#[test]
fn what_was_being_saved_is_there_too() {
    for program in [env!("CARGO_PKG_VERSION"), "1.9.0"] {
        let world = World::new(&format!("saved-{program}"));
        let version = json!({ "version": program }).to_string();
        write(&world.from.join("state/program.json"), version.as_bytes());
        let own = r#"{ "format": 1, "start": { "login": true }, "network": { "port": 5000 } }"#;
        write(&world.from.join("state/settings.json"), own.as_bytes());
        let (before, new) = (screen("Desk"), screen("New"));
        world.cut_off(SCREEN, "screens+desk", "screens/desk", &new);
        let settings = r#"{ "format": 1 }"#;
        world.cut_off("state/settings.json", "settings", "settings", settings);
        let others = world.others();
        world.come(&mut { WELL }).expect("it comes");
        assert!(world.others() == others, "the preview's is as it was");
        let now = fs::read(world.to.join(SCREEN)).expect("the screen");
        assert_eq!(now, before.as_bytes());
        let settings = world.json("state/settings.json");
        assert_eq!(settings["network"]["port"], 5000);
        assert_eq!(settings["start"]["login"], true);
        assert!(!store::is_cut_off(&world.to));
    }
}

#[test]
fn a_copy_that_misses_a_document_never_counts() {
    let world = World::new("misses");
    world.cut_off(SCREEN, "screens+desk", "screens/desk", &screen("New"));
    let before = all(&world.local);
    let half = folder::coming(&world.to).join("mine/screens/desk/.screen.json.77-1.new");
    // All of it is read back, and then the one is gone that the screen comes back by.
    let misses = world.come(&mut |step| match step {
        Step::Read(had, all) if had == all && half.exists() => fs::remove_file(&half),
        _ => Ok(()),
    });
    assert!(matches!(misses, Err(Why::Differs(file)) if file.ends_with(SCREEN)));
    assert!(all(&world.local) == before);
}

#[test]
fn a_backup_that_was_being_put_back_comes_whole_or_the_copy_waits() {
    let world = World::new("restore");
    let unpacked = world.from.join("restore/new/sidegrid-backup");
    let new = screen("From the backup");
    write(&unpacked.join(SCREEN), new.as_bytes());
    write(&unpacked.join("state/settings.json"), br#"{ "format": 1 }"#);
    let begun = world.from.join("restore/begun");
    write(&begun, b"nobody can say what");
    let before = all(&world.local);
    let waits = world.come(&mut { WELL });
    assert!(matches!(waits, Err(Why::CutOff)));
    assert!(all(&world.local) == before);

    let aside = format!(
        "state/set-aside/{}-before-restore",
        clock::stamp(clock::now())
    );
    let mark = json!({ "before": aside, "new": ["mine", "state/settings.json"] });
    write(&begun, mark.to_string().as_bytes());
    world.come(&mut { WELL }).expect("it comes");
    let now = fs::read(world.to.join(SCREEN)).expect("the screen");
    assert_eq!(now, new.as_bytes());
    let old = fs::read(world.to.join(&aside).join(SCREEN)).expect("kept");
    assert_eq!(old, screen("Desk").as_bytes());
    let settings = world.json("state/settings.json");
    assert_eq!(
        settings,
        json!({ "format": 1, "savedBy": VERSION, "network": { "port": PORT } })
    );
}
