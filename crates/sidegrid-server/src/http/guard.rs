//! Which requests are let in at all, before anything looks at what they ask.
//!
//! A page on the internet can make its own name lead to this PC, and its scripts then talk to this server as if it were theirs.
//! The name is still in the `Host` header, so only names that are known to be this PC's are answered. And a page of another place
//! that sends something here says where it is from, and is refused.
use super::answer::Wrong;
use axum::http::{Method, StatusCode};
use std::collections::HashSet;
use std::net::IpAddr;
use url::Url;

const THIS_PC: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];
/// The studio's own name. A browser takes every name that ends in `.localhost` for this PC, and each for another place: so no page that
/// a display opens can reach into the studio, which has the token.
pub const STUDIO: &str = "studio.localhost";

/// The name in a `Host` header, in small letters and without its port. An IPv6 address keeps its brackets. None when it is not
/// written as one.
pub(super) fn name_of(host: &str) -> Option<String> {
    let host = host.trim();
    let end = if let Some(inner) = host.strip_prefix('[') {
        let close = inner.find(']')?;
        let fits = |c: char| c.is_ascii_hexdigit() || matches!(c, ':' | '.');
        if close == 0 || !inner[..close].chars().all(fits) {
            return None;
        }
        close + 2
    } else {
        let fits = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
        host.find(|c| !fits(c)).unwrap_or(host.len())
    };
    let (name, rest) = host.split_at(end);
    let port = rest.strip_prefix(':');
    let whole = rest.is_empty()
        || port.is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    (whole && !name.is_empty()).then(|| name.to_ascii_lowercase())
}

fn is_address(name: &str) -> bool {
    let bare = name.strip_prefix('[').and_then(|n| n.strip_suffix(']'));
    bare.unwrap_or(name).parse::<IpAddr>().is_ok()
}

/// Whether this name, without a port, always means this PC.
pub fn is_this_pc(name: &str) -> bool {
    THIS_PC.contains(&name)
}

/// Whether a `Host` header has the studio's own name.
pub fn is_studio(host: &str) -> bool {
    name_of(host).is_some_and(|name| name == STUDIO)
}

/// The host of an `Origin`, with its port when it isn't the usual one.
fn host_of(origin: &str) -> Option<String> {
    let url = Url::parse(origin).ok()?;
    let host = url.host_str().filter(|h| !h.is_empty())?;
    Some(match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    })
}

pub struct Guard {
    names: HashSet<String>,
    /// Other devices may connect, by whatever address this PC has.
    others: bool,
}

impl Guard {
    /// `names` are the ones the user gave this PC, `pc` is what Windows calls it.
    pub fn new(others: bool, names: &[String], pc: &str) -> Self {
        let own = THIS_PC.iter().chain([&STUDIO]);
        let mut all: HashSet<String> = own.map(|n| n.to_string()).collect();
        all.extend(names.iter().filter_map(|n| name_of(n)));
        if others {
            // And what devices find it by without a router's help.
            let pc = name_of(pc).into_iter();
            all.extend(pc.flat_map(|pc| [format!("{pc}.local"), pc]));
        }
        Self { names: all, others }
    }

    /// Whether this host is one that requests are answered for.
    pub fn is_ours(&self, host: &str) -> bool {
        name_of(host).is_some_and(|name| self.names.contains(&name))
    }

    /// Whether a page of this origin is ours, by whichever name of this PC.
    pub fn is_from_us(&self, origin: &str) -> bool {
        host_of(origin).is_some_and(|host| self.is_ours(&host))
    }

    /// Whether the request may go on.
    pub fn check(
        &self,
        method: &Method,
        host: Option<&str>,
        site: Option<&str>,
        origin: Option<&str>,
        is_secure: bool,
    ) -> Result<(), Wrong> {
        let host = host.unwrap_or_default();
        let known = |n: &String| self.names.contains(n) || (self.others && is_address(n));
        let Some(name) = name_of(host).filter(known) else {
            return Err(Wrong::new(
                StatusCode::MISDIRECTED_REQUEST,
                "host",
                "Unknown hostname. Add it under Settings › Network.",
            ));
        };
        let reads = [Method::GET, Method::HEAD, Method::OPTIONS].contains(method);
        let elsewhere = !reads && site.is_some_and(|s| s != "same-origin" && s != "none");
        // A page of another place that only reads is refused too: it has no business here, whatever the browser does with the answer.
        if elsewhere
            || origin.is_some_and(|o| !is_own(o, host, &name) || (is_secure && !is_https(o)))
        {
            return Err(Wrong::new(
                StatusCode::FORBIDDEN,
                "origin",
                "This comes from a page that is not Sidegrid's.",
            ));
        }
        Ok(())
    }
}

/// A page that came over http can be anybody's who stands in between, also at our own address: over https it is another place. The other
/// way round it may be: somebody can have put a server of their own with https before this one.
fn is_https(origin: &str) -> bool {
    Url::parse(origin).is_ok_and(|url| url.scheme() == "https")
}

