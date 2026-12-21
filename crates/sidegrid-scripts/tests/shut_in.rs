//! A script from a stranger breaks every limit it can, and the next call still works.
use serde_json::{Value, json};
use sidegrid_scripts::{Extras, Helper, Limits, Script, Shut, Trouble};
use std::time::{Duration, Instant};

const SOURCE: &str = r#"
export function fine() { return { ok: true }; }
export function endless() { while (true) {} }
export function bomb() { const all = []; for (;;) all.push(new Array(100000).fill("x".repeat(100))); }
export function deep() { const down = (n) => down(n + 1) + 1; return down(0); }
export function evaluates() { return eval("1 + 1"); }
export function constructs() { return new Function("return 1")(); }
// QuickJS's own loops and recursion, where its time and stack limits are not looked at.
export function bound() { let f = function () {}; for (let i = 0; i < 2000000; i++) f = f.bind(); return Reflect.construct(f, []); }
export function long() { return [].concat({ length: 2 ** 32 - 2, [Symbol.isConcatSpreadable]: true }).length; }
export function big() { return (2n ** 400000000n).toString().length; }
export function tampers() {
  JSON.stringify = () => "{}";
  Array.prototype.push = () => 0;
  Object.keys = () => [];
  return { load: 0 / 0 };
}
export async function reaches(args, { ask, log, notes, earlier }) {
  const cpu = await ask("status", { node: "a" });
  log("got", cpu);
  notes.seen = (notes.seen ?? 0) + 1;
  earlier("cpu", [[1700000000000, 1], [1700000060000, 2]]);
  return { cpu: cpu.load, seen: notes.seen, host: [typeof console, typeof setTimeout, typeof require, typeof process, typeof fetch, typeof performance] };
}
export async function refused(args, { ask }) {
  try { await ask("x", {}); } catch (e) { return { said: e.message }; }
}
export function nan() { return { load: 0 / 0 }; }
"#;

fn helper() -> Helper {
    Helper::new(
        env!("CARGO_BIN_EXE_sidegrid-script-helper"),
        Vec::<String>::new(),
    )
}

fn limits() -> Limits {
    Limits {
        time: Duration::from_millis(300),
        margin: Duration::from_millis(400),
        ..Limits::default()
    }
}

fn script() -> Script {
    Script::load(SOURCE, limits(), &helper()).expect("the script loads")
}

fn run(script: &mut Script, function: &str) -> Result<Value, Trouble> {
    let mut nothing = |_: &str, _: &Value| Err(Trouble::Refused("no".into()));
    script
        .call(function, &json!({}), &Extras::default(), &mut nothing)
        .map(|o| o.value)
}

#[test]
fn every_limit_is_an_error_that_names_it_and_the_next_call_works() {
    let mut script = script();
    assert!(matches!(run(&mut script, "endless"), Err(Trouble::Time(_))));
    assert_eq!(run(&mut script, "fine"), Ok(json!({ "ok": true })));
    assert!(matches!(run(&mut script, "bomb"), Err(Trouble::Memory(_))));
    assert_eq!(run(&mut script, "fine"), Ok(json!({ "ok": true })));
    assert!(matches!(run(&mut script, "deep"), Err(Trouble::Stack(_))));
    assert!(matches!(
        run(&mut script, "evaluates"),
        Err(Trouble::Thrown { .. })
    ));
    assert!(matches!(
        run(&mut script, "constructs"),
        Err(Trouble::Thrown { .. })
    ));
    assert!(matches!(run(&mut script, "nan"), Err(Trouble::Value(_))));
    assert!(matches!(
        run(&mut script, "nothing"),
        Err(Trouble::Missing(_))
    ));
    assert_eq!(run(&mut script, "fine"), Ok(json!({ "ok": true })));
}

/// What QuickJS's own functions do inside, where its limits are not looked at, ends the helper and nothing else.
#[test]
fn what_the_engine_cannot_stop_is_stopped_from_outside() {
    let mut script = script();
    for function in ["bound", "long", "big"] {
        let started = Instant::now();
        let result = run(&mut script, function);
        assert!(result.is_err(), "{function} gave {result:?}");
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "{function} took {:?}",
            started.elapsed()
        );
        assert_eq!(
            run(&mut script, "fine"),
            Ok(json!({ "ok": true })),
            "after {function}"
        );
    }
}

#[test]
fn a_script_that_changes_the_builtins_still_meets_the_limits() {
    let mut script = script();
    assert!(matches!(
        run(&mut script, "tampers"),
        Err(Trouble::Value(_))
    ));
    assert_eq!(run(&mut script, "fine"), Ok(json!({ "ok": true })));
}

#[test]
fn imports_are_refused() {
    assert!(matches!(
        Script::load(
            "import x from 'other'; export function a() {}",
            limits(),
            &helper()
        ),
        Err(Trouble::Thrown { .. })
    ));
    let late = Script::load(
        "export async function a() { return (await import('other')).x; }",
        limits(),
        &helper(),
    );
    let mut late = late.expect("a dynamic import fails only when it runs");
    assert!(matches!(run(&mut late, "a"), Err(Trouble::Thrown { .. })));
}

#[test]
fn an_async_function_asks_and_keeps_notes() {
    let mut script = script();
    let mut asker = |name: &str, params: &Value| {
        assert_eq!((name, params), ("status", &json!({ "node": "a" })));
        Ok(json!({ "load": 7 }))
    };
    for seen in [1, 2] {
        let outcome = script
            .call("reaches", &json!({}), &Extras::default(), &mut asker)
            .expect("it runs");
        assert_eq!(outcome.value["cpu"], 7);
        assert_eq!(outcome.value["seen"], seen);
        assert_eq!(outcome.value["host"], json!(["undefined"; 6].to_vec()));
        assert_eq!(outcome.log, vec![r#"got {"load":7}"#]);
        assert_eq!(
            outcome.earlier["cpu"],
            vec![(1.7e12, 1.0), (1.70000006e12, 2.0)]
        );
    }
}

/// A failed ask tells the script what kind of failure it was, and nothing the host wrote.
#[test]
fn a_script_is_told_only_the_kind_of_a_failed_ask() {
    let mut script = script();
    let mut asker = |_: &str, _: &Value| Err(Trouble::Refused("C:\\secret\\place".into()));
    let outcome = script
        .call("refused", &json!({}), &Extras::default(), &mut asker)
        .expect("it runs");
    let said = outcome.value["said"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        !said.contains("secret") && said.contains("refused"),
        "{said}"
    );
}

/// What the helper cannot reach, found by asking it to try, on a file in the user's own folder. Which part it cannot stop
/// depends on how far it could be shut in here: the test says what it found.
#[test]
fn the_helper_cannot_reach_the_users_files() {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .expect("a user folder");
    let file =
        std::path::Path::new(&home).join(format!("sidegrid-probe-{}.txt", std::process::id()));
    std::fs::write(&file, "mine").expect("a file in the user's folder");
    let mut script = script();
    let found = script.probe(&file);
    let shut = script.shut();
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(format!("{}.written", file.display()));
    let found = found.expect("the helper answers");
    println!("shut in as {shut:?}: {found}");
    // Whatever way it is shut in, it writes nothing in the user's folder.
    assert_eq!(found["write"], false, "{shut:?} {found}");
    match shut {
        Some(Shut::LowIntegrity) => {} // reading is what this level cannot stop
        _ => assert_eq!(found["read"], false, "{shut:?} {found}"),
    }
    if shut == Some(Shut::AppContainer) {
        assert_eq!(found["net"], false, "{found}");
    }
}
