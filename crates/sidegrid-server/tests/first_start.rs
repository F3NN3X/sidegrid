//! The first start comes by itself in an empty data folder, and to nobody who has or had something.
use crate::support;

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
fn an_infopanel_studio_is_found_and_left_alone() {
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
    let found = json!({ "folder": data.display().to_string(), "program": false,
        "instead": sidegrid_build::IS_REAL });
    assert_eq!(known(&server)["earlier"], found);
    assert_eq!(fs::read_dir(&data).expect("the folder").count(), 0);
    let is_there = || known(&server)["earlier"]["program"] == json!(true);
    // Sidegrid has the same name and place, and what it is put over stays beside it.
    let home = earlier.join("Sidegrid");
    fs::create_dir_all(home.join("app")).expect("a folder");
    assert!(is_there());
    fs::write(home.join("sidegrid-server.exe"), "").expect("a file");
    assert!(!is_there());
    drop(server);
    let _ = fs::remove_dir_all(&earlier);
}
