//! One line of Codex's own record of a session: its project, its model, how many tokens it took up to there, and the limits of the plan.
use super::tokens::{Parts, has};
use serde::Deserialize;
use serde::de::IgnoredAny;
use sidegrid_agent::numbers::Limit;

#[derive(Deserialize)]
struct Line {
    timestamp: jiff::Timestamp,
    #[serde(rename = "type")]
    kind: String,
    payload: Payload,
}

#[derive(Deserialize)]
struct Payload {
    #[serde(rename = "type")]
    kind: Option<String>,
    id: Option<String>,
    forked_from_id: Option<IgnoredAny>,
    cwd: Option<String>,
    model: Option<String>,
    info: Option<Info>,
    rate_limits: Option<Limits>,
}

#[derive(Deserialize)]
struct Info {
    /// Of the whole session.
    total_token_usage: Option<Tokens>,
    last_token_usage: Option<Tokens>,
}

/// What came from the cache is in `input_tokens` already, and what was thought in `output_tokens`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub struct Tokens {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    cached_input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    reasoning_output_tokens: u64,
}

impl Tokens {
    pub fn parts(self) -> Parts {
        let cache = self.cached_input_tokens.min(self.input_tokens);
        Parts {
            input: self.input_tokens - cache,
            output: self.output_tokens,
            cache,
        }
    }
}

#[derive(Deserialize)]
struct Limits {
    primary: Option<Window>,
    secondary: Option<Window>,
}

#[derive(Deserialize)]
struct Window {
    used_percent: f64,
    window_minutes: Option<f64>,
    resets_at: Option<f64>,
    resets_in_seconds: Option<f64>,
}

#[derive(Default)]
pub struct Told {
    pub at: jiff::Timestamp,
    pub folder: Option<String>,
    pub model: Option<String>,
    /// Which session begins here, and whether it goes on from another one.
    pub session: Option<String>,
    pub is_fork: bool,
    /// All tokens of the session so far, and those of the last answer.
    pub tokens: Option<Tokens>,
    pub last: Option<Tokens>,
    pub limits: Option<Vec<Limit>>,
}

const DAY: f64 = 24.0 * 60.0;

/// A limit is called by how many minutes it lasts.
pub fn named(minutes: Option<f64>) -> &'static str {
    match minutes {
        Some(m) if m <= 6.0 * 60.0 => "5 hours",
        Some(m) if m > 8.0 * DAY => "Month",
        _ => "Week",
    }
}

impl Window {
    fn limit(self, at: i64) -> Option<Limit> {
        let name = named(self.window_minutes);
        let within = |s: f64| at as f64 + s * 1000.0;
        let by_clock = self.resets_at.map(|s| s * 1000.0);
        let resets = by_clock.or(self.resets_in_seconds.map(within));
        let used = Some(self.used_percent).filter(|n| n.is_finite() && *n >= 0.0);
        Some(Limit {
            name: name.into(),
            used: used?,
            resets: resets.filter(|at| *at > 0.0).map(|at| at as u64),
        })
    }
}

/// Whether a line has something for us. It is looked at before the line is read: the others can be long, and are none of our business.
pub fn may_have(line: &[u8]) -> bool {
    let words: [&[u8]; 3] = [b"\"token_count\"", b"\"turn_context\"", b"\"session_meta\""];
    // It says what it is at its beginning.
    let front = &line[..line.len().min(400)];
    words.iter().any(|word| has(front, word))
}

pub fn told(line: &[u8]) -> Option<Told> {
    let Line {
        timestamp,
        kind,
        payload,
    } = serde_json::from_slice(line).ok()?;
    let told = Told {
        at: timestamp,
        ..Told::default()
    };
    match (kind.as_str(), payload.kind.as_deref()) {
        ("session_meta", _) => Some(Told {
            folder: payload.cwd,
            model: payload.model,
            session: payload.id,
            is_fork: payload.forked_from_id.is_some(),
            ..told
        }),
        ("turn_context", _) => Some(Told {
            folder: payload.cwd,
            model: payload.model,
            ..told
        }),
        ("event_msg", Some("token_count")) => {
            let info = payload.info;
            let (all, last) = info.map_or((None, None), |info| {
                (info.total_token_usage, info.last_token_usage)
            });
            let at = timestamp.as_millisecond();
            let limits = payload.rate_limits.map(|l| [l.primary, l.secondary]);
            let limits = limits.map(|l| l.into_iter().flatten().filter_map(|w| w.limit(at)));
            Some(Told {
                tokens: all,
                last,
                limits: limits.map(Iterator::collect),
                ..told
            })
        }
        _ => None,
    }
}
