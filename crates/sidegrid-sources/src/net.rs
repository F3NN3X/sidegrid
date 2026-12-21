//! The one way out, for the sources that reach beyond this PC (weather, calendars). One client, with limits on size and time, and
//! rules a source cannot go around:
//!
//! - A public service is reached only by https, and never at an address of a home or office network. An address that somebody
//!   typed may be on their own network, and by http.
//! - Never this PC itself, a link-local address, or a cloud's metadata address, however the name is spelt. The name is looked up
//!   once, every address it gives is checked, and the connection goes to one of those: the name is never looked up again by the
//!   connection, so it cannot give another answer then.
//! - At most 3 redirects, each only to the same host and only by https (the same port, or port 80 to 443).
//! - One request at a time to a host. After a failure the address that failed waits longer each time (up to an hour), longer still
//!   when the host says so; only a 429, a 503 and no connection at all hold the whole host, so one dead link stops no other.
//! - `ETag` and `If-Modified-Since` are sent back, so that a host can say that nothing changed.
//!
//! What is asked for is never in what an error says: an address can hold a key.
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;
use tokio::time::Instant;
use url::Url;

/// What the host of a service is told we are: as MET Norway's terms ask, with the public repository's address.
pub const AGENT: &str = concat!(
    "Sidegrid/",
    env!("CARGO_PKG_VERSION"),
    " https://github.com/F3NN3X/sidegrid"
);
/// The whole of a request, redirects included.
const TIMEOUT: Duration = Duration::from_secs(20);
const CONNECT: Duration = Duration::from_secs(8);
const REDIRECTS: usize = 3;
/// The wait after a first failure; it doubles after each, up to an hour.
const FIRST_WAIT: Duration = Duration::from_secs(30);
const LONGEST_WAIT: Duration = Duration::from_secs(3600);
/// The longest wait when there was no connection at all.
const LONGEST_NO_CONNECTION: Duration = Duration::from_secs(900);
/// A wait that ended this long ago is forgotten, so that the addresses of links that were removed do not stay.
const FORGET_AFTER: Duration = Duration::from_secs(7200);

/// Who sent the address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// A service of the program's own choosing: https, and not a private network.
    Public,
    /// An address that somebody typed: https or http, and it may be on their own network.
    Typed,
}

/// What a host said about a copy that was kept, to be sent back with the next request.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Validators {
    pub etag: Option<String>,
    pub modified: Option<String>,
}

/// A new answer.
#[derive(Debug)]
pub struct Got {
    pub body: Vec<u8>,
    pub validators: Validators,
    /// How long the host says the answer is good for (`Expires`): not asked again before.
    pub good_for: Option<Duration>,
}

#[derive(Debug)]
pub enum Answer {
    New(Got),
    /// What was kept is still right (304).
    Same {
        good_for: Option<Duration>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Fail {
    /// Not asked: the last answer was a failure and the wait is not over.
    Wait(Duration),
    /// Not asked: the address is not one that may be reached.
    Refused(&'static str),
    /// Asked, and it went wrong. The text says what, never where.
    Error(String),
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Wait(time) => write!(f, "waiting {} s after a failure", time.as_secs()),
            Self::Refused(why) => f.write_str(why),
            Self::Error(why) => f.write_str(why),
        }
    }
}

/// The failures of one address, or of a whole host, and how long nothing is asked after the last.
#[derive(Default)]
struct Spot {
    failures: u32,
    not_before: Option<Instant>,
}

impl Spot {
    fn wait(&self) -> Option<Duration> {
        self.not_before
            .and_then(|until| until.checked_duration_since(Instant::now()))
            .filter(|left| !left.is_zero())
    }

