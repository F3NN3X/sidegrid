//! What the server says: JSON, and one shape for everything that is refused or goes wrong.
use crate::logic::No;
use crate::store::{Refused, TOLD, disk};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use sidegrid_formats::types::{WireError, WireFinding, WireFindingLevel, WireProblem};
use sidegrid_formats::{Finding, Level};
use std::num::NonZeroU64;

pub type Answer = Result<Response, Wrong>;

/// A file's bytes, or only that the page has them already, as they are now. Whether it may have them is settled before.
pub fn unless_had(headers: &HeaderMap, kind: &'static str, bytes: Vec<u8>) -> Response {
    let tag = format!("\"{}\"", disk::version(&bytes));
    let has = headers.get(header::IF_NONE_MATCH);
    let mut answer = if has.is_some_and(|has| has.as_bytes() == tag.as_bytes()) {
        let headers = [(header::CACHE_CONTROL, "no-cache")];
        (StatusCode::NOT_MODIFIED, headers).into_response()
    } else {
        let headers = [
            (header::CONTENT_TYPE, kind),
            (header::CACHE_CONTROL, "no-cache"),
        ];
        (headers, bytes).into_response()
    };
    if let Ok(tag) = tag.parse() {
        answer.headers_mut().insert(header::ETAG, tag);
    }
    answer
}

/// A refusal or a failure: a code that stays the same, and a sentence for a person.
#[derive(Debug)]
pub struct Wrong {
    pub status: StatusCode,
    code: &'static str,
    say: String,
    version: Option<String>,
    findings: Vec<Finding>,
    left: Vec<String>,
    /// So many more findings there are.
    more: u32,
}

impl Wrong {
    pub fn new(status: StatusCode, code: &'static str, say: impl Into<String>) -> Self {
        Self {
            status,
            code,
            say: say.into(),
            version: None,
            findings: Vec::new(),
            left: Vec::new(),
            more: 0,
        }
    }

    /// With the version that the file has now.
    pub fn at(self, version: &str) -> Self {
        Self {
            version: Some(version.to_string()),
            ..self
        }
    }

    /// Its sentence alone.
    pub fn into_say(self) -> String {
        self.say
    }

    /// With what the checker says.
    pub fn with(self, findings: Vec<Finding>) -> Self {
        Self { findings, ..self }
    }

    /// Of what was found, so many are left out.
    pub fn and_more(self, more: usize) -> Self {
        let more = u32::try_from(more).unwrap_or(u32::MAX);
        Self { more, ..self }
    }

    pub fn missing() -> Self {
        Self::new(StatusCode::NOT_FOUND, "missing", "There is nothing here.")
    }

    pub fn failed() -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "failed",
            "Server error. Check the server log in Settings.",
        )
    }

    /// For another PC that edits, and whoever else isn't the app.
    pub fn only_here() -> Self {
        let say = "This can only be done on the PC that runs Sidegrid.";
        Self::new(StatusCode::FORBIDDEN, "this-pc", say)
    }

    /// For an answer that came from the router and not from us.
    pub fn of(status: StatusCode) -> Self {
        match status {
            StatusCode::NOT_FOUND => Self::missing(),
            StatusCode::METHOD_NOT_ALLOWED => {
                Self::new(status, "method", "This cannot be done with this address.")
            }
            s if s.is_server_error() => Self::failed(),
            _ => Self::new(
                status,
                "request",
                "Invalid request. Check the request format.",
            ),
        }
    }
}

impl From<No> for Wrong {
    fn from(no: No) -> Self {
        match no {
            No::Missing => Self::missing(),
            No::Locked => {
                let say = "Unlock the page before switching.";
                Self::new(StatusCode::CONFLICT, "locked", say)
            }
            No::Fixed => {
                let say = "This display is set to show one page only.";
                Self::new(StatusCode::CONFLICT, "fixed", say)
            }
            No::Island => {
                let say = "Island unavailable. Check screen, page and display settings.";
                Self::new(StatusCode::CONFLICT, "island", say)
            }
            No::Busy => {
                let say = "Too many requests. Try again shortly.";
                Self::new(StatusCode::SERVICE_UNAVAILABLE, "busy", say)
            }
        }
    }
}

