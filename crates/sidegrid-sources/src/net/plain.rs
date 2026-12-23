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
            Self::Wait(_) => "It didn't work a moment ago. It is asked again by itself.",
            Self::Refused(why) if *why == OPEN => OPEN,
            Self::Refused(_) => {
                "Sidegrid doesn't go to this address: it is this PC itself, or one that leads nowhere."
            }
            Self::Certificate(_) => {
                "It has a certificate that nobody else vouches for. Look at its fingerprint, and accept it if it is your server's."
            }
            Self::Error(why) => match why.strip_prefix("HTTP ").unwrap_or(why) {
                "401" | "403" => "It doesn't let Sidegrid in: the key or the link isn't right.",
                "404" | "410" => "It answers, but there is nothing at this address.",
                "429" | "503" => ASKED_TO_WAIT,
                "the name was not found" => "There is nothing with this name. Look at the address.",
                "it could not be reached" => {
                    "It can't be reached. Look at the address and the network."
                }
                "it did not answer in time" => "It didn't answer in time.",
                "it redirects to another host, or away from https" | ELSEWHERE => {
                    "It sends Sidegrid on to another address. Use that one."
                }
                "the answer is too large" => "What it answers is too large.",
                NOT_VALID => {
                    "Its certificate isn't valid, so Sidegrid doesn't ask it: somebody could be in between."
                }
                code if code.parse::<u16>().is_ok() => {
                    return format!("It answers with an error ({code}).");
                }
                _ => "It answers with something that can't be used.",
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
            Some("429" | "503") => format!("{service} asks to wait. It is asked again later."),
            Some(code) => {
                format!("{service} answers with an error ({code}). It is asked again later.")
            }
            None => format!("{service} can't be reached. It is asked again by itself."),
        }
    }
}