    fn failed(&mut self, asked: Option<Duration>, longest: Duration) {
        self.failures = self.failures.saturating_add(1);
        let wait = FIRST_WAIT
            .saturating_mul(1u32 << self.failures.min(8).saturating_sub(1))
            .max(asked.unwrap_or_default())
            .min(longest);
        self.not_before = Some(Instant::now() + wait);
    }
}

#[derive(Default)]
struct Origin {
    /// Held for as long as a request to this host is out.
    gate: Arc<tokio::sync::Mutex<()>>,
    /// The wait that every address on the host has.
    held: Spot,
}

/// What a failure holds back: this address, or the whole host; and how long the host asked for.
#[derive(Clone, Copy, Default)]
struct Held {
    asked: Option<Duration>,
    host: bool,
    /// Nothing answered at all (no name, no connection): the wait is short, because the network may be only waking.
    no_connection: bool,
}

/// The addresses that were looked up for a request, which is where the client is allowed to go.
#[derive(Default)]
struct Pinned(Mutex<HashMap<String, Vec<IpAddr>>>);

impl Resolve for Pinned {
    fn resolve(&self, name: Name) -> Resolving {
        let found = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&name.as_str().to_ascii_lowercase())
            .cloned();
        Box::pin(async move {
            let ips = found.ok_or("the name was not looked up")?;
            Ok(Box::new(ips.into_iter().map(|ip| SocketAddr::new(ip, 0))) as Addrs)
        })
    }
}

pub struct Net {
    client: reqwest::Client,
    pinned: Arc<Pinned>,
    hosts: Mutex<HashMap<String, Origin>>,
    spots: Mutex<HashMap<String, Spot>>,
    /// Only a test turns the rules about http and this PC off, to reach a stand-in server on it.
    relaxed: bool,
}

/// The crypto of rustls is chosen once for the process.
static PROVIDER: std::sync::Once = std::sync::Once::new();
static SHARED: OnceLock<Result<Arc<Net>, String>> = OnceLock::new();

impl Net {
    /// The client that every source shares.
    pub fn shared() -> Result<Arc<Self>, String> {
        SHARED
            .get_or_init(|| Self::build(false).map(Arc::new))
            .clone()
    }

    #[cfg(test)]
    pub(crate) fn relaxed() -> Arc<Self> {
        Arc::new(Self::build(true).expect("a client"))
    }

    fn build(relaxed: bool) -> Result<Self, String> {
        // ring has no post-quantum key exchange, which rustls says by deprecating it; it is what builds without a C compiler.
        #[allow(deprecated)]
        PROVIDER.call_once(|| {
            let _ = rustls::crypto::ring::default_provider().install_default();
        });
        let pinned = Arc::new(Pinned::default());
        let client = reqwest::Client::builder()
            .user_agent(AGENT)
            .timeout(TIMEOUT)
            .connect_timeout(CONNECT)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .pool_max_idle_per_host(0)
            .dns_resolver(pinned.clone())
            .build()
            .map_err(|_| "the client for the internet could not be made".to_string())?;
        Ok(Self {
            client,
            pinned,
            hosts: Mutex::default(),
            spots: Mutex::default(),
            relaxed,
        })
    }