impl From<Refused> for Wrong {
    fn from(refused: Refused) -> Self {
        use StatusCode as Is;
        let (status, code, say) = match &refused {
            Refused::Missing => return Self::missing(),
            // The studio offers them then, for when it is put back.
            Refused::NoTheme => (
                Is::CONFLICT,
                "no-theme",
                "Theme deleted. Changes weren't saved. Restore the theme first.",
            ),
            Refused::Name => (
                Is::BAD_REQUEST,
                "name",
                "A name is small letters, digits and dashes, at most 48.",
            ),
            Refused::Stale(_) => (
                Is::CONFLICT,
                "stale",
                "Changed elsewhere. Reload and review before retrying.",
            ),
            Refused::Wrong(_) => (
                Is::UNPROCESSABLE_ENTITY,
                "wrong",
                "Not saved. Correct the errors and retry.",
            ),
            Refused::Used(say) => (Is::CONFLICT, "used", say.as_str()),
            Refused::Unusable(why) => (Is::UNPROCESSABLE_ENTITY, "unusable", why.as_str()),
            Refused::Broken(why, _) | Refused::OfLater(why, _) => {
                (Is::UNPROCESSABLE_ENTITY, "broken", why.as_str())
            }
            Refused::LeavesOut(_) => (
                Is::CONFLICT,
                "leaves-out",
                "Incomplete backup. Restoring replaces current data with the contents of this backup.",
            ),
            Refused::Link => (
                Is::CONFLICT,
                "link",
                "A link leads to this file, and Sidegrid follows no links in its data folder.",
            ),
            Refused::Busy => (
                Is::SERVICE_UNAVAILABLE,
                "busy",
                "Can't write to file. Close other apps using it and retry.",
            ),
            Refused::ReadOnly => (
                Is::SERVICE_UNAVAILABLE,
                "read-only",
                "Can't save to the read-only data folder. Check Windows permissions.",
            ),
            Refused::Full => (
                Is::INSUFFICIENT_STORAGE,
                "full",
                "Disk full. Free space and retry.",
            ),
            Refused::Halfway => (
                Is::SERVICE_UNAVAILABLE,
                "halfway",
                "A backup is being put back, or everything is being reset, and that goes on as soon as no other program holds its files.",
            ),
            Refused::Failed(why) => {
                crate::log::say(&format!("a file could not be read or written: {why}"));
                (Is::INTERNAL_SERVER_ERROR, "failed", why.as_str())
            }
        };
        let mut wrong = Self::new(status, code, say);
        match refused {
            Refused::Stale(version) => wrong.version = version,
            Refused::Broken(_, version) | Refused::OfLater(_, version) => {
                wrong.version = Some(version)
            }
            Refused::LeavesOut(left) => wrong.left = left,
            Refused::Wrong(findings) => wrong.findings = findings,
            _ => {}
        }
        wrong
    }
}

/// Why something was refused, in a sentence, for the app: it changes the files itself while no server runs.
pub fn words(refused: Refused) -> String {
    let wrong = Wrong::from(refused);
    let first = wrong.findings.iter().find(|f| f.level == Level::Error);
    first.map_or(wrong.say, |f| format!("{}: {}.", f.problem, f.fix))
}

impl IntoResponse for Wrong {
    fn into_response(self) -> Response {
        let error = WireProblem {
            code: self.code.to_string(),
            say: self.say,
            version: self.version,
            findings: findings(self.findings),
            more: NonZeroU64::new(
                self.left.len().saturating_sub(TOLD) as u64 + u64::from(self.more),
            ),
            left: self.left.into_iter().take(TOLD).collect(),
        };
        json(self.status, &WireError { error })
    }
}

/// What the checker says, as it goes to a page. Which file it is, the page knows.
pub fn findings(all: Vec<Finding>) -> Vec<WireFinding> {
    let one = |f: Finding| WireFinding {
        level: match f.level {
            Level::Error => WireFindingLevel::Error,
            Level::Warning => WireFindingLevel::Warning,
            Level::Note => WireFindingLevel::Note,
        },
        at: f.at,
        problem: f.problem,
        fix: f.fix,
    };
    all.into_iter().map(one).collect()
}

pub fn json(status: StatusCode, body: &impl Serialize) -> Response {
    match serde_json::to_vec(body) {
        Ok(body) => raw_json(status, body),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// JSON that is written already.
pub fn raw_json(status: StatusCode, body: impl IntoResponse) -> Response {
    let mut answer = (status, body).into_response();
    let kind = HeaderValue::from_static("application/json; charset=utf-8");
    answer.headers_mut().insert(header::CONTENT_TYPE, kind);
    answer
}
