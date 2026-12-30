//! Conditions, held to the cases that `web/engine/logic/condition.test.ts` holds too.
use serde_json::Value;
use sidegrid_logic::{Seen, Values, holds, names_in};
use std::collections::BTreeMap;

type Map = BTreeMap<String, Value>;

fn map(value: Option<&Value>) -> Option<Map> {
    Some(
        value?
            .as_object()?
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    )
}

#[test]
fn the_cases_both_languages_share() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../../../tests/cases/conditions.json")).unwrap();
    assert!(cases.len() > 50);
    let mut wrong = Vec::new();
    for case in &cases {
        let about = case["about"].as_str().unwrap();
        let when = serde_json::from_value(case["when"].clone()).unwrap();
        let values = map(case.get("values")).unwrap();
        let before = map(case.get("before"));
        let got = holds(&when, &values, before.as_ref().map(|b| b as &dyn Values));
        if got != case["is"].as_bool().unwrap() {
            wrong.push(about.to_string());
        }
        if let Some(names) = case.get("names") {
            let want: Vec<String> = serde_json::from_value(names.clone()).unwrap();
            if names_in(&when) != want {
                wrong.push(format!("{about} (names)"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn what_was_seen_is_only_what_was_known() {
    let values: Map = [
        ("a".to_string(), Value::from(1)),
        ("b".to_string(), Value::Null),
    ]
    .into();
    let seen = Seen::of(&["a".into(), "b".into(), "c".into()], &values);
    assert_eq!(seen.get("a"), Some(&Value::from(1)));
    assert_eq!(seen.get("b"), None);
    assert_eq!(seen.get("c"), None);
}

#[test]
fn what_is_compared_with_is_read_too() {
    let when = serde_json::from_value(serde_json::json!({ "any": [
        { "value": "a", "is": ["x", "{b.c}"] },
        { "value": "a", "not": "{d.e}" },
        { "value": "a", "has": "{f.g}" },
    ] }));
    assert_eq!(names_in(&when.unwrap()), ["a", "b.c", "d.e", "f.g"]);
}
