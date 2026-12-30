//! What a helper that a script has taken over can reach, by having it try. Where it can be had, the same try is made where it
//! should work, so that a try that is broken does not look like a protection that holds.
#![cfg(windows)]
use crate::common;

use common::{PROGRAM, helper};
use serde_json::{Value, json};
use sidegrid_scripts::{Helper, Limits, Script, probe, remove_container};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;

fn started(helper: &Helper) -> Script {
    Script::load("export const a = 1;", Limits::default(), helper).expect("it starts")
}

fn tries(script: &mut Script, what: Value) -> Value {
    script.probe(&what).expect("the helper answers")
}

/// A folder of this test's own in the temporary folder, removed after. Only the user and Windows may read it, as in the user's own
/// folder and where an app is installed for one user.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("sidegrid scripts {name} {}", std::process::id()));
        std::fs::create_dir_all(&path).expect("a folder");
        let scratch = Self(path);
        let user = Command::new("whoami").output().expect("whoami runs").stdout;
        let changed = Command::new("icacls")
            .arg(&scratch.0)
            .args(["/inheritance:r", "/grant:r"])
            .arg(format!(
                "{}:(OI)(CI)F",
                String::from_utf8_lossy(&user).trim()
            ))
            .arg("*S-1-5-18:(OI)(CI)F")
            .output()
            .expect("icacls runs");
        assert!(changed.status.success(), "{changed:?}");
        scratch
    }

    fn file(&self, name: &str) -> PathBuf {
        let file = self.0.join(name);
        std::fs::write(&file, "mine").expect("a file only the user may read");
        file
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn not_the_users_files_nor_another_helper_nor_the_host() {
    let folder = Scratch::new("mine");
    let file = folder.file("mine.txt");
    let package = helper("files", &[]);
    let (mut script, mut other) = (started(&package), started(&package));
    let other_is = tries(&mut other, json!({}));
    let id = |v: &Value| u32::try_from(v.as_u64().expect("a number")).expect("an id");
    let threads = other_is["threads"].as_array().expect("its threads").clone();
    // This process may open the other helper and both of its threads, so they are there to be opened.
    assert!(!probe::rights_to_process(id(&other_is["process"])).is_empty());
    assert!(
        threads
            .iter()
            .all(|t| !probe::rights_to_thread(id(t)).is_empty())
    );
    let found = tries(
        &mut script,
        json!({
            "path": file, "threads": threads,
            "processes": [other_is["process"], std::process::id()],
        }),
    );
    for reached in ["read", "write", "folderWrite"] {
        assert_eq!(found[reached], false, "{reached}: {found}");
    }
    assert_eq!(found["opened"], json!([]), "{found}");
    // Its working folder is its own, and goes with it.
    let folders = [&found, &other_is].map(|f| f["folder"].as_str().expect("a folder"));
    assert_ne!(folders[0], folders[1]);
    assert!(folders.iter().all(|f| Path::new(f).is_dir()));
    drop((script, other));
    assert!(folders.iter().all(|f| !Path::new(f).exists()));
}

/// The second helper has one right more than any real one. Sockets do not even start without it, and with it Windows itself has to
/// refuse them. It also reads the registry, which shows that the first one's try at that is a real one.
#[test]
fn not_the_network_nor_the_registry() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let address = listener.local_addr().expect("its address");
    assert!(TcpStream::connect(address).is_ok());
    let keys = [
        "Software",
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer",
        "Environment",
        "Control Panel\\Desktop",
    ];
    assert!(keys.iter().all(|key| probe::reads_key(key)));
    let mut real = started(&helper("registry", &[]));
    let found = tries(&mut real, json!({ "keys": keys }));
    assert_eq!(found["keys"], Value::from(vec![json!([false, false]); 4]));

    let mut more = started(&helper("network", &["--reads-the-registry"]));
    let found = tries(
        &mut more,
        json!({ "keys": keys, "listener": address.to_string() }),
    );
    assert_eq!(found["keys"], Value::from(vec![json!([true, false]); 4]));
    assert_eq!(found["local"], false, "{found}");
    assert_eq!(found["outside"], "refused", "{found}");
}

#[test]
fn not_the_desktop() {
    let mut script = started(&helper("desktop", &[]));
    let found = tries(&mut script, json!({ "tries": "desktop" }));
    assert_eq!(found["tried"], false);
    // The job has a say in it too, for whatever does not go through win32k.
    let limits = tries(&mut script, json!({ "tries": "limits" }));
    assert_eq!(limits["tried"], 0xff);
}

