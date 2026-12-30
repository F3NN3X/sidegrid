//! A package from its file to a display and away again, as the studio and the display ask for it.
use crate::support;

use serde_json::{Value, json};
use sidegrid_formats::{Helper, Kind, Setup, create, packed, types};
use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use support::{PATIENCE, Server, code, told};
use zip::write::SimpleFileOptions;

/// A folder beside the server's, where packages are made. It goes with the test.
struct Made(PathBuf);

impl Drop for Made {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn made(name: &str) -> Made {
    let folder = std::env::temp_dir().join(format!("sidegrid-made-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("made");
    Made(folder)
}

fn setup() -> Setup {
    Setup::new(Helper::new("", "", [""; 0])).answers(false)
}

/// Bytes that can't be made much smaller: a package that unpacks to far more than its file is refused.
fn picture(first: u32) -> Vec<u8> {
    let mut last = first;
    let next = |_| {
        last = last.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (last >> 24) as u8
    };
    (0..3 * 1024 * 1024).map(next).collect()
}

fn change(file: &Path, change: impl FnOnce(&mut Value)) {
    let mut doc = serde_json::from_slice(&fs::read(file).expect("read")).expect("JSON");
    change(&mut doc);
    fs::write(file, doc.to_string()).expect("written");
}

/// An archive with these entries: a name, what is in it, and what it says it is.
fn archive(entries: &[(&str, Vec<u8>, u32)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes, mode) in entries {
        let options = SimpleFileOptions::default()
            .system(zip::System::Unix)
            .external_attributes(mode << 16);
        zip.start_file(*name, options).expect("an entry");
        zip.write_all(bytes).expect("written");
    }
    zip.finish().expect("done").into_inner()
}

fn offered(server: &Server, bytes: &[u8]) -> Value {
    let reply = server.as_app("POST", "/api/packages", &[], bytes);
    let offer = told(&reply);
    assert_eq!(reply.status, 201, "{offer}");
    let _: types::WireOffer = serde_json::from_value(offer.clone()).expect("as the schema has it");
    offer
}

fn install(server: &Server, offer: &Value, yes: bool) -> u16 {
    let path = format!(
        "/api/package-offers/{}",
        offer["offer"].as_str().expect("a name")
    );
    let body = json!({ "yes": yes }).to_string();
    server.as_app("POST", &path, &[], body.as_bytes()).status
}

fn packages(server: &Server) -> Vec<Value> {
    let all = told(&server.as_app("GET", "/api/packages", &[], b""));
    let _: types::WirePackages = serde_json::from_value(all.clone()).expect("as the schema has it");
    all["packages"].as_array().cloned().expect("a list")
}

#[test]
fn a_display_has_only_the_packages_its_screen_uses() {
    let server = Server::start("packages");
    let made = made("display");
    for id in ["acme.dial", "acme.other"] {
        let folder = create(Kind::Widget, id, &made.0).expect("a package");
        let name = id.trim_start_matches("acme.");
        let files = folder.join(format!("widgets/{name}/files"));
        fs::create_dir_all(&files).expect("made");
        fs::write(files.join("a.png"), picture(7)).expect("a picture");
        let offer = offered(&server, &packed(&folder, &setup()).expect("packed"));
        assert_eq!(install(&server, &offer, false), 428, "it wasn't asked yet");
        assert_eq!(install(&server, &offer, true), 204);
    }
    let card = json!({ "id": "a", "widget": "acme.dial/dial", "at": [0, 0, 1, 1] });
    let screen = json!({
        "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic", "pages": [{ "id": "one", "title": "One", "cards": [card] }]
    });
    let new = [("If-None-Match", "*")];
    let screen = screen.to_string();
    let done = server.as_app("PUT", "/api/files/screens/desk", &new, screen.as_bytes());
    assert_eq!(done.status, 201);
    let key = format!("Bearer {}", server.pair("displays"));
    let as_display = |path: &str| server.ask("GET", path, &[("Authorization", &key)], b"");
    let own = || {
        let own = told(&as_display("/api/screen"));
        let _: types::WireOwnScreen =
            serde_json::from_value(own.clone()).expect("as the schema has it");
        own
    };
    let first = own();
    assert!(first["widgets"]["acme.dial/dial"].is_object() && first["gone"] == json!([]));
    let file = |id: &str, name: &str| as_display(&format!("/api/widgets/acme.{id}/{id}/{name}"));
    assert_eq!(file("dial", "files/a.png").body, picture(7));
    assert_eq!(file("dial", "widget.json").status, 404);
    let of_windows = server.root.join("packages/acme.dial/widgets/dial/files");
    for name in ["Thumbs.db", "desktop.ini"] {
        fs::write(of_windows.join(name), "x").expect("written");
        assert_eq!(file("dial", &format!("files/{name}")).status, 404);
    }
    assert_eq!(file("other", "files/a.png").status, 403);

    // The same widget with another picture is another screen to a display.
    let folder = made.0.join("acme.dial");
    fs::write(folder.join("widgets/dial/files/a.png"), picture(8)).expect("a picture");
    change(&folder.join("sidegrid.json"), |doc| {
        doc["version"] = "0.2.0".into()
    });
    let body = json!({ "folder": folder }).to_string();
    let newer = server.as_app("POST", "/api/package-folder", &[], body.as_bytes());
    let newer = told(&newer);
    assert_eq!(
        (&newer["ask"], &newer["before"]["version"]),
        (&json!("no"), &json!("0.1.0"))
    );
    assert_eq!(install(&server, &newer, false), 204);
    assert_ne!(own()["version"], first["version"]);
    assert_eq!(file("dial", "files/a.png").body, picture(8));

    // What its plugin kept stays, unless it is to go too.
    let kept = server.root.join("state/plugins/acme.dial");
    fs::create_dir_all(&kept).expect("made");
    assert_eq!(
        server
            .as_app("DELETE", "/api/packages/acme.dial", &[], b"")
            .status,
        204
    );
    assert!(kept.exists() && !server.root.join("packages/acme.dial").exists());
    assert_eq!(own()["gone"], json!(["acme.dial/dial"]));
    assert_eq!(own()["lacks"], json!({ "acme.dial": "missing" }));
    assert_eq!(file("dial", "files/a.png").status, 403);
    assert_eq!(packages(&server).len(), 1);
    let again = offered(&server, &packed(&folder, &setup()).expect("packed"));
    assert_eq!(again["ask"], "yes", "it was taken away, and so was the yes");
    assert_eq!(install(&server, &again, true), 204);
    assert_eq!((&own()["gone"], &own()["lacks"]), (&json!([]), &json!({})));

    // One that something cut off is gone on with while the server runs.
    let packages = server.root.join("packages");
    let old = packages.join("sidegrid-old-1-1");
    until(|| fs::rename(packages.join("acme.dial"), &old).is_ok());
    let mark = json!({ "acme.dial": { "old": "sidegrid-old-1-1", "data": null, "new": null } });
    let marks = packages.join(".sidegrid/changing.json");
    fs::write(&marks, mark.to_string()).expect("written");
    until(|| packages.join("acme.dial/sidegrid.json").exists() && !marks.exists());
    let gone = server.as_app("DELETE", "/api/packages/acme.dial?data=true", &[], b"");
    assert_eq!((gone.status, kept.exists()), (204, false));
}

/// Waits until this is so.
fn until(is_so: impl Fn() -> bool) {
    let began = Instant::now();
    while !is_so() {
        assert!(began.elapsed() < PATIENCE, "it never was");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A display that was given the screen of a package says which one is gone, and what is wrong with the list can be put right.
#[test]
fn a_display_says_whose_screen_is_gone() {
    let server = Server::start("gone-screen");
    let made = made("gone");
    let folder = create(Kind::Screen, "acme.desk", &made.0).expect("a package");
    let file = packed(&folder, &setup()).expect("packed");
    assert_eq!(install(&server, &offered(&server, &file), true), 204);
    let (typed, secret) = server.wait();
    let desk = json!({ "title": "Desk", "screen": "acme.desk/desk" });
    assert_eq!(server.let_in("displays", &typed, &desk).status, 201);
    let paired = told(&server.fetch(&secret));
    let key = format!("Bearer {}", paired["key"].as_str().expect("a key"));
    let own = || told(&server.ask("GET", "/api/screen", &[("Authorization", &key)], b""));
    assert_eq!(
        (&own()["name"], &own()["gone"]),
        (&json!("acme.desk/desk"), &json!([]))
    );

    let remove = |path: &str| server.as_app("DELETE", path, &[], b"").status;
    assert_eq!(remove("/api/packages/acme.desk"), 204);
    let gone = own();
    let _: types::WireOwnScreen =
        serde_json::from_value(gone.clone()).expect("as the schema has it");
    assert_eq!(gone["gone"], json!(["acme.desk/desk"]));
    assert_eq!(gone["lacks"], json!({ "acme.desk": "missing" }));
    assert_ne!(gone["name"], "acme.desk/desk");

    let list = server.root.join("packages/.sidegrid/installed.json");
    fs::write(&list, "{").expect("broken");
    let broken = told(&server.as_app("GET", "/api/packages", &[], b""));
    let _: types::WirePackages =
        serde_json::from_value(broken.clone()).expect("as the schema has it");
    assert!(broken["broken"].is_string());
    assert_eq!(
        server.as_app("POST", "/api/package-list", &[], b"").status,
        204
    );
    assert!(!list.exists() && packages(&server).is_empty());
}

#[test]
fn a_package_that_is_wrong_leaves_nothing_and_a_plugin_nobody_signed_is_no_file() {
    let server = Server::start("bad-packages");
    let made = made("bad");
    let folder = create(Kind::Plugin, "acme.box", &made.0).expect("a package");
    let file = packed(&folder, &setup()).expect("packed");
    let reply = server.as_app("POST", "/api/packages", &[], &file);
    assert_eq!((reply.status, code(&reply).as_str()), (422, "unsigned"));
    let body = json!({ "folder": folder }).to_string();
    let offer = server.as_app("POST", "/api/package-folder", &[], body.as_bytes());
    let offer = told(&offer);
    assert_eq!(
        (&offer["ask"], &offer["code"]),
        (&json!("hold"), &json!(true))
    );
    let path = format!(
        "/api/package-offers/{}",
        offer["offer"].as_str().expect("a name")
    );
    assert_eq!(server.as_app("DELETE", &path, &[], b"").status, 204);

    let manifest = |id: &str| {
        let doc = json!({ "format": 1, "title": "A", "version": "1.0.0", "author": "a", "license": "MIT" });
        (
            format!("{id}/sidegrid.json"),
            doc.to_string().into_bytes(),
            0o100_644,
        )
    };
    let file = |name: &str| (name.to_string(), b"x".to_vec(), 0o100_644);
    let newer = {
        let doc = json!({ "format": 1, "title": "A", "version": "1.0.0", "author": "a", "license": "MIT",
            "needs": { "sidegrid": "9999.0.0" } });
        (
            "acme.a/sidegrid.json".to_string(),
            doc.to_string().into_bytes(),
            0o100_644,
        )
    };
    let zeros = vec![0u8; 20 * 1024 * 1024];
    for entries in [
        vec![manifest("acme.a"), file("acme.a/../../../evil.txt")],
        vec![manifest("acme.a"), file("C:/evil.txt")],
        vec![
            manifest("acme.a"),
            ("acme.a/README.md".into(), b"C:/".to_vec(), 0o120_777),
        ],
        vec![
            manifest("acme.a"),
            ("acme.a/widgets/a/files/a.png".into(), zeros, 0o100_644),
        ],
        // The names of Sidegrid's own and of the user's.
        vec![manifest("sidegrid")],
        vec![manifest("mine")],
        vec![manifest("sidegrid.cpu")],
        vec![manifest("acme.con")],
        vec![manifest("Acme.a")],
        vec![newer],
    ] {
        let entries: Vec<_> = entries
            .iter()
            .map(|(name, bytes, mode)| (name.as_str(), bytes.clone(), *mode))
            .collect();
        let reply = server.as_app("POST", "/api/packages", &[], &archive(&entries));
        assert_eq!(
            (reply.status, code(&reply).as_str()),
            (422, "package"),
            "{}",
            entries[0].0
        );
    }
    let text = server.as_app("POST", "/api/packages", &[], b"not a zip");
    assert_eq!((text.status, code(&text).as_str()), (422, "package"));
    for folder in [
        "",
        "..",
        "\\\\nobody.example\\share\\acme.a",
        "C:\\no such folder",
    ] {
        let body = json!({ "folder": folder }).to_string();
        let reply = server.as_app("POST", "/api/package-folder", &[], body.as_bytes());
        assert_eq!(reply.status, 422, "{folder}");
    }
    assert!(packages(&server).is_empty());
    let left = fs::read_dir(server.root.join("packages")).expect("listed");
    assert_eq!(left.count(), 0, "nothing is left of any of them");
    let outside = server.root.parent().expect("a folder");
    assert!(!outside.join("evil.txt").exists() && !server.root.join("evil.txt").exists());
}
