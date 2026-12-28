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
            "invalid web address",
            "write it as http://host:port or https://host",
        );
        return;
    };
    if !url.username().is_empty() || url.password().is_some() || has_login(address) {
        let host = url.host_str().unwrap_or_default();
        sink.error(
            Rule::Meaning,
            at,
            format!("address includes credentials before @. The destination is {host}"),
            "remove the name and the @ before the host, then verify the host",
        );
    }
    for (name, _) in url.query_pairs() {
        if sign(&name) == Sign::Secret {
            sink.error(
                Rule::Meaning,
                at,
                format!("address contains a secret in \"{name}\" and is saved in this file"),
                "remove the secret. Sidegrid stores credentials separately",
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
            "host name contains letters that resemble other characters",
            "verify the host or enter the address using basic Latin letters",
        );
    }
}