    /// Asks for `url`. `known` is what the last answer said, when there was one; an answer of more than `largest` bytes is refused.
    pub async fn get(
        &self,
        url: &Url,
        reach: Reach,
        accept: &str,
        known: Option<&Validators>,
        largest: usize,
    ) -> Result<Answer, Fail> {
        self.rule(url, reach)?;
        let (host, address) = (gate_key(url), address_key(url));
        let gate = self.gate(&host, &address)?;
        // One at a time to a host: a second caller waits here, and then finds out whether the first one failed.
        let _one = gate.lock().await;
        self.gate(&host, &address)?;
        let sent = tokio::time::timeout(TIMEOUT, self.fetch(url, reach, accept, known, largest))
            .await
            .unwrap_or_else(|_| {
                Err((
                    Fail::Error("it did not answer in time".into()),
                    Held::default(),
                ))
            });
        let mut hosts = self.hosts.lock().unwrap_or_else(PoisonError::into_inner);
        let mut spots = self.spots.lock().unwrap_or_else(PoisonError::into_inner);
        match &sent {
            Err((Fail::Wait(_) | Fail::Refused(_), _)) => {}
            Ok(_) => {
                spots.remove(&address);
                if let Some(origin) = hosts.get_mut(&host) {
                    origin.held = Spot::default();
                }
            }
            Err((Fail::Error(_), held)) if held.host => {
                let longest = if held.no_connection {
                    LONGEST_NO_CONNECTION
                } else {
                    LONGEST_WAIT
                };
                hosts
                    .entry(host)
                    .or_default()
                    .held
                    .failed(held.asked, longest);
            }
            Err((Fail::Error(_), held)) => {
                let now = Instant::now();
                spots.retain(|_, spot| spot.not_before.is_none_or(|u| u + FORGET_AFTER > now));
                spots
                    .entry(address)
                    .or_default()
                    .failed(held.asked, LONGEST_WAIT);
            }
        }
        sent.map_err(|(fail, _)| fail)
    }

    /// How long nothing will be asked of `url` after its last failure, as the wait of the address or of its host says.
    pub fn waiting(&self, url: &Url) -> Option<Duration> {
        let hosts = self.hosts.lock().unwrap_or_else(PoisonError::into_inner);
        let spots = self.spots.lock().unwrap_or_else(PoisonError::into_inner);
        hosts
            .get(&gate_key(url))
            .and_then(|origin| origin.held.wait())
            .into_iter()
            .chain(spots.get(&address_key(url)).and_then(Spot::wait))
            .max()
    }

    /// The gate of a host, unless a wait after a failure of the host or of this address is still on.
    fn gate(&self, host: &str, address: &str) -> Result<Arc<tokio::sync::Mutex<()>>, Fail> {
        let mut hosts = self.hosts.lock().unwrap_or_else(PoisonError::into_inner);
        let origin = hosts.entry(host.to_string()).or_default();
        let spots = self.spots.lock().unwrap_or_else(PoisonError::into_inner);
        match origin
            .held
            .wait()
            .into_iter()
            .chain(spots.get(address).and_then(Spot::wait))
            .max()
        {
            Some(left) => Err(Fail::Wait(left)),
            None => Ok(origin.gate.clone()),
        }
    }

    /// What may be asked for at all, by the address alone.
    fn rule(&self, url: &Url, reach: Reach) -> Result<(), Fail> {
        let secure = url.scheme() == "https";
        let plain = url.scheme() == "http";
        if url.host().is_none() || !(secure || plain) {
            return Err(Fail::Refused("it is not an http or https address"));
        }
        if plain && reach == Reach::Public && !self.relaxed {
            return Err(Fail::Refused("a service is reached only by https"));
        }
        Ok(())
    }

