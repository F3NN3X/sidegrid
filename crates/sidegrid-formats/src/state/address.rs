//! A web address the user types or a package brings: what it shows must be where it goes.
use super::secret::{Sign, sign};
use crate::finding::{Rule, Sink};

/// Whether some text has `user:pass@host` in it, as an address does: the part before the @ is not where it goes.
pub(super) fn has_login(text: &str) -> bool {
    text.match_indices("://").any(|(at, _)| {
        let rest = &text[at + 3..];
        let end = rest.find(['/', '?', '#', ' ']).unwrap_or(rest.len());
        rest[..end]
            .rsplit_once('@')
            .is_some_and(|(before, _)| before.contains(':'))
    })
}

/// Holds the address to what the schema cannot see: a name and password in front of the host make `https://their.site@other.site`
/// read as one place and go to another, a host written in letters that look like others does the same, and a secret in the
/// address is in a file that is shown, copied and backed up.
pub(super) fn check(address: &str, at: &str, sink: &mut Sink) {
    let Ok(url) = url::Url::parse(address) else {
        sink.error(
            Rule::Format,
            at,
            "this is not a web address that can be used",
            "write it as http://host:port or https://host",
        );
        return;
    };
    if !url.username().is_empty() || url.password().is_some() || has_login(address) {
        let host = url.host_str().unwrap_or_default();
        sink.error(
            Rule::Meaning,
            at,
            format!("the address has something in front of an @, and what it goes to is {host}"),
            "take out what is before the @: the host is what comes after it",
        );
    }
    for (name, _) in url.query_pairs() {
        if sign(&name) == Sign::Secret {
            sink.error(
                Rule::Meaning,
                at,
                format!("the address has \"{name}\" in it, which holds a secret, and the address is written in this file"),
                "take it out: secrets are kept sealed, somewhere else",
            );
        }
    }
    if url
        .host_str()
        .is_some_and(|h| h.split('.').any(|part| part.starts_with("xn--")))
    {
        sink.warning(
            Rule::Meaning,
            at,
            "the host is written in letters that can look like others",
            "check that it is the host you mean, or write it with plain letters",
        );
    }
}
