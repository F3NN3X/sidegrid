//! What a failure comes down to for whoever typed the address: a sentence, and never where it was.
use super::{Fail, OPEN};

/// For a wait the host asked for. How long is not said: it is kept, and would be wrong a second later.
const ASKED_TO_WAIT: &str = "The server asks to wait. Try again later.";

/// Of a server that isn't on the user's own network.
pub(super) const NOT_VALID: &str = "its certificate is not valid";

/// Of an answer that sends whoever asked on, which nobody follows.
pub(super) const ELSEWHERE: &str = "it redirects to another host";

impl Fail {
    /// Whether the server answered, and sent whoever asked on to another page.
    pub fn is_elsewhere(&self) -> bool {
        matches!(self, Self::Error(why) if why == ELSEWHERE)
    }

    /// Whether nothing went out, so the server can't have heard what was in it.
    pub fn is_unsent(&self) -> bool {
        match self {
            Self::Error(why) => matches!(
                why.as_str(),
                "it could not be reached" | "the name was not found" | NOT_VALID
            ),
            _ => true,
        }
    }

    pub fn plain(&self) -> String {
        let what = match self {
            Self::Wait(left) if left.asked => ASKED_TO_WAIT,
            Self::Wait(_) => "Previous request failed. Retrying automatically.",
            Self::Refused(why) if *why == OPEN => OPEN,
            Self::Refused(_) => "Local or invalid destination. Check the server address.",
            Self::Certificate(_) => {
                "Untrusted certificate. Verify the fingerprint on the server before accepting."
            }
            Self::Error(why) => match why.strip_prefix("HTTP ").unwrap_or(why) {
                "401" | "403" => "Access denied. Check the key or link.",
                "404" | "410" => "Server reached but page missing. Check the address.",
                "429" | "503" => ASKED_TO_WAIT,
                "the name was not found" => "Host not found. Check the address.",
                "it could not be reached" => "Can't connect. Check the address and network.",
                "it did not answer in time" => "Connection timed out. Check the network.",
                "it redirects to another host, or away from https" | ELSEWHERE => {
                    "Redirect blocked. Verify the destination and enter its address directly."
                }
                "the answer is too large" => "Server response too large. Check the address.",
                NOT_VALID => {
                    "Invalid certificate. Connection blocked. Verify the address and server certificate."
                }
                code if code.parse::<u16>().is_ok() => {
                    return format!("Server error ({code}). Check the service and retry.");
                }
                _ => "Unexpected response. Check the address.",
            },
        };
        what.to_string()
    }

    /// How the service answered, when it did.
    fn code(&self) -> Option<&str> {
        match self {
            Self::Error(why) => why.strip_prefix("HTTP "),
            Self::Wait(left) if left.asked => Some("429"),
            _ => None,
        }
    }

    /// The same of a service, whose address nobody typed, for who pressed a button. Nothing is asked again by itself then.
    pub fn once(&self, service: &str) -> String {
        match self.code() {
            Some("429" | "503") => format!("{service} asks to wait. Try again later."),
            Some(code) => format!("{service} answers with an error ({code}). Try again later."),
            None => format!("{service} can't be reached. Try again."),
        }
    }

    /// The same of a service that is asked again and again.
    pub fn of(&self, service: &str) -> String {
        match self.code() {
            Some("429" | "503") => format!("{service} requested a delay. Retrying later."),
            Some(code) => {
                format!("{service} returned error {code}. Retrying later.")
            }
            None => format!("Can't reach {service}. Retrying automatically."),
        }
    }
}
