//! The report that the user gives to somebody else: whatever is connected and whatever was written down, nothing of the user's is in it.
#[allow(dead_code)]
#[path = "support/stand_ins.rs"]
mod stand_ins;
#[path = "support/studio.rs"]
mod studio;
mod support;

use serde_json::{Value, json};
use sidegrid_formats::types::{WireConnectionKinds, WireReport};
use stand_ins::{PASSWORD, services};
use std::fs::{self, OpenOptions};
use std::io::Write;
use studio::{STAND_IN, Studio};

/// It is in everything that is the user's here.
const MARK: &str = "hush";

/// Not a test: the server itself, in a process that asks the stand-in instead of the internet. The test starts it.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    let _ = sidegrid_server::serve::run(None);
}

/// A connection of this kind as somebody could write it by hand: with something of theirs in every field, also where none belongs.
fn by_hand(kind: &str, fields: &[String]) -> Value {
    let id = kind.replace(['.', '/'], "-");
    let field = |name: &String| (name.clone(), json!(format!("{MARK}-{name}")));
    let mut own: serde_json::Map<_, _> = fields.iter().map(field).collect();
    own.insert("more".into(), json!(format!("{MARK}-more")));
    json!({ "id": format!("{MARK}-{id}"), "title": format!("{MARK} of Kari"), "for": kind,
        "address": format!("http://{MARK}:{MARK}@127.0.0.1:9/{MARK}"), "secrets": fields, "fields": own })
}

#[test]
fn the_report_has_nothing_of_the_user_in_it() {
    let services = services();
    // Those that can only ask the stand-in, or this PC.
    let studio = Studio::start("report", services.at, "clock,weather,calendar,obs");
    let root = &studio.server.root;
    let kinds = studio.get("/api/connection-kinds");
    let kinds: WireConnectionKinds = serde_json::from_value(kinds).expect("as the schema has it");
    let mut all: Vec<_> = kinds
        .kinds
        .iter()
        .map(|kind| {
            let fields = serde_json::to_value(&kind.fields).expect("JSON");
            let ids = fields.as_array().into_iter().flatten();
            let ids: Vec<_> = ids
                .filter_map(|f| f["id"].as_str().map(str::to_string))
                .collect();
            by_hand(&kind.for_, &ids)
        })
        .collect();
    assert_eq!(all.len(), 11, "every kind there is");
    all.push(by_hand("hush.nas/box", &["key".to_string()]));
    let kinds = all.len();
    let file = json!({ "format": 1, "connections": all });
    fs::write(root.join("state/connections.json"), file.to_string()).expect("written");

    let screen = json!({ "format": 1, "title": "hush desk", "size": { "width": 1920, "height": 550 },
        "grid": { "columns": 24, "rows": 8 }, "theme": { "use": "sidegrid/classic" },
        "pages": [{ "id": "hush", "title": "hush", "cards": [] }] });
    let new = [("If-None-Match", "*")];
    let put = |path: &str, body: &Value| {
        let body = body.to_string();
        let done = studio.server.as_app("PUT", path, &new, body.as_bytes());
        assert_eq!(done.status, 201, "{}", String::from_utf8_lossy(&done.body));
    };
    put("/api/files/screens/hush", &screen);
    let displays = json!({ "format": 1, "displays": [
        { "id": "hush", "title": "hush panel", "kind": "page", "screen": "mine/hush" }] });
    put("/api/files/displays", &displays);
    fs::write(root.join("mine/hush.txt"), "hush").expect("written");
    let mut log = OpenOptions::new()
        .append(true)
        .open(root.join("logs/server.log"))
        .expect("the log");
    for line in [
        "obs: stopped, network: nothing answers at ws://hush.lan:4455",
        "hush.lamp (hush): the key hush-1 is refused",
        "C:\\Users\\hush\\state\\settings.json is left as it is: denied (os error 5)",
        "mine/screens/hush was put aside: hush",
        "hush",
        "something new that nobody thought of: hush",
    ] {
        writeln!(log, "2026-01-31T18:30:00Z {line}").expect("written");
    }
    fs::write(
        root.join("logs/app.log"),
        "2026-01-31T18:30:00Z it is ended\nhush\n",
    )
    .expect("written");

    let report = studio.wait("all of it is known", || {
        let report: WireReport =
            serde_json::from_value(studio.get("/api/report")).expect("as it is");
        let text = report.text;
        let connections = text.split("\nConnections:").nth(1)?.split("\n\n").next()?;
        let is_whole = connections.lines().count() == kinds + 1 && text.contains("1920 x 550");
        is_whole.then_some(text)
    });
    for theirs in [
        MARK,
        "Kari",
        PASSWORD,
        "127.0.0.1",
        &root.display().to_string(),
    ] {
        assert!(!report.contains(theirs), "{theirs}:\n{report}");
    }
    // As a number of its own: the server of this test can have the port 14455.
    let mut numbers = report.split(|c: char| !c.is_ascii_digit());
    assert!(!numbers.any(|number| number == "4455"), "4455:\n{report}");
    for ours in [
        "  1920 x 550, 24 x 8 cells, pages: 1, not paired, connected: 0",
        "Custom screens: 1",
        "  clock: ok",
        "  of packages: 1 ",
        "T18:30:00Z obs: stopped, network: …",
        "T18:30:00Z … is left as it is: … (os error 5)",
        "T18:30:00Z it is ended",
        "The last lines of the app's log, without 1 that",
    ] {
        assert!(report.contains(ours), "{ours}:\n{report}");
    }
}
