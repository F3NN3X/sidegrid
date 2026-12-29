//! Whether a web page lets itself be shown in a frame, as it says before its first letter. Nothing of the page itself is read.
use super::{Fail, Held, Net, REDIRECTS, Reach, TIMEOUT, Turn, not_allowed, not_sent};
use crate::net::Pace;
use url::Url;

impl Net {
    /// Asks a page of the internet once, without a cookie or a sign-in. None: it didn't answer as a page does, so nobody knows.
    pub async fn refuses_frames(&self, url: &Url) -> Result<Option<bool>, Fail> {
        self.rule(url, Reach::Public)?;
        self.in_turn(Turn::of(url), Pace::Person, TIMEOUT, self.look(url))
            .await
    }

    async fn look(&self, url: &Url) -> Result<Option<bool>, (Fail, Held)> {
        let mut target = self.target(url);
        for _ in 0..=REDIRECTS {
            // Each stop is looked up and held against the rules anew. With nothing sent along, it may be on another host.
            self.rule(&target, Reach::Public)
                .map_err(|fail| (fail, Held::default()))?;
            self.allow(&target, Reach::Public)
                .await
                .map_err(not_allowed)?;
            let asked = self
                .client
                .get(target.clone())
                .header("Accept", "text/html");
            let answer = asked.send().await.map_err(not_sent)?;
            let status = answer.status().as_u16();
            let all = |name: &str| {
                let all = answer.headers().get_all(name).iter();
                all.filter_map(|one| one.to_str().ok())
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            };
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let next = all("location").pop();
                let Some(next) = next.and_then(|next| target.join(&next).ok()) else {
                    return Ok(None);
                };
                // As the address itself: only the usual port.
                if next.port().is_some() {
                    return Ok(None);
                }
                target = self.target(&next);
                continue;
            }
            let (policies, options) = (all("content-security-policy"), all("x-frame-options"));
            return Ok((200..=299)
                .contains(&status)
                .then(|| is_refused(&policies, &options)));
        }
        Ok(None)
    }
}

/// As a browser reads these for a page around it that comes by http from this PC. A policy that names who may counts instead of the older
/// header.
fn is_refused(policies: &[String], options: &[String]) -> bool {
    let rules: Vec<_> = policies
        .iter()
        .flat_map(|all| all.split(','))
        .filter_map(|policy| {
            policy.split(';').find_map(|rule| {
                let mut words = rule.split_ascii_whitespace();
                let is_it = words.next()?.eq_ignore_ascii_case("frame-ancestors");
                is_it.then(|| words.any(|word| word == "*" || word.eq_ignore_ascii_case("http:")))
            })
        })
        .collect();
    if !rules.is_empty() {
        return rules.contains(&false);
    }
    let mut words = options.iter().flat_map(|all| all.split(',')).map(str::trim);
    words.any(|word| ["deny", "sameorigin"].contains(&word.to_ascii_lowercase().as_str()))
}

#[test]
fn a_page_says_by_itself_whether_it_can_be_in_a_frame() {
    let refused = |policies: &[&str], options: &[&str]| {
        let all = |of: &[&str]| of.iter().map(ToString::to_string).collect::<Vec<_>>();
        is_refused(&all(policies), &all(options))
    };
    for (policies, options) in [
        (&[][..], &["DENY"][..]),
        (&[], &["SameOrigin"]),
        (&["default-src 'self'"], &["SAMEORIGIN, SAMEORIGIN"]),
        (&["default-src *; Frame-Ancestors 'self'"], &[]),
        (&["frame-ancestors https://a.example https:"], &[]),
        (&["frame-ancestors"], &[]),
        (&["frame-ancestors *", "frame-ancestors 'none'"], &[]),
    ] {
        assert!(refused(policies, options), "{policies:?} {options:?}");
    }
    for (policies, options) in [
        (&[][..], &[][..]),
        (&["default-src 'none'"], &[]),
        (&[], &["ALLOW-FROM https://a.example"]),
        (&["frame-ancestors *"], &["DENY"]),
        (&["frame-ancestors 'self' http: https:"], &[]),
    ] {
        assert!(!refused(policies, options), "{policies:?} {options:?}");
    }
}
