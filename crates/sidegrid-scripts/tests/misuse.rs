//! A helper that a script has taken over, and that does not keep to what is asked of it.
#![cfg(windows)]
use crate::common;

use common::helper;
use serde_json::{Value, json};
use sidegrid_scripts::{Extras, Helper, Limits, Script, Trouble, probe, remove_container};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const FINE: &str = "export function fine() { return 1; }";

fn limits() -> Limits {
    Limits {
        time: Duration::from_millis(300),
        margin: Duration::from_millis(400),
        ..Limits::default()
    }
}

/// Looks at the helper until it is ended, and gives the reason.
fn ended(script: &mut Script) -> String {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(20) {
        if let Err(why) = script.look() {
            return why.to_string();
        }
        std::thread::yield_now();
    }
    "it was not ended".into()
}

/// A helper that never reads cannot hold the host: what is sent is written from a thread of its own.
#[test]
fn a_helper_that_does_not_read_is_ended_at_its_deadline() {
    let source = format!("export function a() {{}} // {}", "x".repeat(200_000));
    let started = Instant::now();
    let limits = Limits {
        patience: Duration::from_secs(1),
        ..limits()
    };
    let result = Script::load(&source, limits, &helper("deaf", &["--deaf"]));
    assert!(
        matches!(&result, Err(Trouble::Helper(why)) if why.contains("did not answer within 1000 ms")),
        "{result:?}"
    );
    // Without that thread it would never end. On a busy PC the start of the helper alone takes seconds.
    assert!(started.elapsed() < Duration::from_secs(30));
}

/// On a PC with too much to do a helper gets no processor for longer than its script may run. That is no mistake of the script.
#[test]
fn a_helper_that_gets_no_processor_is_waited_for() {
    let mut script = Script::load(FINE, limits(), &helper("slow", &["--slow"])).expect("it loads");
    let mut nothing = |_: &str, _: &Value| Ok(Value::Null);
    let done = script.call("fine", &json!({}), &Extras::default(), &mut nothing);
    assert_eq!(done.map(|o| o.value), Ok(json!(1)));
}

/// A helper that asks on and never reads the answers does not have them pile up here.
#[test]
fn a_helper_that_asks_without_reading_is_ended_at_its_second_answer() {
    let greedy = helper("greedy", &["--greedy"]);
    let mut script = Script::load(FINE, limits(), &greedy).expect("it loads");
    let answer = Value::String("x".repeat(4 << 20));
    let mut answered = 0;
    let result = script.call("a", &json!({}), &Extras::default(), &mut |_, _| {
        answered += 1;
        Ok(answer.clone())
    });
    assert!(
        matches!(&result, Err(Trouble::Helper(why)) if why.contains("without reading")),
        "{answered} answers, {result:?}"
    );
    assert_eq!(answered, 2);
}

/// Between calls a helper says nothing and does nothing. One that does either is ended, and the next call has a new one.
#[test]
fn a_helper_that_goes_on_after_it_is_done_is_ended() {
    let mut script = Script::load(FINE, limits(), &helper("after", &[])).expect("it loads");
    let call = |script: &mut Script| {
        let mut nothing = |_: &str, _: &Value| Ok(Value::Null);
        script
            .call("fine", &json!({}), &Extras::default(), &mut nothing)
            .map(|o| o.value)
    };
    for (then, why) in [("talk", "nothing was asked"), ("work", "went on working")] {
        assert_eq!(call(&mut script), Ok(json!(1)));
        assert_eq!(script.look(), Ok(()));
        script.probe(&json!({ "then": then })).expect("it answers");
        let ended = ended(&mut script);
        assert!(ended.contains(why), "{then}: {ended}");
    }
    assert_eq!(call(&mut script), Ok(json!(1)));
}

const HOST: &str = "a host that does not end by itself";

/// The host is stopped without a chance to clean up, and the helper does not go by its pipes: the job ends it.
#[test]
fn a_helper_ends_with_the_host() {
    let mut host = Command::new(std::env::current_exe().expect("this program"))
        .args(["--exact", "misuse::a_host_for_the_test_above"])
        .args(["--ignored", "--nocapture"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the host starts");
    let mut lines = BufReader::new(host.stdout.take().expect("its output")).lines();
    let helper: Value = lines
        .find_map(|line| serde_json::from_str(line.ok()?.strip_prefix("helper ")?).ok())
        .expect("it says which its helper is");
    let id = u32::try_from(helper["process"].as_u64().expect("a number")).expect("an id");
    let runs = || !probe::rights_to_process(id).is_empty();
    let before = runs();
    host.kill().expect("the host ends");
    host.wait().expect("the host has ended");
    let started = Instant::now();
    while runs() && started.elapsed() < Duration::from_secs(10) {
        std::thread::yield_now();
    }
    let after = runs();
    if after {
        // So that this test leaves nothing behind when it fails.
        let _ = Command::new("taskkill")
            .args(["/F", "/PID", &id.to_string()])
            .output();
    }
    // What the host would have cleaned up. An app's own host finds it at a later start.
    remove_container(HOST).expect("its AppContainer can be removed");
    std::fs::remove_dir(helper["folder"].as_str().expect("a folder")).expect("it is empty");
    assert!(before && !after, "before: {before}, after: {after}");
}

#[test]
#[ignore = "the other half of a_helper_ends_with_the_host, which starts it"]
fn a_host_for_the_test_above() {
    let none: [&str; 0] = [];
    let helper = Helper::new(HOST, common::PROGRAM, none);
    let mut script = Script::load(FINE, limits(), &helper).expect("it loads");
    let found = script
        .probe(&json!({ "then": "stay" }))
        .expect("it answers");
    println!("\nhelper {found}");
    // Until it is stopped, or the test that started it has ended.
    let _ = std::io::stdin().read_line(&mut String::new());
}
