//! A script from a stranger breaks every limit it can, and the next call still works.
use serde_json::{Value, json};
use sidegrid_scripts::{Extras, Limits, Script, Trouble};
use std::time::Duration;

const SOURCE: &str = r#"
export function fine() { return { ok: true }; }
export function endless() { while (true) {} }
export function bomb() { const all = []; for (;;) all.push(new Array(100000).fill("x".repeat(100))); }
export function deep() { const down = (n) => down(n + 1) + 1; return down(0); }
export function evaluates() { return eval("1 + 1"); }
export function constructs() { return new Function("return 1")(); }
export async function reaches(args, { ask, log, notes, earlier }) {
  const cpu = await ask("status", { node: "a" });
  log("got", cpu);
  notes.seen = (notes.seen ?? 0) + 1;
  earlier("cpu", [[1700000000000, 1], [1700000060000, 2]]);
  return { cpu: cpu.load, seen: notes.seen, host: [typeof console, typeof setTimeout, typeof require, typeof process, typeof fetch, typeof performance] };
}
export function nan() { return { load: 0 / 0 }; }
"#;

fn script() -> Script {
    let limits = Limits {
        time: Duration::from_millis(200),
        ..Limits::default()
    };
    Script::load(SOURCE, limits).expect("the script loads")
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
    assert_eq!(run(&mut script, "fine"), Ok(json!({ "ok": true })));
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

#[test]
fn imports_are_refused() {
    let limits = Limits::default();
    assert!(matches!(
        Script::load("import x from 'other'; export function a() {}", limits),
        Err(Trouble::Thrown { .. })
    ));
    let late = Script::load(
        "export async function a() { return (await import('other')).x; }",
        limits,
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