#[test]
fn not_more_of_the_pc_than_its_job_gives() {
    let mut script = started(&helper("job", &[]));
    let mut tried = |what: &str| tries(&mut script, json!({ "tries": what }))["tried"].clone();
    assert_eq!(tried("memory"), false, "more memory than it may");
    // ERROR_CHILD_PROCESS_BLOCKED, which is the word of its token. The job's one process is a second lock behind it.
    let child = tried("child");
    assert_eq!(child["ran"], false, "{child}");
    assert_eq!(child["error"], 367, "{child}");
    // Below normal, and the thread at the middle of that.
    assert_eq!(tried("priority"), json!([0x4000, 0]));
    // One, and what Windows lets through before it counts. Four threads want four.
    let processors = tried("processors").as_f64().expect("a number");
    assert!(processors < 2.0, "{processors} processors");
}

#[test]
fn no_code_that_is_not_the_programs_own() {
    let mut script = started(&helper("code", &[]));
    let mut tried = |what: &str| tries(&mut script, json!({ "tries": what }))["tried"].clone();
    assert_eq!(tried("code"), false);
    let refused = tried("refused");
    // Each policy's first bit; for where a library comes from: not another PC, not low integrity, the system's own first.
    for (policy, least) in [(2, 1), (4, 1), (6, 1), (8, 1), (10, 7)] {
        let flags = refused
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p[0] == policy)
            .and_then(|p| p[1].as_u64())
            .unwrap_or_default();
        assert_eq!(flags & least, least, "policy {policy}: {refused}");
    }
}

/// A file that any process started from here may have, and that a helper does not get.
#[test]
fn not_what_the_host_has_open() {
    let folder = Scratch::new("open");
    let file = std::fs::File::open(folder.file("open.txt")).expect("it opens");
    let handle = probe::let_inherit(&file);
    let found = tries(
        &mut started(&helper("handles", &[])),
        json!({ "handle": handle }),
    );
    assert_eq!(found["handle"], Value::Null);
}

/// What Windows names for everyone in an AppContainer is only shared within a package.
#[test]
fn not_what_another_package_has() {
    let (one, two) = (helper("package one", &[]), helper("package two", &[]));
    let mut scripts = [&one, &one, &two].map(started);
    let shared = scripts.each_mut().map(|script| {
        tries(script, json!({ "shared": "sidegrid test" }))["sharedByAnother"].clone()
    });
    // The second is the first one's own package, and shows that the name works.
    assert_eq!(shared, [json!(false), json!(true), json!(false)]);
}

/// The folder and the keys Windows gives the AppContainer are not where a helper can leave something for the next.
#[test]
fn nothing_can_be_kept_for_the_next_helper() {
    let name = format!("kept {}", std::process::id());
    let none: [&str; 0] = [];
    // Not a passing one, whose AppContainer has a name that only it knows.
    struct Gone(String);
    impl Drop for Gone {
        fn drop(&mut self) {
            remove_container(&self.0).expect("it goes");
        }
    }
    let _gone = Gone(name.clone());
    let mut script = started(&Helper::new(name.as_str(), PROGRAM, none));
    let (folder, keys) = probe::kept_for(&name).expect("it is there");
    assert!(folder.join("Temp").is_dir());
    assert!(keys.iter().all(|key| probe::writes_key(key)));
    let found = tries(
        &mut script,
        json!({ "path": folder.join("left"), "keys": keys }),
    );
    assert_eq!(found["write"], false, "{found}");
    assert_eq!(found["keys"], Value::from(vec![json!([false, false]); 3]));
    let found = tries(&mut script, json!({ "path": folder.join("Temp/left") }));
    assert_eq!(found["write"], false, "{found}");
}

/// Where the app is installed for one user, only that user may read the program. It works there too.
#[test]
fn it_starts_in_a_folder_only_the_user_may_read() {
    let folder = Scratch::new("installed");
    let program = folder.0.join("a helper.exe");
    std::fs::copy(PROGRAM, &program).expect("a copy");
    // Every way an argument can go wrong between here and there.
    let args = ["C:\\a folder\\", "say \"hi\"", "", "a\\\\\"b\\", "plain"];
    let mut script = started(&Helper::new("installed", program, args).passing());
    let found = tries(&mut script, json!({}));
    assert_eq!(found["args"], json!(args));
    assert_eq!(found["program"], false, "the folder is not closed: {found}");
}
