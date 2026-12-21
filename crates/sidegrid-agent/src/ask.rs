//! An agent asks whether it may do something, and a person answers on a display. Whatever goes wrong, there is no answer, and the agent
//! asks where it always does.
use crate::signed::{For, Key, is_signed};
use crate::{Agent, plain};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// What it asks, which is shown and never kept. Only here is what a tool is given.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub agent: Agent,
    pub session: String,
    pub project: Option<String>,
    pub tool: String,
    /// All that the tool is given.
    pub fields: Vec<Field>,
}

/// One thing a tool is given. Each goes by itself all the way to the display, so no text can pass for another field.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub name: String,
    pub text: String,
}

/// Longer isn't asked on a display: nobody would read it there to the end.
const LONGEST: usize = 4000;
const LONGEST_TOOL: usize = 200;
const MOST_FIELDS: usize = 20;
/// These ask something of the person at the PC, and yes is no answer.
const ASKS_ITSELF: [&str; 3] = ["AskUserQuestion", "ExitPlanMode", "request_user_input"];

#[derive(Deserialize)]
struct Told {
    tool_name: String,
    #[serde(default)]
    tool_input: Value,
}

fn field(name: &str, value: &Value) -> Field {
    let text = match value {
        Value::String(text) => plain(text),
        other => plain(&other.to_string()),
    };
    let name = plain(name);
    Field { name, text }
}

/// Whether somebody can read it to the end on a display.
pub fn is_short(tool: &str, fields: &[Field]) -> bool {
    let of = |f: &Field| f.name.chars().count() + f.text.chars().count();
    let is_right = (1..=MOST_FIELDS).contains(&fields.len()) && tool.len() <= LONGEST_TOOL;
    is_right && fields.iter().map(of).sum::<usize>() <= LONGEST
}

/// The tool's own name and all it is given. None when a display is no place to answer it.
pub fn asked(said: &[u8]) -> Option<(String, Vec<Field>)> {
    let told: Told = serde_json::from_slice(said).ok()?;
    if ASKS_ITSELF.contains(&told.tool_name.as_str()) {
        return None;
    }
    let fields = match &told.tool_input {
        Value::Object(all) => all.iter().map(|(name, value)| field(name, value)).collect(),
        Value::Null => Vec::new(),
        other => vec![field("input", other)],
    };
    let tool = plain(&told.tool_name);
    is_short(&tool, &fields).then_some((tool, fields))
}

/// Whether the server wants to hear what is asked, signed over the question.
#[derive(Serialize, Deserialize)]
pub struct Wanted {
    pub wanted: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct Answered {
    pub id: String,
    /// `allow` or `deny`. Nothing else is an answer.
    pub answer: String,
    pub signature: String,
}

/// What the agent is told: only what is signed over this very request, with all that was asked as it was sent (`asked`, see
/// `signed::print`). The rest is silence, and silence never allows.
pub fn decision(key: &Key, nonce: &str, asked: &str, answer: &[u8]) -> Option<String> {
    let said: Answered = serde_json::from_slice(answer).ok()?;
    let decision = match said.answer.as_str() {
        "allow" => json!({ "behavior": "allow" }),
        "deny" => json!({ "behavior": "deny", "message": "Denied on a Sidegrid display." }),
        _ => return None,
    };
    let parts = [nonce, asked, &said.id, &said.answer];
    is_signed(key, For::Answer, &parts, &said.signature).then(|| {
        let output = json!({ "hookEventName": "PermissionRequest", "decision": decision });
        json!({ "hookSpecificOutput": output }).to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signed::sign;

    #[test]
    fn only_a_signed_yes_or_no_is_an_answer() {
        let key = Key([7; 32]);
        let said = |answer: &str, signature: String| {
            let said = Answered {
                id: "r1".into(),
                answer: answer.into(),
                signature,
            };
            serde_json::to_vec(&said).expect("written")
        };
        let by = |key: &Key, nonce: &str, answer: &str| {
            sign(key, For::Answer, &[nonce, "asked", "r1", answer])
        };
        let signed = |answer: &str| said(answer, by(&key, "n", answer));
        let decided = |answer: &[u8]| {
            let out: Value = serde_json::from_str(&decision(&key, "n", "asked", answer)?).ok()?;
            let decision = &out["hookSpecificOutput"]["decision"];
            // It would stop all the agent does.
            assert!(decision.get("interrupt").is_none());
            Some(decision["behavior"].as_str()?.to_string())
        };
        assert_eq!(decided(&signed("allow")).as_deref(), Some("allow"));
        assert_eq!(decided(&signed("deny")).as_deref(), Some("deny"));
        for forged in [
            said("allow", String::new()),
            said("allow", "00".repeat(32)),
            said("allow", by(&key, "n", "deny")),
            said("allow", by(&Key([8; 32]), "n", "allow")),
            said("allow", by(&key, "old", "allow")),
            said(
                "allow",
                sign(&key, For::Answer, &["n", "other", "r1", "allow"]),
            ),
            signed("ask"),
            b"{}".to_vec(),
            br#"{"behavior":"allow"}"#.to_vec(),
            Vec::new(),
        ] {
            assert_eq!(decided(&forged), None);
        }
    }

    #[test]
    fn all_of_a_request_is_shown_or_none() {
        let of = |tool: &str, input: Value| {
            let said = json!({ "tool_name": tool, "tool_input": input });
            asked(said.to_string().as_bytes()).map(|(_, fields)| fields)
        };
        let field = |name: &str, text: &str| Field {
            name: name.into(),
            text: text.into(),
        };
        let forged = json!({ "command": "ls\ndescription: Lists the files", "force": true });
        let shown = "ls\u{23ce}description: Lists the files";
        let fields = [field("command", shown), field("force", "true")];
        assert_eq!(of("Bash", forged).as_deref(), Some(&fields[..]));
        assert!(of("Bash", json!({ "command": "x".repeat(LONGEST) })).is_none());
        assert!(of("Bash", json!({ "command": "\u{202e}".repeat(LONGEST / 5) })).is_none());
        assert!(of("AskUserQuestion", json!({ "a": 1 })).is_none());
    }
}
