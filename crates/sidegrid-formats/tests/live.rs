//! A plugin with a connection that stays open: what it has to say, what the user is asked, and its function on saved messages.
use serde_json::{Value, json};
use sidegrid_formats::{Helper, Kind, Report, Setup, VERSION, check_package, create, examples};
use std::fs;
use std::path::{Path, PathBuf};

fn helper() -> Helper {
    let program = env!("CARGO_BIN_EXE_sidegrid-formats-helper");
    Helper::new("sidegrid check in live", program, [""; 0]).passing()
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write(file: &Path, change: impl FnOnce(&mut Value)) {
    let mut doc = serde_json::from_slice(&fs::read(file).expect("read")).expect("JSON");
    change(&mut doc);
    fs::write(file, doc.to_string()).expect("written");
}

const SCRIPT: &str = "
export const status = ({ status }) => ({ online: status.up, load: status.load });
export function changes({ messages }, { kept, last }) {
  for (const { load } of messages) kept.load = (kept.load ?? 0) + load;
  return { online: last.status.status.up, load: kept.load };
}";

/// A good package, then changed: `plugin.json`, `sidegrid.json` and the answers.
fn package(
    name: &str,
    change: impl FnOnce(&mut Value, &mut Value, &mut Value),
) -> (Scratch, PathBuf) {
    let root = std::env::temp_dir().join(format!("sidegrid-live-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("made");
    let folder = create(Kind::Plugin, "acme.door", &root).expect("a package");
    let mut plugin = json!(null);
    write(&folder.join("plugin/plugin.json"), |doc| {
        doc["asks"]["other"] = json!({ "every": 5, "connection": "main", "whenDown": "changes" });
        doc["live"] = json!({ "changes": {
            "kind": "websocket", "path": "api/socket", "after": "status", "only": { "at": "type", "is": "load" },
            "signIn": { "send": { "type": "auth", "token": "{key}" }, "done": { "at": "type", "is": "ready" } },
            "start": [{ "type": "subscribe" }]
        } });
        plugin = doc.clone();
    });
    let version = VERSION.split('-').next();
    let mut manifest: Value =
        serde_json::from_slice(&fs::read(folder.join("sidegrid.json")).expect("read"))
            .expect("JSON");
    manifest["needs"] = json!({ "sidegrid": version });
    let mut answer = json!({
        "answers": { "api/status": { "up": true, "load": 1 } },
        "live": { "changes": [{ "type": "load", "load": 3 }, { "type": "noise", "load": 100 }, { "type": "load", "load": 4 }] }
    });
    change(&mut plugin, &mut manifest, &mut answer);
    for (file, doc) in [
        ("plugin/plugin.json", plugin),
        ("sidegrid.json", manifest),
        ("dev/answer.json", answer),
    ] {
        fs::write(folder.join(file), doc.to_string()).expect("written");
    }
    let script = format!("{SCRIPT}\nexport const other = () => ({{}});\n");
    fs::write(folder.join("plugin/plugin.js"), script).expect("written");
    (Scratch(root), folder)
}

fn check(folder: &Path) -> Report {
    check_package(folder, &Setup::new(helper()))
}

#[test]
fn its_function_gets_the_saved_messages_one_after_the_other_and_what_it_kept() {
    let (_scratch, folder) = package("good", |_, _, _| {});
    let report = check(&folder);
    assert_eq!(report.errors(), 0, "{}", report.to_text());
    let shown = examples(&folder, &helper());
    assert_eq!(shown[0].values["load"], 7);
    assert_eq!(shown[0].values["online"], true);
    let asked = report
        .access
        .iter()
        .find(|one| one.id.starts_with("live:changes#"));
    assert_eq!(
        asked.expect("the user is asked").detail,
        r#"Keeps a connection open to My service and sends it this each time it opens: {"token":"{key}","type":"auth"} {"type":"subscribe"}"#
    );
}

#[test]
fn what_does_not_fit_is_said() {
    type Change = fn(&mut Value, &mut Value, &mut Value);
    let cases: [(&str, Change); 13] = [
        ("an older Sidegrid can't read", |_, manifest, _| {
            manifest["needs"] = json!({ "sidegrid": "2026.1224.0" })
        }),
        ("an older Sidegrid can't read", |_, manifest, _| {
            manifest["needs"] = json!({})
        }),
        ("a secret is only for signing in", |plugin, _, _| {
            plugin["live"]["changes"]["path"] = "api/{key}".into()
        }),
        ("a secret is only for signing in", |plugin, _, _| {
            plugin["live"]["changes"]["start"] = json!([{ "a": ["{key}"] }])
        }),
        ("uses no secret field", |plugin, _, _| {
            plugin["live"]["changes"]["signIn"]["send"] = json!({ "a": 1 })
        }),
        ("starts with a scheme", |plugin, _, _| {
            plugin["live"]["changes"]["path"] = "wss:other.example/a".into()
        }),
        ("nothing can be sent over", |plugin, _, _| {
            plugin["live"]["changes"]["kind"] = "events".into()
        }),
        ("is not one of the asks", |plugin, _, _| {
            plugin["live"]["changes"]["after"] = "states".into()
        }),
        ("is not one of the asks", |plugin, _, _| {
            plugin["live"]["changes"]["refresh"] = "states".into()
        }),
        ("is not one of the connections under", |plugin, _, _| {
            plugin["asks"]["other"]["whenDown"] = "change".into()
        }),
        ("can't rest while it works", |plugin, _, _| {
            plugin["asks"]["status"]["whenDown"] = "changes".into()
        }),
        ("is also the name of an ask", |plugin, _, _| {
            plugin["live"]["other"] = plugin["live"]["changes"].clone()
        }),
        ("is not one of the connections under", |_, _, answer| {
            answer["live"]["change"] = json!([])
        }),
    ];
    for (i, (wanted, change)) in cases.into_iter().enumerate() {
        let (_scratch, folder) = package(&format!("bad-{i}"), change);
        let report = check(&folder);
        let said = report.to_text();
        assert!(
            report.errors() > 0 && said.contains(wanted),
            "case {i}, {wanted}: {said}"
        );
    }
}

/// What is sent can be an order, so nothing of it may be hidden from whoever is asked.
#[test]
fn what_is_sent_is_shown_as_it_is() {
    let (_scratch, folder) = package("shown", |plugin, _, _| {
        plugin["live"]["changes"]["start"] =
            json!([{ "call": "lock.unlock", "id": "door\u{202e}\u{200b}" }]);
    });
    let report = check(&folder);
    assert!(report.to_text().contains("how the server refuses a key"));
    let mut asked = report.access.iter().map(|one| one.detail.as_str());
    let sent = r#"{"call":"lock.unlock","id":"door\u202e\u200b"}"#;
    assert!(asked.any(|one| one.contains(sent)), "{}", report.to_text());
    let (_scratch, folder) = package("long", |plugin, _, _| {
        plugin["live"]["changes"]["start"] = json!([{ "a": "x".repeat(2000) }]);
    });
    assert!(check(&folder).to_text().contains("reads all of it"));
}
