//! What an agent did, cut down to what Sidegrid keeps. It happens in the program the agent starts, so nothing else ever leaves it.
use crate::home::{project, short};
use crate::{Agent, signed};
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

/// What a session is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Now {
    Working,
    Waiting,
    Done,
    Error,
    Idle,
    /// The session is over.
    Gone,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub agent: Agent,
    /// Not the agent's own id, only something made of it.
    pub session: String,
    pub now: Now,
    /// When the agent started the program, in ms: two that run at once can arrive the wrong way round.
    pub at: u64,
    /// One that the agent started itself said it. What the session does follows from that only when it waited.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub below: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// What is read of the agent's own words. Everything else in them is passed over while they are read.
#[derive(Deserialize)]
struct Told {
    hook_event_name: String,
    session_id: String,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    tool_name: Option<String>,
    #[serde(default)]
    notification_type: Option<String>,
    #[serde(default)]
    model: Option<Model>,
    /// Why a session starts.
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    agent_id: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Model {
    Name(String),
    Other(IgnoredAny),
}

/// What a session does after this. None: it says nothing about that.
fn now(event: &str, notice: Option<&str>) -> Option<Now> {
    Some(match event {
        "SessionStart" | "Interrupt" => Now::Idle,
        "UserPromptSubmit" | "PreToolUse" | "PostToolUse" | "PostToolUseFailure" => Now::Working,
        "PermissionRequest" => Now::Waiting,
        "Notification" => match notice? {
            "permission_prompt" | "elicitation_dialog" | "agent_needs_input" => Now::Waiting,
            _ => return None,
        },
        "Stop" => Now::Done,
        "StopFailure" => Now::Error,
        "SessionEnd" => Now::Gone,
        _ => return None,
    })
}

/// A tool as it is shown: without the server it comes from.
fn tool(name: &str) -> String {
    let own = name.strip_prefix("mcp__").and_then(|n| n.split_once("__"));
    short(own.map_or(name, |(_, tool)| tool))
}

/// A model as it is shown: `claude-sonnet-5-20260101` is `sonnet-5`.
pub fn model(name: &str) -> Option<String> {
    let name = name.split('[').next().unwrap_or(name).trim();
    let name = name.rsplit('/').next().unwrap_or(name);
    let name = name.strip_prefix("claude-").unwrap_or(name);
    let is_date = |end: &str| end.len() == 8 && end.bytes().all(|b| b.is_ascii_digit());
    let plain = match name.rsplit_once('-') {
        Some((front, end)) if is_date(end) => front,
        _ => name,
    };
    // What an agent says itself, without a model.
    (!plain.is_empty() && !plain.starts_with('<')).then(|| short(plain))
}

/// None when it isn't about a session, or can't be read.
pub fn event(agent: Agent, said: &[u8], at: u64) -> Option<Event> {
    let told: Told = serde_json::from_slice(said).ok()?;
    let event = told.hook_event_name.as_str();
    let now = now(event, told.notification_type.as_deref())?;
    // It makes room in the middle of its work, and goes on.
    if now == Now::Idle && told.source.as_deref() == Some("compact") {
        return None;
    }
    let has_tool = matches!(event, "PreToolUse" | "PermissionRequest");
    let named = match told.model {
        Some(Model::Name(name)) => model(&name),
        Some(Model::Other(_)) | None => None,
    };
    Some(Event {
        agent,
        session: signed::name_of(&told.session_id),
        now,
        at,
        below: told.agent_id.is_some(),
        project: told.cwd.as_deref().and_then(project),
        tool: told.tool_name.filter(|_| has_tool).map(|name| tool(&name)),
        model: named,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn nothing_private_leaves_the_program() {
        let said = json!({
            "hook_event_name": "PreToolUse",
            "session_id": "session-of-somebody",
            "transcript_path": "C:/Users/someone/secret-path/x.jsonl",
            "cwd": "C:/Users/someone/secret-path/garden",
            "permission_mode": "secret-mode",
            "prompt": "secret-prompt",
            "tool_name": "mcp__secret-server__water",
            "tool_input": { "command": "secret-command" },
            "tool_response": "secret-answer",
            "last_assistant_message": "secret-words",
        });
        let event = event(Agent::Claude, said.to_string().as_bytes(), 5).expect("one");
        assert_eq!(event.project.as_deref(), Some("garden"));
        assert_eq!(event.tool.as_deref(), Some("water"));
        assert_eq!(event.now, Now::Working);
        let out = serde_json::to_string(&event).expect("written");
        for private in ["secret", "someone", "somebody"] {
            assert!(!out.contains(private), "{out}");
        }
    }

    #[test]
    fn a_model_by_its_short_name() {
        for (long, short) in [
            ("claude-sonnet-5-20260101", Some("sonnet-5")),
            ("claude-opus-5[1m]", Some("opus-5")),
            ("gpt-6-codex", Some("gpt-6-codex")),
            ("<synthetic>", None),
        ] {
            assert_eq!(model(long).as_deref(), short);
        }
    }
}
