//! The alerts that go with a screen have nothing in them that is only the user's.
use super::given::{give, is_clean, screen, unpacked};
use super::*;

/// The alerts in the file, by their titles.
fn alerts(packages: &Packages, page: Option<&str>, which: Which) -> (Value, Vec<Value>) {
    let mut wanted = screen(page);
    wanted.alerts = Some(which);
    let (told, bytes) = give(packages, &wanted);
    let files = unpacked(&bytes);
    is_clean(&files);
    let (_, doc) = files
        .iter()
        .find(|(name, _)| name.ends_with("screen.json"))
        .expect("the screen");
    let doc: Value = serde_json::from_slice(doc).expect("JSON");
    let all = doc["alerts"].as_array().cloned().unwrap_or_default();
    (told, all)
}

#[test]
fn alerts_go_without_what_is_only_the_users() {
    let scratch = Scratch::new("alerts-given");
    let packages = scratch.open();
    let plugin = scratch.plugin();
    install(&packages, &plugin);
    install(&packages, &scratch.file(ID, "1.0.0", "cpu.load"));
    scratch.somebody();
    let one = |id: &str, title: &str, more: Value| {
        let mut alert = json!({ "id": id, "title": title, "severity": "info" });
        let (own, more) = (alert.as_object_mut(), more.as_object().cloned());
        own.expect("one").extend(more.unwrap_or_default());
        alert
    };
    let hot = json!({ "value": "cpu.temp", "above": 75 });
    let is_here = json!({ "value": "pc.name", "is": "TOWER-PC" });
    scratch.says("state/alerts.json", &json!({ "format": 1, "alerts": [
        one("anna", "Busy", json!({
            "when": { "value": "pkg.acme.nas.cellar.load", "above": 90 }, "text": "Oslo: {alert.value}",
            "screens": ["mine/other-screen", "mine/desk"], "highlight": ["n", "elsewhere"], "go": { "page": "two" }
        })),
        one("b", "Hot", json!({ "when": hot, "go": { "page": "two", "screen": "mine/other-screen" } })),
        one("c", "Message", json!({ "notice": { "apps": ["Private-channel"], "without": ["Anna"], "has": "invoice" } })),
        one("d", "Here", json!({ "when": is_here })),
        one("e", "Until here", json!({ "when": hot, "until": is_here })),
        one("f", "From Anna", json!({ "notice": { "has": "Anna in Oslo" } })),
        one("g", "Oslo", json!({ "when": "game.running", "screens": ["mine/other-screen"] })),
        one("i", "Lit", json!({ "when": hot, "highlight": ["n"] })),
        one("h", "Dial", json!({ "when": "pkg.acme.dial.main.load" }))
    ] }));
    let titles = |all: &[Value]| all.iter().map(|a| a["title"].clone()).collect::<Vec<_>>();
    // None unless they are asked for.
    let (_, bytes) = give(&packages, &screen(None));
    assert!(
        !unpacked(&bytes)
            .values()
            .any(|b| String::from_utf8_lossy(b).contains("\"alerts\""))
    );

    let (_, own) = alerts(&packages, None, Which::Own);
    assert_eq!(titles(&own), ["Busy", "Lit"]);
    let busy = &own[0];
    assert_eq!(busy["when"]["value"], "pkg.acme.nas.*.load");
    assert!(busy.get("text").is_none(), "{busy}");
    assert_eq!(
        (&busy["highlight"], &busy["go"]),
        (&json!(["n"]), &json!({ "page": "two" }))
    );
    assert_eq!(busy["screens"].as_array().map(Vec::len), Some(1));
    // Nothing else on this page needs the plugin, so what is about that would only keep others from opening it.
    let (told, own) = alerts(&packages, Some("two"), Which::Own);
    assert_eq!(titles(&own), ["Lit"]);
    assert!(told["left"].to_string().contains("The alert “Busy”"));
    assert!(alerts(&packages, Some("three"), Which::Own).1.is_empty());

    let (told, all) = alerts(&packages, None, Which::All);
    assert_eq!(titles(&all), ["Busy", "Hot", "Message", "Untitled", "Lit"]);
    assert!(all[1].get("go").is_none(), "that screen stays here");
    // What it looks for goes, and which programs doesn't. So it is off until somebody says.
    assert_eq!(
        (&all[2]["notice"], &all[2]["off"]),
        (&json!({ "has": "invoice" }), &json!(true))
    );
    let left = told["left"].to_string();
    for part in [
        "Alerts with excluded dependencies",
        "Here",
        "Until here",
        "From Anna",
        "The alert “Dial”",
    ] {
        assert!(left.contains(part), "{part}: {left}");
    }
    let inside = told["inside"].to_string();
    assert!(inside.contains("The alert “Message”"), "{inside}");
}
