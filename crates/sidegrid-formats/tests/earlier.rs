//! A plugin that signs in with several cookies and brings older readings: what it has to say, and its function on saved answers.
use crate::{Scratch, helper};
use serde_json::{Value, json};
use sidegrid_formats::{Kind, Report, Setup, VERSION, check_package, create};
use std::fs;

const SCRIPT: &str = "
export const now = ({ now }) => ({ load: now.load, disks: [{ id: 'sda', used: 1 }] });
export const past = ({ all }) => all;
export const more = past;";

fn good() -> (Value, Value) {
    let plugin = json!({
        "format": 1,
        "connections": [{ "id": "box", "title": "Box", "address": "yours", "example": "http://box.local:80",
            "auth": { "session": { "path": "login", "form": { "password": "{key}" }, "cookie": ["SID", "seal"] } },
            "fields": [{ "type": "secret", "id": "key", "title": "Password" }] }],
        "asks": {
            "now": { "every": 5, "get": { "now": "api/now" } },
            "past": { "every": 60, "earlier": 300, "get": { "all": "api/past" } },
            "more": { "every": 60, "earlier": 3600, "get": { "all": "api/more" } }
        },
        "values": {
            "load": { "label": "Load", "unit": "%", "max": 100, "history": true },
            "plain": { "label": "Plain" },
            "disks": { "label": "Disks", "type": "list", "key": "id",
                "fields": { "id": { "label": "Id", "type": "id" }, "used": { "label": "Used", "history": true } } }
        }
    });
    let past = json!({ "load": [[1767225900000_u64, 15], [1767225600000_u64, null]], "disks.sda.used": [[1767225600000_u64, 3]] });
    (plugin, past)
}

fn check(name: &str, (plugin, past): (Value, Value), needs: Option<&str>) -> Report {
    let root = Scratch::new(name);
    let folder = create(Kind::Plugin, "acme.box", &root.0).expect("a package");
    for own in ["widgets", "screens"] {
        let _ = fs::remove_dir_all(folder.join(own));
    }
    crate::change(&folder.join("sidegrid.json"), |doc| match needs {
        Some(needs) => doc["needs"] = json!({ "sidegrid": needs }),
        None => doc["needs"] = json!({}),
    });
    let answers = json!({ "answers": { "api/now": { "load": 5 }, "api/past": past, "api/more": { "load": [] } } });
    for (file, text) in [
        ("plugin/plugin.json", plugin.to_string()),
        ("dev/answer.json", answers.to_string()),
        ("plugin/plugin.js", SCRIPT.into()),
    ] {
        fs::write(folder.join(file), text).expect("written");
    }
    check_package(&folder, &Setup::new(helper()))
}

#[test]
fn several_cookies_and_older_readings_are_read_and_say_what_they_need() {
    let this = VERSION.split('-').next();
    let report = check("earlier", good(), this);
    assert_eq!(report.errors(), 0, "{}", report.to_text());
    let report = check("earlier-needs", good(), Some("2026.1229.2"));
    let needs = report.findings.iter().filter(|f| f.at == "needs.sidegrid");
    let needs: String = needs.map(|f| f.problem.as_str()).collect();
    assert!(
        needs.contains("\"cookie\"") && needs.contains("\"earlier\""),
        "{needs}"
    );
}

#[test]
fn what_does_not_fit_is_said() {
    type Change = fn(&mut Value, &mut Value);
    let cases: [(&str, Change); 10] = [
        ("is named twice", |plugin, _| {
            plugin["connections"][0]["auth"]["session"]["cookie"] = json!(["SID", "SID"]);
        }),
        ("cookie", |plugin, _| {
            let many: Vec<_> = (0..9).map(|n| format!("c{n}")).collect();
            plugin["connections"][0]["auth"]["session"]["cookie"] = json!(many);
        }),
        ("is done only once", |plugin, _| {
            plugin["asks"]["now"]["after"] = "past".into();
        }),
        ("it can't have \"watches\"", |plugin, _| {
            plugin["asks"]["past"]["watches"] = json!(["disks.*"]);
        }),
        ("no value keeps any", |plugin, _| {
            plugin["values"]["load"]["history"] = false.into();
            plugin["values"]["disks"]["fields"]["used"]["history"] = false.into();
        }),
        ("which keeps none", |_, past| *past = json!({ "plain": [] })),
        ("isn't a list of [time, number]", |_, past| {
            *past = json!({ "load": [1, 2] });
        }),
        ("only the first to come", |plugin, _| {
            plugin["asks"]["more"]["get"]["all"] = "api/past".into();
        }),
        ("invalid timestamp", |_, past| {
            *past = json!({ "load": [[1_767_225_600, 2]] });
        }),
        ("expected number", |_, past| {
            *past = json!({ "load": [[1_767_225_600_000_u64, "2"]] });
        }),
    ];
    for (says, change) in cases {
        let (mut plugin, mut past) = good();
        change(&mut plugin, &mut past);
        let report = check("earlier-wrong", (plugin, past), VERSION.split('-').next());
        let text = report.to_text();
        assert!(report.errors() > 0 && text.contains(says), "{says}: {text}");
    }
}