/// Whether a page of this origin is one of ours. The development server passes requests on with its own port in them, and two names
/// of this PC are the same place.
fn is_own(origin: &str, host: &str, name: &str) -> bool {
    let Some(from) = host_of(origin) else {
        return false;
    };
    let here = |n: &str| THIS_PC.contains(&n);
    from.eq_ignore_ascii_case(host.trim())
        || (here(name) && name_of(&from).is_some_and(|n| here(&n)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: &str = "127.0.0.1:3922";

    fn mine() -> Guard {
        Guard::new(false, &[], "GAMING-PC")
    }

    fn named() -> Guard {
        let names = ["Kiosk.Local", "bad host", "panel.lan", "lan.example:3922"];
        Guard::new(false, &names.map(String::from), "GAMING-PC")
    }

    fn open() -> Guard {
        Guard::new(true, &[], "GAMING-PC")
    }

    /// The status a request gets.
    fn ask(guard: &Guard, method: &str, host: &str, site: &str, origin: Option<&str>) -> u16 {
        let method = Method::from_bytes(method.as_bytes()).expect("a method");
        let site = (site != "-").then_some(site);
        let done = guard.check(&method, Some(host), site, origin, false);
        done.err().map_or(200, |w| w.status.as_u16())
    }

    /// The cases of 1.x: on this PC alone, with names of its own, and open to others.
    #[test]
    fn only_the_names_of_this_pc_are_answered() {
        for (host, want) in [
            ("localhost", [200, 200, 200]),
            ("localhost:3922", [200, 200, 200]),
            ("127.0.0.1:3922", [200, 200, 200]),
            ("[::1]:3922", [200, 200, 200]),
            ("localhost:5173", [200, 200, 200]),
            ("studio.localhost:3922", [200, 200, 200]),
            ("evil.localhost", [421, 421, 421]),
            ("evil.example", [421, 421, 421]),
            ("evil.example:3922", [421, 421, 421]),
            ("", [421, 421, 421]),
            ("192.168.1.5:3922", [421, 421, 200]),
            ("192.168.001.5", [421, 421, 421]),
            ("[fe80::1]:3922", [421, 421, 200]),
            ("[1.2.3.4]", [421, 421, 200]),
            ("[::ffff:1.2.3.4]", [421, 421, 200]),
            ("[1::2::3]", [421, 421, 421]),
            ("gaming-pc:3922", [421, 421, 200]),
            ("gaming-pc.local:3922", [421, 421, 200]),
            ("other.local", [421, 421, 421]),
            ("panel.lan:3922", [421, 200, 421]),
            ("kiosk.local", [421, 200, 421]),
            ("lan.example", [421, 200, 421]),
            ("localhost:", [421, 421, 421]),
            ("localhost:x", [421, 421, 421]),
            ("localhost/evil", [421, 421, 421]),
        ] {
            for (guard, want) in [mine(), named(), open()].iter().zip(want) {
                for method in ["GET", "POST"] {
                    assert_eq!(ask(guard, method, host, "-", None), want, "{method} {host}");
                }
            }
        }
        assert!(mine().check(&Method::GET, None, None, None, false).is_err());
    }

    /// The cases of 1.x, but for a foreign page that only reads: it was let in there.
    #[test]
    fn a_page_of_another_place_is_refused() {
        for (method, host, origin, want) in [
            ("POST", HERE, "http://127.0.0.1:3922", 200),
            ("POST", HERE, "http://evil.example", 403),
            ("POST", HERE, "null", 403),
            ("POST", HERE, "", 403),
            ("POST", HERE, "file:///C:/x", 403),
            ("GET", HERE, "http://evil.example", 403),
            ("OPTIONS", HERE, "http://evil.example", 403),
            ("POST", HERE, "http://localhost:5173", 200),
            ("POST", "localhost:5173", "http://LOCALHOST:5173", 200),
            ("POST", "localhost:80", "http://localhost:80", 200),
            ("POST", "localhost", "https://localhost:443", 200),
            ("POST", "[::1]:3922", "http://[::1]:3922", 200),
            ("POST", "[::1]:3922", "http://127.0.0.1:3922", 200),
            (
                "POST",
                "studio.localhost:3922",
                "http://studio.localhost:3922",
                200,
            ),
            (
                "POST",
                "studio.localhost:3922",
                "http://127.0.0.1:3922",
                403,
            ),
            ("GET", HERE, "http://studio.localhost:3922", 403),
        ] {
            let got = ask(&mine(), method, host, "-", Some(origin));
            assert_eq!(got, want, "{method} {host} from {origin}");
        }
        for (method, site, want) in [
            ("POST", "same-origin", 200),
            ("DELETE", "none", 200),
            ("POST", "cross-site", 403),
            ("PUT", "same-site", 403),
            ("PATCH", "", 403),
            ("GET", "cross-site", 200),
        ] {
            let got = ask(&mine(), method, HERE, site, None);
            assert_eq!(got, want, "{method} {site}");
        }
        for (origin, want) in [
            ("http://192.168.1.5:3922", 200),
            ("http://0xc0.0xa8.1.5:3922", 200),
            ("http://192.168.1.5", 403),
            ("http://localhost:5173", 403),
        ] {
            let got = ask(&open(), "POST", "192.168.1.5:3922", "-", Some(origin));
            assert_eq!(got, want, "from {origin}");
        }
        for (origin, want) in [
            ("http://Panel.Lan:3922/path?q", 200),
            ("http://panel.lan.evil.example:3922", 403),
        ] {
            let got = ask(&named(), "POST", "panel.lan:3922", "-", Some(origin));
            assert_eq!(got, want, "from {origin}");
        }
    }
}
