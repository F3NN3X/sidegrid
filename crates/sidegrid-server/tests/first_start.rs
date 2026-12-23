//! The first start comes by itself in an empty data folder, and to nobody who has or had something.
mod support;

use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use support::{Server, command, told};

const SCREEN: &str = "/api/files/screens/desk";

fn folder(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("sidegrid-first-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("a folder");
    root
}

fn known(server: &Server) -> Value {
    told(&server.as_app("GET", "/api/first-start", &[], b""))
}

fn is_first(server: &Server) -> bool {
    known(server)["first"] == json!(true)
}

#[test]
fn it_comes_until_the_user_is_through_or_has_a_screen() {
    let server = Server::on(folder("empty"));
    assert!(is_first(&server));
    let from = br#"{"from":"sidegrid/starter","title":"Desk"}"#;
    let made = server.as_app("POST", &format!("{SCREEN}/copy"), &[], from);
    assert_eq!(made.status, 201);
    assert!(!is_first(&server), "there is a screen");
    let version = server.as_app("GET", SCREEN, &[], b"");
    let version = version.header("etag").expect("a version").to_string();
    let gone = server.as_app("DELETE", SCREEN, &[("If-Match", &version)], b"");
    assert_eq!(gone.status, 204);
    assert!(!is_first(&server), "the last one was deleted");

    let server = Server::on(folder("through"));
    assert!(is_first(&server));
    let over = server.as_app("DELETE", "/api/first-start", &[], b"");
    assert_eq!(over.status, 204);
    assert!(!is_first(&server));
}

#[test]
fn it_never_comes_where_something_was() {
    for (name, file) in [
        ("damaged", "state/settings.json"),
        ("screen", "mine/screens/desk/screen.json"),
        ("update", "state/program.json"),
        ("backup", "backups/000001-20260131-183000-you.zip"),
    ] {
        let root = folder(name);
        let file = root.join(file);
        fs::create_dir_all(file.parent().expect("a folder")).expect("a folder");
        fs::write(file, "{ no json").expect("a file");
        assert!(!is_first(&Server::on(root)), "{name}");
    }
}

#[test]
fn an_earlier_sidegrid_is_named_and_left_alone() {
    let root = folder("earlier");
    let earlier = folder("earlier-local");
    let start = |root: PathBuf| {
        let mut command = command(&root);
        command.env("SIDEGRID_EARLIER_DIR", &earlier);
        Server::by(root, command)
    };
    let data = earlier.join(r"dev.themely.sidegrid\Dashboard");
    assert_eq!(
        known(&start(root.clone())).get("earlier"),
        Some(&Value::Null)
    );
    fs::create_dir_all(&data).expect("a folder");
    let server = start(folder("earlier"));
    let found = json!({ "title": "Sidegrid 1.4", "folder": data.display().to_string(), "program": false,
        "instead": sidegrid_build::IS_REAL });
    assert_eq!(known(&server)["earlier"], found);
    assert_eq!(fs::read_dir(&data).expect("the folder").count(), 0);
    let is_there = || known(&server)["earlier"]["program"] == json!(true);
    // Sidegrid 2 has the same name and place, and what it is put over stays beside it.
    let home = earlier.join("Sidegrid");
    fs::create_dir_all(home.join("app")).expect("a folder");
    assert!(is_there());
    fs::write(home.join("sidegrid-server.exe"), "").expect("a file");
    assert!(!is_there());
    drop(server);
    let _ = fs::remove_dir_all(&earlier);
}

#[test]
fn what_came_from_the_preview_is_told_until_the_user_is_through() {
    let root = folder("came");
    fs::create_dir_all(root.join("mine/screens")).expect("a folder");
    fs::create_dir_all(root.join("state")).expect("a folder");
    let came = json!({ "from": r"C:\made up\v2" });
    fs::write(root.join("state/came.json"), came.to_string()).expect("a file");
    let server = Server::on(root);
    assert!(!is_first(&server));
    let told = json!({ "from": r"C:\made up\v2", "program": false });
    assert_eq!(known(&server)["came"], told);
    let over = server.as_app("DELETE", "/api/first-start", &[], b"");
    assert_eq!(over.status, 204);
    assert_eq!(known(&server)["came"], Value::Null);
}