    /// The request, and what to wait after it when it fails and the host said so.
    async fn fetch(
        &self,
        url: &Url,
        reach: Reach,
        accept: &str,
        known: Option<&Validators>,
        largest: usize,
    ) -> Result<Answer, (Fail, Held)> {
        let failed = |why: &str| (Fail::Error(why.to_string()), Held::default());
        let mut target = url.clone();
        for hop in 0..=REDIRECTS {
            // Only a name that cannot be looked up is an error here; the rest is a refusal.
            self.allow(&target, reach).await.map_err(|f| {
                let host = matches!(f, Fail::Error(_));
                let held = Held {
                    asked: None,
                    host,
                    no_connection: host,
                };
                (f, held)
            })?;
            let mut request = self.client.get(target.clone()).header("Accept", accept);
            if let Some(known) = known {
                if let Some(etag) = &known.etag {
                    request = request.header("If-None-Match", etag);
                }
                if let Some(modified) = &known.modified {
                    request = request.header("If-Modified-Since", modified);
                }
            }
            let mut response = request.send().await.map_err(|e| {
                let held = Held {
                    asked: None,
                    host: e.is_connect(),
                    no_connection: e.is_connect(),
                };
                (Fail::Error(describe(&e)), held)
            })?;
            let status = response.status().as_u16();
            let header = |name: &str| {
                response
                    .headers()
                    .get(name)
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_string)
            };
            if (301..=308).contains(&status) && status != 304 {
                let next = header("location")
                    .and_then(|l| target.join(&l).ok())
                    .ok_or_else(|| failed("it redirects to nowhere"))?;
                if hop == REDIRECTS {
                    return Err(failed("too many redirects"));
                }
                if !may_follow(&target, &next) {
                    return Err(failed("it redirects to another host, or away from https"));
                }
                target = next;
                continue;
            }
            let good_for = header("expires").and_then(|d| until(&d));
            match status {
                304 if known.is_some() => return Ok(Answer::Same { good_for }),
                200..=299 => {}
                429 | 503 => {
                    let asked = header("retry-after").and_then(|d| retry_after(&d));
                    let held = Held {
                        asked,
                        host: true,
                        no_connection: false,
                    };
                    return Err((Fail::Error(format!("HTTP {status}")), held));
                }
                _ => return Err(failed(&format!("HTTP {status}"))),
            }
            let validators = Validators {
                etag: header("etag"),
                modified: header("last-modified"),
            };
            if response
                .content_length()
                .is_some_and(|n| n > largest as u64)
            {
                return Err(failed("the answer is too large"));
            }
            let mut body = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(|e| failed(&describe(&e)))? {
                if body.len() + chunk.len() > largest {
                    return Err(failed("the answer is too large"));
                }
                body.extend_from_slice(&chunk);
            }
            return Ok(Answer::New(Got {
                body,
                validators,
                good_for,
            }));
        }
        Err(failed("too many redirects"))
    }

    /// Looks the host up, once, and checks every address that it has. Only these are what the connection can go to.
    async fn allow(&self, url: &Url, reach: Reach) -> Result<(), Fail> {
        let ips = match url.host() {
            Some(url::Host::Ipv4(ip)) => vec![IpAddr::V4(ip)],
            Some(url::Host::Ipv6(ip)) => vec![IpAddr::V6(ip)],
            Some(url::Host::Domain(name)) => {
                let port = url.port_or_known_default().unwrap_or(443);
                let found = tokio::net::lookup_host((name, port))
                    .await
                    .map_err(|_| Fail::Error("the name was not found".into()))?;
                found.map(|a| a.ip()).collect()
            }
            None => Vec::new(),
        };
        if ips.is_empty() || ips.iter().any(|ip| !self.may_reach(*ip, reach)) {
            return Err(Fail::Refused("it is not an address that may be reached"));
        }
        if let Some(url::Host::Domain(name)) = url.host() {
            self.pinned
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(name.to_ascii_lowercase(), ips);
        }
        Ok(())
    }

    fn may_reach(&self, ip: IpAddr, reach: Reach) -> bool {
        if self.relaxed {
            return !is_metadata(ip);
        }
        may_reach(ip, reach)
    }
}

/// Whether a redirect from `from` to `to` may be followed: the same host, by https, on the same port or from port 80 to 443.
fn may_follow(from: &Url, to: &Url) -> bool {
    let host = |url: &Url| url.host_str().unwrap_or_default().to_ascii_lowercase();
    let port = |url: &Url| url.port_or_known_default();
    to.scheme() == "https"
        && host(from) == host(to)
        && (port(from) == port(to)
            || (from.scheme() == "http" && port(from) == Some(80) && port(to) == Some(443)))
}

// The resolver pins addresses by host, even across ports.
fn gate_key(url: &Url) -> String {
    url.host_str().unwrap_or_default().to_ascii_lowercase()
}

/// What a wait after a failure belongs to: the whole address, which may hold a key, so never shown.
fn address_key(url: &Url) -> String {
    let mut url = url.clone();
    url.set_fragment(None);
    url.to_string()
}

