//! Claude's limits, asked for from Anthropic itself with the login that Claude Code keeps, once the user has switched that on. The
//! login is read each time it is needed, held for that one request, and goes to that one address. It is never written, kept or renewed
//! here: when it has run out, Claude Code has to be used once.
use super::files;
use crate::connection::Secret;
use crate::net::Net;
use crate::net::service::Ask;
use serde::Deserialize;
use serde_json::Value;
use sidegrid_agent::numbers::{Limit, window};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::time::Instant;
use url::Url;

/// What Claude Code's own `/usage` asks. No document of Anthropic's says so, only issues at anthropics/claude-code (30930, 31021 and
/// 31637). So whatever isn't as expected is no answer.
const URL: &str = "https://api.anthropic.com/api/oauth/usage";
const WITH_LOGIN: (&str, &str) = ("anthropic-beta", "oauth-2025-04-20");
/// The limits that are shown. The answer has more, some under names that say nothing.
const WINDOWS: [&str; 4] = [
    "five_hour",
    "seven_day",
    "seven_day_opus",
    "seven_day_sonnet",
];
/// Neither the file nor the answer is ever larger.
const LARGEST: usize = 64 * 1024;

/// How often it is asked at most, and the longest wait after failures.
const EVERY: Duration = Duration::from_secs(5 * 60);
const LONGEST: Duration = Duration::from_secs(60 * 60);
/// How soon the file is looked at again when it has no login that can be used.
const LOOK: Duration = Duration::from_secs(60);

const NO_LOGIN: &str = "Claude Code has no login of a Claude account on this PC, so its limits can't be asked for. Sign in there first.";
const USE_IT: &str = "Claude Code's login has run out. Use Claude Code once: it renews the login, and then the limits are asked for again.";
const NOT_THIS: &str = "Anthropic doesn't tell the limits for the login that Claude Code has.";
const OTHER_FORM: &str = "Anthropic's answer about the limits has another form than Sidegrid knows, so none of it is shown.";

/// Where Claude Code keeps its login.
pub fn file(home: &Path) -> PathBuf {
    home.join(".claude").join(".credentials.json")
}

