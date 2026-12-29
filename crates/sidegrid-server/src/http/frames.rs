//! Which web pages may be shown in a frame on ours: any on the internet by https, and those on the user's own network that settings.json lists.
//! A page is sent before anybody knows which display it is for, and its screen changes while it stays: so what the policy says can't be what
//! one screen names. The page holds each address against its screen and this list itself (web/screen/frame.ts).
use super::Shared;
use serde_json::Value;
use sidegrid_sources::Host;
use url::{Host as Name, Url};

/// The origin of an address that is listed, unless this server itself answers there: a stranger's page in a frame is never one of ours.
fn origin(address: &str, port: u16) -> Option<String> {
    let url = Url::parse(address).ok()?;
    let is_plain = matches!(url.scheme(), "http" | "https") && url.username().is_empty();
    let is_ours = url.port_or_known_default() == Some(port)
        && match url.host()? {
            Name::Domain(name) => {
                let name = name.trim_end_matches('.');
                name == "localhost" || name.ends_with(".localhost")
            }
            // One with numbers can be this PC, by whichever of its addresses.
            Name::Ipv4(_) | Name::Ipv6(_) => true,
        };
    // A policy has no way to write IPv6.
    let is_written = !matches!(url.host()?, Name::Ipv6(_));
    (is_plain && is_written && !is_ours).then(|| url.origin().ascii_serialization())
}

impl Shared {
    /// Those on the user's own network, as origins.
    pub(super) fn frames(&self) -> Vec<String> {
        let all = self.values.setting("network.pages").unwrap_or_default();
        let all = all.as_array().into_iter().flatten();
        all.filter_map(|address: &Value| self.outside(address.as_str()?))
            .collect()
    }

    /// The origin of an address that isn't one of ours, by none of the names this server goes by.
    pub(super) fn outside(&self, address: &str) -> Option<String> {
        let door = self.here.door();
        let port = door.way.spot.port;
        let origin = origin(address, port)?;
        let host = origin.split_once("://")?.1;
        let is_ours = host.ends_with(&format!(":{port}")) && door.guard.is_ours(host);
        (!is_ours).then_some(origin)
    }
}

#[test]
fn our_own_address_is_never_one_that_is_listed() {
    let find = |address: &str| origin(address, 3922);
    assert_eq!(
        find("http://192.168.1.20:8123/").as_deref(),
        Some("http://192.168.1.20:8123")
    );
    assert_eq!(find("https://NAS.lan").as_deref(), Some("https://nas.lan"));
    assert!(find("http://127.0.0.1:8123").is_some());
    for ours in [
        "http://127.0.0.1:3922",
        "http://127.1:3922",
        "http://192.168.1.5:3922",
        "http://localhost:3922",
        "http://studio.localhost:3922",
        "http://[::1]:8123",
        "http://me@nas.lan",
        "file:///C:/x",
        "http://a.lan; script-src *",
    ] {
        assert_eq!(find(ours), None, "{ours}");
    }
}