/// What a failure says, without where it was.
fn describe(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        "it did not answer in time"
    } else if error.is_connect() {
        "it could not be reached"
    } else {
        "the request failed"
    }
    .to_string()
}

/// How long from now until an HTTP date (`Expires`), none for one that is past or not a date.
fn until(date: &str) -> Option<Duration> {
    let at = jiff::fmt::rfc2822::parse(date).ok()?.timestamp();
    let ms = at.as_millisecond() - jiff::Timestamp::now().as_millisecond();
    u64::try_from(ms)
        .ok()
        .filter(|ms| *ms > 0)
        .map(Duration::from_millis)
}

/// `Retry-After`: a number of seconds, or a date.
fn retry_after(value: &str) -> Option<Duration> {
    let value = value.trim();
    value
        .parse::<u64>()
        .ok()
        .map(Duration::from_secs)
        .or_else(|| until(value))
}

/// The address of a cloud's metadata service, which hands out the keys of the machine, and of a few that are used like it.
fn is_metadata(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            (a == 169 && b == 254)
                || v4 == Ipv4Addr::new(100, 100, 100, 200)
                || v4 == Ipv4Addr::new(168, 63, 129, 16)
        }
        IpAddr::V6(v6) => {
            v6 == "fd00:ec2::254"
                .parse::<Ipv6Addr>()
                .unwrap_or(Ipv6Addr::UNSPECIFIED)
                || v6
                    .to_ipv4_mapped()
                    .or_else(|| nat64(v6))
                    .is_some_and(|v4| is_metadata(IpAddr::V4(v4)))
        }
    }
}

/// Whether a connection may go to an address: never this PC, an address that leads nowhere, a link-local one or a metadata one; a
/// public service not to a private network either.
pub fn may_reach(ip: IpAddr, reach: Reach) -> bool {
    // An address inside another (`::ffff:127.0.0.1`, `64:ff9b::7f00:1`) is judged as the one inside.
    let ip = match ip {
        IpAddr::V6(v6) => v6
            .to_ipv4_mapped()
            .or_else(|| nat64(v6))
            .map_or(ip, IpAddr::V4),
        v4 => v4,
    };
    if is_metadata(ip) {
        return false;
    }
    let never = match ip {
        IpAddr::V4(v4) => {
            let [a, ..] = v4.octets();
            a == 0 || v4.is_loopback() || v4.is_link_local() || a >= 224
        }
        IpAddr::V6(v6) => {
            let w = v6.segments();
            v6.is_unspecified()
                || v6.is_loopback()
                || (w[0] & 0xffc0) == 0xfe80
                || w[0] >> 8 == 0xff
                // ::a.b.c.d holds an IPv4 address.
                || (w[..6].iter().all(|x| *x == 0) && w[6] != 0)
                // Left here, so `nat64` did not decode it: nothing under the prefix that is not `64:ff9b::/96` goes.
                || (w[0] == 0x64 && w[1] == 0xff9b)
        }
    };
    if never {
        return false;
    }
    reach == Reach::Typed || !private(ip)
}

/// The IPv4 address inside one of the well-known NAT64 prefix (`64:ff9b::/96`).
fn nat64(v6: Ipv6Addr) -> Option<Ipv4Addr> {
    let w = v6.segments();
    (w[0] == 0x64 && w[1] == 0xff9b && w[2..6].iter().all(|x| *x == 0)).then(|| {
        let [a, b] = w[6].to_be_bytes();
        let [c, d] = w[7].to_be_bytes();
        Ipv4Addr::new(a, b, c, d)
    })
}

/// A home or office network: private, shared (carrier-grade) and unique-local addresses.
fn private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            v4.is_private() || (a == 100 && (64..=127).contains(&b))
        }
        IpAddr::V6(v6) => (v6.segments()[0] & 0xfe00) == 0xfc00,
    }
}

#[cfg(test)]
mod tests;