/// Why there are no limits, in a sentence.
#[derive(Debug, PartialEq)]
pub enum Not {
    /// Nothing was asked: there is no login that can be used.
    Login(&'static str),
    /// It didn't work this time. What is known already stays.
    Now(String),
    /// What is known already can't be right any more.
    Never(&'static str),
    /// The same, and it is over as soon as the user has signed in: it is asked again soon, however often that was so.
    SignedOut(&'static str),
}

impl Not {
    /// Whether what is known already can't be right any more: of an answer that says so, and of an account that isn't signed in.
    pub fn is_over(&self) -> bool {
        matches!(
            self,
            Self::Never(_) | Self::SignedOut(_) | Self::Login(NO_LOGIN)
        )
    }

    pub fn say(&self) -> &str {
        match self {
            Self::Login(say) | Self::Never(say) | Self::SignedOut(say) => say,
            Self::Now(say) => say,
        }
    }
}

/// Of all that is in the file, this is read.
#[derive(Deserialize)]
struct Written {
    #[serde(rename = "claudeAiOauth")]
    login: Option<Login>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Login {
    access_token: Secret,
    /// In ms.
    expires_at: Option<f64>,
}

fn login(home: &Path, now: u64) -> Result<Secret, Not> {
    let file = file(home);
    // Not through a link, as with all that is read of the agents.
    let all = files::within(home, file.parent().unwrap_or(home), 0);
    let mut all = all.into_iter();
    let found = all.find(|f| f.path == file && f.size <= LARGEST as u64);
    let read = found.and_then(|_| std::fs::read(&file).ok());
    let written = read.and_then(|bytes| serde_json::from_slice::<Written>(&bytes).ok());
    let login = written.and_then(|w| w.login);
    let login = login.filter(|l| !l.access_token.expose().is_empty());
    let login = login.ok_or(Not::Login(NO_LOGIN))?;
    match login.expires_at {
        Some(at) if at <= now as f64 => Err(Not::Login(USE_IT)),
        _ => Ok(login.access_token),
    }
}

/// None when it isn't a limit as we know them.
fn limit(key: &str, said: &Value) -> Option<Limit> {
    let used = said.get("utilization")?.as_f64()?;
    let resets = match said.get("resets_at")? {
        Value::Null => None,
        at => {
            let at: jiff::Timestamp = at.as_str()?.parse().ok()?;
            Some(u64::try_from(at.as_millisecond()).ok()?)
        }
    };
    (0.0..=100.0).contains(&used).then(|| Limit {
        name: window(key),
        used,
        resets,
    })
}

/// None when any of it has another form: then it isn't sure what the rest means either.
fn limits(said: &Value) -> Option<Vec<Limit>> {
    let all = said.as_object()?;
    // These two are always named, also for a plan that hasn't got them.
    all.get("five_hour").and(all.get("seven_day"))?;
    let there = WINDOWS.iter().filter_map(|key| Some((key, all.get(*key)?)));
    let there = there.filter(|(_, said)| !said.is_null());
    there.map(|(key, said)| limit(key, said)).collect()
}

/// Asks once.
pub async fn ask(net: &Net, home: PathBuf, now: u64) -> Result<Vec<Limit>, Not> {
    let login = tokio::task::spawn_blocking(move || login(&home, now)).await;
    let login = login.unwrap_or(Err(Not::Login(NO_LOGIN)))?;
    let bearer = format!("Bearer {}", login.expose());
    let url = Url::parse(URL).map_err(|_| Not::Never(OTHER_FORM))?;
    let ask = Ask {
        headers: &[("Authorization", &bearer), WITH_LOGIN],
        largest: LARGEST,
        ..Ask::of(url)
    };
    let said = net.service(&ask).await.map_err(|fail| {
        let say = "Anthropic can't be asked for the limits now";
        Not::Now(format!("{say} ({fail}). It is tried again later."))
    })?;
    match said.status {
        200 => limits(&said.json()).ok_or(Not::Never(OTHER_FORM)),
        401 => Err(Not::SignedOut(USE_IT)),
        403 => Err(Not::Never(NOT_THIS)),
        status => {
            let say = "Anthropic answers with an error when it is asked for the limits";
            Err(Not::Now(format!(
                "{say} ({status}). It is tried again later."
            )))
        }
    }
}

/// When it can be asked again. It goes on while this is switched off, so switching it never has it asked more often.
#[derive(Default)]
pub struct Turn {
    not_before: Option<Instant>,
    failures: u32,
}

impl Turn {
    pub fn is_now(&self) -> bool {
        self.not_before.is_none_or(|at| at <= Instant::now())
    }

    /// It is asked now.
    pub fn begin(&mut self) {
        self.not_before = Some(Instant::now() + EVERY);
    }

    pub fn end(&mut self, said: &Result<Vec<Limit>, Not>) {
        let wait = match said {
            Ok(_) => {
                self.failures = 0;
                EVERY
            }
            Err(Not::Login(_)) => LOOK,
            Err(Not::SignedOut(_)) => EVERY,
            Err(_) => {
                self.failures = (self.failures + 1).min(8);
                (EVERY * 2u32.pow(self.failures)).min(LONGEST)
            }
        };
        self.not_before = Some(Instant::now() + wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_answer_of_another_form_is_none() {
        let window = |used: Value| json!({ "utilization": used, "resets_at": "2099-01-01T00:00:00.5+00:00" });
        let of = |five: Value, opus: Value| {
            let all = json!({ "five_hour": five, "seven_day": null, "seven_day_opus": opus, "extra_usage": 7 });
            limits(&all)
        };
        let right = of(
            window(json!(42.5)),
            json!({ "utilization": 3, "resets_at": null }),
        );
        let right = right.expect("known").into_iter();
        let shown: Vec<_> = right.map(|l| (l.name, l.used, l.resets)).collect();
        let at = Some(4_070_908_800_500);
        assert_eq!(
            shown,
            [
                ("5 hours".to_string(), 42.5, at),
                ("Week, opus".into(), 3.0, None)
            ]
        );
        assert_eq!(of(Value::Null, Value::Null), Some(Vec::new()), "no limits");
        for other in [
            window(json!("42")),
            window(json!(4200)),
            window(json!(-1)),
            window(Value::Null),
            json!({ "utilization": 42, "resets_at": 5 }),
            json!({ "used": 42, "resets_at": null }),
        ] {
            assert_eq!(of(other, Value::Null), None);
        }
        assert_eq!(limits(&json!({ "limits": [] })), None);
    }

    #[tokio::test(start_paused = true)]
    async fn it_is_asked_less_often_after_a_failure() {
        let mut turn = Turn::default();
        let mut waits = |said: Result<Vec<Limit>, Not>| {
            turn.end(&said);
            turn.not_before.expect("set") - Instant::now()
        };
        let failed = || Err(Not::Now("HTTP 429".into()));
        assert_eq!(waits(Ok(Vec::new())), EVERY);
        assert_eq!(waits(failed()), EVERY * 2);
        assert_eq!(waits(failed()), EVERY * 4);
        assert_eq!(waits(Err(Not::SignedOut(USE_IT))), EVERY);
        assert_eq!(waits(Err(Not::SignedOut(USE_IT))), EVERY);
        assert_eq!((0..9).map(|_| waits(failed())).last(), Some(LONGEST));
        assert_eq!(waits(Ok(Vec::new())), EVERY);
    }
}
