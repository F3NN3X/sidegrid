//! `sidegrid check --values` shows what a plugin gives for its saved answers.
use serde_json::Value;
use std::path::Path;
use std::process::{Command, Output};

#[test]
fn what_a_plugin_gives_is_shown_as_text_and_as_json() {
    let package = "../sidegrid-formats/tests/fixtures/packages/f3nn3x.everything";
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join(package);
    let check = |more: &[&str]| -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sidegrid-cli"));
        command.arg("check").arg(&package).args(more);
        command.output().expect("it runs")
    };
    let text = String::from_utf8(check(&["--values"]).stdout).expect("text");
    assert!(
        text.starts_with("What the plugin gives for dev/answer"),
        "{text}"
    );
    let json: Value = serde_json::from_slice(&check(&["--values", "--json"]).stdout).expect("JSON");
    let examples = json["examples"].as_array().expect("a list");
    let values = |one: &Value| one["values"].as_object().map_or(0, |all| all.len());
    assert!(!examples.is_empty() && examples.iter().all(|one| values(one) > 0));
    assert!(json["findings"].is_array());
    let usual: Value = serde_json::from_slice(&check(&["--json"]).stdout).expect("JSON");
    assert!(usual.get("examples").is_none(), "only when it is asked for");
}
