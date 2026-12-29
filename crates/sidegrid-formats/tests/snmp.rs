//! A plugin that reads a device over SNMP: what it may ask for, what the user is asked, and its function on saved answers.
use serde_json::{Value, json};
use sidegrid_formats::{Helper, Kind, Report, Setup, VERSION, check_package, create, examples};
use std::fs;
use std::path::{Path, PathBuf};

fn helper() -> Helper {
    let program = env!("CARGO_BIN_EXE_sidegrid-formats-helper");
    Helper::new("sidegrid check in snmp", program, [""; 0]).passing()
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn read(file: &Path) -> Value {
    serde_json::from_slice(&fs::read(file).expect("read")).expect("JSON")
}

const SCRIPT: &str = "
export const system = ({ about }) => ({ name: about.name });
export const storage = ({ volumes }) => ({ volumes: volumes
  .filter((one) => one.name.startsWith('/Volume') && one.unit && one.size)
  .map((one) => ({ id: one.index, name: one.name, size: one.unit * one.size, in: one.in })) });";

fn good() -> Value {
    json!({
        "format": 1,
        "connections": [{ "id": "nas", "title": "NAS", "address": "yours", "speaks": "snmp", "example": "nas.home.example",
            "fields": [{ "type": "switch", "id": "ports", "title": "Also network ports", "default": true }] }],
        "asks": {
            "system": { "every": 60, "get": { "about": { "oids": { "name": "1.3.6.1.2.1.1.5.0", "up": { "oid": "1.3.6.1.2.1.25.1.1.0" } } } } },
            "storage": { "every": 30, "get": { "volumes": { "table": "1.3.6.1.2.1.25.2.3.1",
                "columns": { "name": 3, "unit": 4, "size": 5, "in": { "column": 6, "as": "rate" } }, "most": 64 } } }
        },
        "values": {
            "name": { "label": "Name", "type": "text" },
            "volumes": { "label": "Volumes", "type": "list", "key": "id", "fields": {
                "id": { "label": "Id", "type": "text" },
                "name": { "label": "Name", "type": "text" }, "size": { "label": "Size", "unit": "B" }, "in": { "label": "In", "unit": "B/s" } } }
        }
    })
}

fn package(name: &str, plugin: &Value, needs: Option<&str>) -> (Scratch, PathBuf) {
    let root = std::env::temp_dir().join(format!("sidegrid-snmp-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("made");
    let folder = create(Kind::Plugin, "acme.nas", &root).expect("a package");
    let mut manifest = read(&folder.join("sidegrid.json"));
    if let Some(needs) = needs {
        manifest["needs"] = json!({ "sidegrid": needs });
    }
    let answer = json!({ "fields": { "ports": true }, "answers": {
        "system.about": { "name": "nas", "up": 12.5 },
        "storage.volumes": [
            { "index": "1", "name": "/", "unit": 4096, "size": 10, "in": null },
            { "index": "4", "name": "/Volume1", "unit": 4096, "size": 1000, "in": 20.5 }
        ]
    } });
    for (file, text) in [
        ("plugin/plugin.json", plugin.to_string()),
        ("sidegrid.json", manifest.to_string()),
        ("dev/answer.json", answer.to_string()),
        ("plugin/plugin.js", SCRIPT.into()),
    ] {
        fs::write(folder.join(file), text).expect("written");
    }
    (Scratch(root), folder)
}

fn checked(folder: &Path) -> Report {
    check_package(folder, &Setup::new(helper()))
}

fn this() -> Option<&'static str> {
    VERSION.split('-').next()
}

#[test]
fn a_device_is_read_and_whoever_installs_it_is_told_what() {
    let (_scratch, folder) = package("good", &good(), this());
    let report = checked(&folder);
    let wrong: Vec<_> = report.findings.iter().map(|f| f.problem.as_str()).collect();
    assert_eq!(wrong, [""; 0]);
    let made = examples(&folder, &helper());
    let volume = json!([{ "id": "4", "name": "/Volume1", "size": 4_096_000, "in": 20.5 }]);
    assert_eq!(made[0].values["volumes"], volume);
    assert_eq!(made[0].values["name"], "nas");

    let says = |report: &Report| -> Vec<(String, String)> {
        let may = report.access.iter().filter(|a| a.id != "code");
        may.map(|a| (a.id.clone(), a.detail.clone())).collect()
    };
    let before = says(&report);
    let details: Vec<_> = before.iter().map(|(_, detail)| detail.as_str()).collect();
    assert_eq!(
        details,
        [
            "Connects to the NAS you add, and signs in with what you give it. It asks over SNMP and can only read there.",
            "Reads from the NAS: its uptime, storage and memory.",
            "Reads from the NAS: its name and place, its uptime.",
        ]
    );
    // What a column is of is said, also where the rest of the table is something else.
    let mut programs = good();
    programs["asks"]["storage"]["get"]["volumes"] =
        json!({ "table": "1.3.6.1.2.1.25.4.2.1", "columns": { "name": 2, "with": 5 } });
    programs["asks"]["system"]["get"]["about"] =
        json!({ "table": "1.3.6.1.2.1.4.22.1", "columns": { "name": 3 } });
    let (_scratch, folder) = package("programs", &programs, this());
    let said = says(&checked(&folder));
    let said: Vec<_> = said[1..].iter().map(|(_, detail)| &detail[..]).collect();
    assert_eq!(
        said,
        [
            "Reads from the NAS: running programs, the command lines of running programs (can hold passwords).",
            "Reads from the NAS: which devices are on your network.",
        ]
    );
    // One more column is asked about again, and so is another meaning of what was there.
    let mut more = good();
    more["asks"]["storage"]["get"]["volumes"]["columns"]["type"] = json!(2);
    more["asks"]["system"]["get"]["about"]["oids"]["who"] = json!("1.3.6.1.4.1.9999.1.0");
    let (_scratch, folder) = package("more", &more, this());
    let after = says(&checked(&folder));
    assert!(after[2].1.contains("1.3.6.1.4.1.9999.1.0"), "{after:?}");
    let same = after
        .iter()
        .filter(|(id, _)| before.iter().any(|(own, _)| own == id));
    assert_eq!(same.count(), 1, "only the connection");
}

#[test]
fn what_a_device_cannot_do_is_refused() {
    type Change = fn(&mut Value);
    let all: [(&str, Change, &str); 18] = [
        (
            "auth",
            |p| p["connections"][0]["auth"] = json!({ "bearer": "key" }),
            "signs in to a device itself",
        ),
        (
            "own-field",
            |p| p["connections"][0]["fields"][0]["id"] = json!("password"),
            "a field called \"password\" itself",
        ),
        (
            "secret",
            |p| {
                p["connections"][0]["fields"][0] =
                    json!({ "type": "secret", "id": "key", "title": "Key" })
            },
            "nothing could use this secret",
        ),
        (
            "public",
            |p| p["connections"][0]["address"] = json!("https://nas.example.com"),
            "on the user's own network",
        ),
        (
            "path",
            |p| p["asks"]["system"]["get"]["about"] = json!("api/about"),
            "has no paths",
        ),
        (
            "web",
            |p| {
                p["connections"][0]
                    .as_object_mut()
                    .expect("one")
                    .remove("speaks");
            },
            "only a device that speaks SNMP",
        ),
        (
            "users",
            |p| {
                p["asks"]["system"]["get"]["about"]["oids"]["name"] =
                    json!("1.3.6.1.6.3.18.1.1.1.2")
            },
            "has its users",
        ),
        (
            "users-table",
            |p| p["asks"]["storage"]["get"]["volumes"]["table"] = json!("1.3.6.1.6.3"),
            "has its users",
        ),
        (
            "much",
            |p| {
                p["asks"]["storage"]["get"]["volumes"] =
                    json!({ "table": "1.3.6.1.2.1.25", "columns": { "name": 4 } })
            },
            "a whole part of what the device has",
        ),
        (
            "much-more",
            |p| p["asks"]["storage"]["get"]["volumes"] = json!({ "table": "1.3.6.1.2.1", "columns": { "name": { "column": 25, "as": "rate" } } }),
            "a whole part of what the device has",
        ),
        (
            "much-programs",
            |p| {
                p["asks"]["storage"]["get"]["volumes"] =
                    json!({ "table": "1.3.6.1.2.1.25.4.2", "columns": { "name": 1 } })
            },
            "a whole part of what the device has",
        ),
        (
            "large",
            |p| {
                p["asks"]["system"]["get"]["about"]["oids"]["name"] =
                    json!("1.3.6.1.4.1.4294967296")
            },
            "too large for an OID",
        ),
        (
            "short",
            |p| p["asks"]["system"]["get"]["about"]["oids"]["name"] = json!("1.3.6"),
            "",
        ),
        (
            "index",
            |p| p["asks"]["storage"]["get"]["volumes"]["columns"]["index"] = json!(1),
            "its own \"index\"",
        ),
        (
            "then",
            |p| p["asks"]["system"]["then"] = json!({ "more": "api/more" }),
            "only what is listed",
        ),
        (
            "often",
            |p| p["asks"]["system"]["every"] = json!(1),
            "every 5 seconds",
        ),
        (
            "command",
            |p| p["commands"] = json!({ "restart": { "title": "Restart", "send": { "method": "POST", "path": "api/restart" }, "confirm": "hold" } }),
            "can only be read",
        ),
        (
            "pictures",
            |p| p["pictures"] = json!(["api/picture"]),
            "has no pictures",
        ),
    ];
    for (name, change, says) in all {
        let mut plugin = good();
        change(&mut plugin);
        let (_scratch, folder) = package(name, &plugin, this());
        let report = checked(&folder);
        let wrong: Vec<_> = report.findings.iter().map(|f| f.problem.as_str()).collect();
        assert!(
            report.errors() > 0 && wrong.iter().any(|problem| problem.contains(says)),
            "{name}: {wrong:?}"
        );
    }
    let (_scratch, folder) = package("needs", &good(), None);
    let report = checked(&folder);
    let wrong = report.findings.iter().find(|f| f.at == "needs.sidegrid");
    assert!(wrong.is_some_and(|f| f.problem.contains("\"speaks\"")));
}
