//! What Claude Code gives the line below its prompt: how full a session is, what it cost, and the limits of the plan.
use crate::event::model;
use crate::home::short;
use crate::signed;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Numbers {
    pub session: String,
    pub at: u64,
    pub model: Option<String>,
    /// How full it is, in percent.
    pub context: Option<f64>,
    /// In dollars.
    pub cost: Option<f64>,
    /// None when it doesn't say them, which is not the same as no limits.
    pub limits: Option<Vec<Limit>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limit {
    pub name: String,
    /// In percent.
    pub used: f64,
    /// In ms.
    pub resets: Option<u64>,
}

/// `five_hour`, `seven_day` and `seven_day_opus` as they are shown.
pub fn window(key: &str) -> String {
    let named = |rest: &str| short(&rest.trim_start_matches('_').replace('_', " "));
    match (key.strip_prefix("five_hour"), key.strip_prefix("seven_day")) {
        (Some(""), _) => "5 hours".into(),
        (_, Some("")) => "Week".into(),
        (_, Some(rest)) => format!("Week, {}", named(rest)),
        _ => named(key),
    }
}

fn number(value: &Value) -> Option<f64> {
    value.as_f64().filter(|n| n.is_finite() && *n >= 0.0)
}

fn limits(said: &Value) -> Option<Vec<Limit>> {
    let all = said.get("rate_limits")?.as_object()?;
    let one = |(key, limit): (&String, &Value)| {
        let resets = limit.get("resets_at").and_then(number);
        Some(Limit {
            name: window(key),
            used: number(limit.get("used_percentage")?)?,
            resets: resets.filter(|s| *s > 0.0).map(|s| (s * 1000.0) as u64),
        })
    };
    Some(all.iter().filter_map(one).take(8).collect())
}

pub fn numbers(said: &[u8], at: u64) -> Option<Numbers> {
    let said: Value = serde_json::from_slice(said).ok()?;
    let name = |at: &str| said.pointer(at).and_then(Value::as_str);
    let number = |at: &str| said.pointer(at).and_then(number);
    Some(Numbers {
        session: signed::name_of(name("/session_id")?),
        at,
        model: name("/model/id")
            .or_else(|| name("/model/display_name"))
            .and_then(model),
        context: number("/context_window/used_percentage"),
        cost: number("/cost/total_cost_usd"),
        limits: limits(&said),
    })
}

#[test]
fn only_the_numbers_of_the_line_below_the_prompt() {
    let said = serde_json::json!({
        "session_id": "s", "transcript_path": "C:/secret", "cwd": "C:/secret",
        "model": { "id": "claude-opus-5-20260101", "display_name": "Opus" },
        "context_window": { "used_percentage": 42 }, "cost": { "total_cost_usd": 1.5 },
        "rate_limits": {
            "five_hour": { "used_percentage": 12.5, "resets_at": 1_800_000_000 },
            "seven_day_opus": { "used_percentage": 80 },
        },
    });
    let numbers = numbers(said.to_string().as_bytes(), 7).expect("some");
    let out = serde_json::to_string(&numbers).expect("written");
    assert!(!out.contains("secret"), "{out}");
    assert_eq!((numbers.context, numbers.cost), (Some(42.0), Some(1.5)));
    let limits = numbers.limits.expect("said");
    assert_eq!(limits[0].resets, Some(1_800_000_000_000));
    assert_eq!(limits[1].name, "Week, opus");
}
