//! The one way out, for the sources that reach beyond this PC (weather, calendars). One client, with limits on size and time, and
//! rules a source cannot go around:
//!
//! - A public service is reached only by https, and never at an address of a home or office network. An address that somebody
//!   typed may be on their own network, and by http.
//! - Never this PC itself, a link-local address, or a cloud's metadata address, however the name is spelt. The name is looked up
//!   once, every address it gives is checked, and the connection goes to one of those: the name is never looked up again by the
//!   connection, so it cannot give another answer then.
//! - At most 3 redirects, each only to the same host and only by https (the same port, or port 80 to 443).
//! - What somebody typed goes by http only to their own network: on the way to a public address anybody could read it.
//! - One request at a time to a host. After a failure the address that failed waits longer each time (up to an hour), longer still
//!   when the host says so; only a 429, a 503 and no connection at all hold the whole host, so one dead link stops no other.
//!   While Windows says that this PC has no internet, the wait stays under a minute.
//!   What a person asks for doesn't wait for that, unless the host asked for the wait. It is at most one ask in 2 s per address.
//!   Signing in and staying signed in have a [`Pace`] of their own.
//! - The certificate of a server is held against Windows' list. One that a server on the user's own network signed itself is taken
//!   only when the user accepted it, and then no other one. When its name leads anywhere else, too, none is.
//! - `ETag` and `If-Modified-Since` are sent back, so that a host can say that nothing changed.
//!
//! What is asked for is never in what an error says: an address can hold a key.
pub mod certificate;
mod frames;
pub mod live;
pub(crate) mod near;
pub mod pace;
mod packed;
mod plain;
pub mod range;
pub mod service;
pub mod socket;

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
/// What a server that has a picture somebody named is told: which program asks, and neither its version nor where it is from.
const OUTSIDE_AGENT: &str = "Mozilla/5.0 (compatible; Sidegrid)";
/// The whole of a request, redirects included.
const TIMEOUT: Duration = Duration::from_secs(20);
const CONNECT: Duration = Duration::from_secs(8);
const TOO_LARGE: &str = "the answer is too large";
const REDIRECTS: usize = 3;
/// The wait after a first failure; it doubles after each, up to an hour.
const FIRST_WAIT: Duration = Duration::from_secs(30);
const LONGEST_WAIT: Duration = Duration::from_secs(3600);
/// The longest wait when there was no connection at all.
const LONGEST_NO_CONNECTION: Duration = Duration::from_secs(900);
/// The wait while this PC itself has no internet, any of these: then no service is asked, whatever is tried. By chance, so that a street
/// that gets its internet back doesn't ask all at once. A service that is down has the longer waits above.
const OFFLINE: std::ops::RangeInclusive<u64> = 30_000..=60_000;
/// A wait that ended this long ago is forgotten, so that the addresses of links that were removed do not stay.
const FORGET_AFTER: Duration = Duration::from_secs(7200);

/// Why a typed address isn't asked by http when it is a public one.
const OPEN: &str = "Use the encrypted link starting with https://.";

/// Who sent the address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// A service of the program's own choosing: https, and not a private network.
    Public,
    /// An address that somebody typed. It may be on their own network, and only there by http.
    Typed,
}

/// What the waits after a failure are for who asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    /// Each of them is waited for.
    Waits,
    /// Somebody presses a button: only a wait that the host asked for counts.
    Person,
    /// Who asks knows itself how often. Only for as long as the host said is there a wait.
    Own,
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

/// What is left of a wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Left {
    pub time: Duration,
    /// The host asked for it (429, 503).
    pub asked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Fail {
    /// Not asked: the last answer was a failure and the wait is not over.
    Wait(Left),
    /// Not asked: the address is not one that may be reached.
    Refused(&'static str),
    /// Asked, and it went wrong. The text says what, never where.
    Error(String),
    /// Not asked: the server's certificate is not one that is known, or not the one that was accepted. This is its fingerprint.
    Certificate(String),
}

const NO_NAME: &str = "the name was not found";
pub(crate) const NO_CONNECTION: &str = "it could not be reached";

/// Whether a failure with this text is one of the whole host: nothing else that is asked of it goes better now.
pub fn is_no_host(why: &str) -> bool {
    [NO_NAME, NO_CONNECTION].contains(&why)
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Wait(left) => {
                write!(f, "waiting {} s after a failure", left.time.as_secs())
            }
            Self::Refused(why) => f.write_str(why),
            Self::Error(why) => f.write_str(why),
            Self::Certificate(_) => f.write_str("untrusted certificate"),
        }
    }
}

/// The failures of one address, or of a whole host, and how long nothing is asked after the last.
#[derive(Default)]
struct Spot {
    failures: u32,
    not_before: Option<Instant>,
    /// The host asked for this wait, so nobody goes around it.
    asked: bool,
    /// Until when, as the host said itself.
    named: Option<Instant>,
}

impl Spot {
    fn wait(&self) -> Option<Left> {
        let time = self.not_before?.checked_duration_since(Instant::now())?;
        let asked = self.asked;
        (!time.is_zero()).then_some(Left { time, asked })
    }

    /// What is left of the wait that the host said the time of.
    fn named(&self) -> Option<Left> {
        let time = self.named?.checked_duration_since(Instant::now())?;
        (!time.is_zero()).then_some(Left { time, asked: true })
    }

    /// A wait that the host said the time of and that is still on is made no shorter by this.
    fn failed(&mut self, asked: Option<Duration>, longest: Duration) {
        let now = Instant::now();
        self.failures = self.failures.saturating_add(1);
        let wait = FIRST_WAIT
            .saturating_mul(1u32 << self.failures.min(8).saturating_sub(1))
            .max(asked.unwrap_or_default())
            .min(longest);
        let before = self.named.filter(|at| *at > now);
        self.named = before.max(asked.map(|asked| now + asked.min(longest)));
        self.not_before = self.named.max(Some(now + wait));
        self.asked = before.is_some();
    }

    /// This PC has no internet. That is no failure of the host, so it makes no later wait longer.
    fn offline(&mut self) {
        self.asked &= self.wait().is_some();
        let mut bytes = [0; 8];
        let any = getrandom::fill(&mut bytes).map_or(0, |()| u64::from_ne_bytes(bytes));
        let wait = OFFLINE.start() + any % (OFFLINE.end() - OFFLINE.start() + 1);
        let until = Instant::now() + Duration::from_millis(wait);
        self.not_before = self.not_before.max(Some(until));
    }
}

#[derive(Default)]
struct Origin {
    /// Held for as long as a request to this host is out.
    gate: Arc<tokio::sync::Mutex<()>>,
    /// The wait that every address on the host has.
    held: Spot,
}

/// Who waits for whom, and what a failure is remembered under.
struct Turn {
    host: String,
    address: String,
    /// It waits for nobody else, and nobody for it. A wait that the host asked for counts all the same.
    aside: bool,
}

impl Turn {
    /// What everybody has in common who asks this host.
    fn of(url: &Url) -> Self {
        Self {
            host: gate_key(url),
            address: address_key(url),
            aside: false,
        }
    }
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

impl Pinned {
    /// From here on the name in this address leads there, and nowhere else.
    fn pin(&self, url: &Url, ips: Vec<IpAddr>) {
        if let Some(url::Host::Domain(name)) = url.host() {
            let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            all.insert(name.to_ascii_lowercase(), ips);
        }
    }
}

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
    /// The clients for addresses that somebody typed, by how they are asked.
    typed: Mutex<HashMap<String, Arc<certificate::Typed>>>,
    /// What a test has a name lead to, one answer after the other. The last one stays.
    #[cfg(test)]
    names: Mutex<HashMap<String, Vec<Vec<IpAddr>>>>,
    /// Only a test turns the rules about http and this PC off, to reach a stand-in server on it.
    relaxed: bool,
    /// Whether this PC has no internet. Windows says it, or a test.
    is_offline: fn() -> bool,
    /// Where a test has everything go that isn't on this PC.
    #[cfg(feature = "stand-in")]
    instead: Option<SocketAddr>,
}

/// From here on nothing leaves this PC: what is asked of any host is asked of this one. For tests, before anything is asked.
#[cfg(feature = "stand-in")]
pub fn stand_in(at: SocketAddr) {
    for (all, agent) in [(&SHARED, AGENT), (&OUTSIDE, OUTSIDE_AGENT)] {
        let net = Net::build_as(true, agent).map(|mut net| {
            net.instead = Some(at);
            Arc::new(net)
        });
        assert!(all.set(net).is_ok(), "nothing was asked before");
    }
}

/// What every client has in common.
fn builder(pinned: &Arc<Pinned>) -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .user_agent(AGENT)
        .timeout(TIMEOUT)
        .connect_timeout(CONNECT)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .pool_max_idle_per_host(0)
        .dns_resolver(Arc::clone(pinned))
}

/// The crypto of rustls is chosen once for the process.
static PROVIDER: std::sync::Once = std::sync::Once::new();
static SHARED: OnceLock<Result<Arc<Net>, String>> = OnceLock::new();
static OUTSIDE: OnceLock<Result<Arc<Net>, String>> = OnceLock::new();

impl Net {
    /// The client that every source shares.
    pub fn shared() -> Result<Arc<Self>, String> {
        SHARED
            .get_or_init(|| Self::build(false).map(Arc::new))
            .clone()
    }

    /// The client for the pictures that a screen names. It is apart from the others: what a name leads to for something that somebody typed
    /// is no way for these, and a host that is waited for holds up no source.
    pub fn outside() -> Result<Arc<Self>, String> {
        OUTSIDE
            .get_or_init(|| Self::build_as(false, OUTSIDE_AGENT).map(Arc::new))
            .clone()
    }

    /// One that reaches a server on this PC, for tests.
    #[cfg(any(test, feature = "stand-in"))]
    pub fn relaxed() -> Arc<Self> {
        Arc::new(Self::build(true).expect("a client"))
    }

    fn build(relaxed: bool) -> Result<Self, String> {
        Self::build_as(relaxed, AGENT)
    }

    fn build_as(relaxed: bool, agent: &str) -> Result<Self, String> {
        // ring has no post-quantum key exchange, which rustls says by deprecating it; it is what builds without a C compiler.
        #[allow(deprecated)]
        PROVIDER.call_once(|| {
            let _ = rustls::crypto::ring::default_provider().install_default();
        });
        let pinned = Arc::new(Pinned::default());
        let client = builder(&pinned)
            .user_agent(agent)
            .build()
            .map_err(|_| "the client for the internet could not be made".to_string())?;
        Ok(Self {
            client,
            pinned,
            hosts: Mutex::default(),
            spots: Mutex::default(),
            typed: Mutex::default(),
            #[cfg(test)]
            names: Mutex::default(),
            relaxed,
            is_offline: crate::win::internet::is_away,
            #[cfg(feature = "stand-in")]
            instead: None,
        })
    }

    /// The address that is really asked.
    fn target(&self, url: &Url) -> Url {
        #[cfg(feature = "stand-in")]
        if let Some(at) = self.instead.filter(|_| !is_here(url)) {
            let mut url = url.clone();
            let _ = url.set_scheme("http");
            let _ = url.set_ip_host(at.ip());
            let _ = url.set_port(Some(at.port()));
            return url;
        }
        url.clone()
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
        self.ask(url, reach, accept, known, largest, Pace::Waits)
            .await
    }

    /// The same, now that a person asks for it: how it went before counts no more, but for a wait the host asked for.
    pub async fn get_now(
        &self,
        url: &Url,
        reach: Reach,
        accept: &str,
        known: Option<&Validators>,
        largest: usize,
    ) -> Result<Answer, Fail> {
        self.ask(url, reach, accept, known, largest, Pace::Person)
            .await
    }

    async fn ask(
        &self,
        url: &Url,
        reach: Reach,
        accept: &str,
        known: Option<&Validators>,
        largest: usize,
        pace: Pace,
    ) -> Result<Answer, Fail> {
        self.rule(url, reach)?;
        let sent = self.fetch(url, reach, accept, known, largest);
        self.in_turn(Turn::of(url), pace, TIMEOUT, sent).await
    }

    /// Asks once nobody else asks this host, unless a wait is on, and remembers how it went.
    async fn in_turn<T>(
        &self,
        Turn {
            host,
            address,
            aside,
        }: Turn,
        pace: Pace,
        longest: Duration,
        sent: impl Future<Output = Result<T, (Fail, Held)>>,
    ) -> Result<T, Fail> {
        let by_person = pace == Pace::Person;
        if by_person {
            self.forget(&host, &address);
        }
        let gate = self.gate(&host, &address, pace)?;
        // One at a time to a host: a second caller waits here, and then finds out whether the first one failed.
        let _one = if aside { None } else { Some(gate.lock().await) };
        if by_person {
            self.forget(&host, &address);
        }
        self.gate(&host, &address, pace)?;
        if by_person {
            pace::turn(&address).await;
        } else {
            // What a person looks for can be behind the question mark, and is noted nowhere.
            let end = address.find('?').filter(|_| pace == Pace::Own);
            pace::note(&address[..end.unwrap_or(address.len())]);
        }
        let sent = tokio::time::timeout(longest, sent)
            .await
            .unwrap_or_else(|_| {
                Err((
                    Fail::Error("it did not answer in time".into()),
                    Held::default(),
                ))
            });
        let is_offline =
            matches!(&sent, Err((_, held)) if held.no_connection) && (self.is_offline)();
        let mut hosts = self.hosts.lock().unwrap_or_else(PoisonError::into_inner);
        let mut spots = self.spots.lock().unwrap_or_else(PoisonError::into_inner);
        match &sent {
            Err((Fail::Wait(_) | Fail::Refused(_) | Fail::Certificate(_), _)) => {}
            Ok(_) => {
                spots.remove(&address);
                // One that was sent before the host asked to wait says nothing of that.
                let origin = hosts.get_mut(&host);
                if let Some(origin) = origin.filter(|origin| origin.held.named().is_none()) {
                    origin.held = Spot::default();
                }
            }
            Err((Fail::Error(_), _)) if is_offline => {
                hosts.entry(host).or_default().held.offline();
            }
            Err((Fail::Error(_), held)) if held.host => {
                let longest = if held.no_connection {
                    LONGEST_NO_CONNECTION
                } else {
                    LONGEST_WAIT
                };
                let spot = &mut hosts.entry(host).or_default().held;
                spot.failed(held.asked, longest);
                spot.asked |= !held.no_connection;
            }
            // Who asks at its own pace waits for no address, so none is kept: a plugin can make up any number of them.
            Err((Fail::Error(_), _)) if pace == Pace::Own => {}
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

    /// Lets go of the waits of this address and its host that the host didn't ask for.
    fn forget(&self, host: &str, address: &str) {
        let mut hosts = self.hosts.lock().unwrap_or_else(PoisonError::into_inner);
        let mut spots = self.spots.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(origin) = hosts.get_mut(host).filter(|origin| !origin.held.asked) {
            origin.held = Spot::default();
        }
        spots.remove(address);
    }

    /// The PC woke up: what failed before says nothing of now. Only a wait that a host asked for stays.
    fn woke(&self) {
        let mut hosts = self.hosts.lock().unwrap_or_else(PoisonError::into_inner);
        let mut spots = self.spots.lock().unwrap_or_else(PoisonError::into_inner);
        for origin in hosts.values_mut().filter(|origin| !origin.held.asked) {
            origin.held = Spot::default();
        }
        spots.retain(|_, spot| spot.named().is_some());
    }

    /// The same for all the clients there are.
    pub(crate) fn woke_all() {
        let all = [SHARED.get(), OUTSIDE.get()].into_iter().flatten();
        all.flatten().for_each(|net| net.woke());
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
            .map(|left| left.time)
    }

    /// The gate of a host, unless a wait after a failure of the host or of this address is still on.
    fn gate(
        &self,
        host: &str,
        address: &str,
        pace: Pace,
    ) -> Result<Arc<tokio::sync::Mutex<()>>, Fail> {
        let mut hosts = self.hosts.lock().unwrap_or_else(PoisonError::into_inner);
        let origin = hosts.entry(host.to_string()).or_default();
        let spots = self.spots.lock().unwrap_or_else(PoisonError::into_inner);
        let every = || {
            let own = spots.get(address).and_then(Spot::wait);
            origin.held.wait().into_iter().chain(own).max()
        };
        let left = match pace {
            Pace::Own => origin.held.named(),
            _ => every(),
        };
        match left {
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
            return Err(Fail::Refused("HTTPS required for this service"));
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
        let mut target = self.target(url);
        // Pictures are packed already.
        let takes_packed = !accept.starts_with("image/");
        for hop in 0..=REDIRECTS {
            self.allow(&target, reach).await.map_err(not_allowed)?;
            let mut request = self.client.get(target.clone()).header("Accept", accept);
            if takes_packed {
                request = request.header("Accept-Encoding", "gzip");
            }
            if let Some(known) = known {
                if let Some(etag) = &known.etag {
                    request = request.header("If-None-Match", packed::known_tags(etag));
                }
                if let Some(modified) = &known.modified {
                    request = request.header("If-Modified-Since", modified);
                }
            }
            let mut response = request.send().await.map_err(not_sent)?;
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
                    return Err(asked_to_wait(status, header("retry-after").as_deref()));
                }
                _ => return Err(failed(&format!("HTTP {status}"))),
            }
            let validators = Validators {
                etag: header("etag"),
                modified: header("last-modified"),
            };
            let encoding = response.headers().get_all("content-encoding");
            let encoding: Vec<_> = encoding.iter().cloned().collect();
            let mut body = read(&mut response, largest).await?;
            if takes_packed {
                body = packed::unpacked(body, &encoding, largest).await?;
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
        let ips = self.allowed(url, reach).await?;
        self.pinned.pin(url, ips);
        Ok(())
    }

    /// The addresses of a host, when it may be asked. A client goes there once they are pinned for it.
    async fn allowed(&self, url: &Url, reach: Reach) -> Result<Vec<IpAddr>, Fail> {
        // A redirect can bring them too, and they would be sent.
        if reach == Reach::Public && (!url.username().is_empty() || url.password().is_some()) {
            return Err(Fail::Refused("remove credentials from the address"));
        }
        let mut ips = match url.host() {
            Some(url::Host::Ipv4(ip)) => vec![IpAddr::V4(ip)],
            Some(url::Host::Ipv6(ip)) => vec![IpAddr::V6(ip)],
            Some(url::Host::Domain(name)) => {
                let port = url.port_or_known_default().unwrap_or(443);
                self.look_up(name, port).await?
            }
            None => Vec::new(),
        };
        if ips.is_empty() || ips.iter().any(|ip| !self.may_reach(*ip, reach)) {
            return Err(Fail::Refused("it is not an address that may be reached"));
        }
        if url.scheme() == "http" && !self.relaxed {
            ips.retain(|ip| private(inside(*ip)));
            if ips.is_empty() {
                return Err(Fail::Refused(OPEN));
            }
        }
        Ok(ips)
    }

    /// Whether all of these are on the user's own network, where a server can have a certificate that nobody else vouches for.
    fn is_own(&self, ips: &[IpAddr]) -> bool {
        self.relaxed || ips.iter().all(|ip| is_own_network(*ip))
    }

    /// Of a server that has addresses on the user's own network and elsewhere, such as a NAS with one for the internet, only the near
    /// ones are used.
    fn nearest(&self, ips: &mut Vec<IpAddr>) {
        if !self.relaxed && ips.iter().any(|ip| is_own_network(*ip)) {
            ips.retain(|ip| is_own_network(*ip));
        }
    }

    async fn look_up(&self, name: &str, port: u16) -> Result<Vec<IpAddr>, Fail> {
        #[cfg(test)]
        if let Some(all) = self.names.lock().expect("kept").get_mut(name) {
            let is_last = all.len() == 1;
            return Ok(if is_last {
                all[0].clone()
            } else {
                all.remove(0)
            });
        }
        let found = tokio::net::lookup_host((name, port)).await;
        let found = found.map_err(|_| Fail::Error(NO_NAME.into()))?;
        Ok(found.map(|a| a.ip()).collect())
    }

    fn may_reach(&self, ip: IpAddr, reach: Reach) -> bool {
        if self.relaxed {
            return !is_metadata(ip);
        }
        may_reach(ip, reach)
    }
}

/// Whether this is the address of a stand-in on this PC. Never in a program that anybody gets.
pub fn is_stand_in(url: &Url) -> bool {
    #[cfg(feature = "stand-in")]
    let is_one = is_here(url);
    #[cfg(not(feature = "stand-in"))]
    let is_one = {
        let _ = url;
        false
    };
    is_one
}

/// Whether a test wrote the address of a server of its own.
#[cfg(feature = "stand-in")]
fn is_here(url: &Url) -> bool {
    matches!(url.host(), Some(url::Host::Ipv4(ip)) if ip.is_loopback())
}

/// Only a name that cannot be looked up is an error here; the rest is a refusal.
fn not_allowed(fail: Fail) -> (Fail, Held) {
    let host = matches!(fail, Fail::Error(_));
    let held = Held {
        asked: None,
        host,
        no_connection: host,
    };
    (fail, held)
}

fn not_sent(error: reqwest::Error) -> (Fail, Held) {
    let held = Held {
        asked: None,
        host: error.is_connect(),
        no_connection: error.is_connect(),
    };
    (Fail::Error(describe(&error)), held)
}

/// A 429 or a 503, with its `Retry-After`: the whole host is left alone.
fn asked_to_wait(status: u16, after: Option<&str>) -> (Fail, Held) {
    let held = Held {
        asked: after.and_then(retry_after),
        host: true,
        no_connection: false,
    };
    (Fail::Error(format!("HTTP {status}")), held)
}

/// The whole body, unless it is larger than this.
async fn read(response: &mut reqwest::Response, largest: usize) -> Result<Vec<u8>, (Fail, Held)> {
    let failed = |why: &str| (Fail::Error(why.to_string()), Held::default());
    if response
        .content_length()
        .is_some_and(|n| n > largest as u64)
    {
        return Err(failed(TOO_LARGE));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| failed(&describe(&e)))? {
        if body.len() + chunk.len() > largest {
            return Err(failed(TOO_LARGE));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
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
        NO_CONNECTION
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

/// Whether an HTTP date is past. A cookie's can have dashes in it. False for what is no date.
pub fn is_past(date: &str) -> bool {
    let at = jiff::fmt::rfc2822::parse(&date.trim().replace('-', " "));
    at.is_ok_and(|at| at.timestamp() <= jiff::Timestamp::now())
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
                    .or_else(|| translated(v6))
                    .or_else(|| nat64(v6))
                    .or_else(|| six_to_four(v6))
                    .is_some_and(|v4| is_metadata(IpAddr::V4(v4)))
        }
    }
}

/// Whether a connection may go to an address: never this PC, an address that leads nowhere, a link-local one or a metadata one; a
/// public service not to a private network either.
pub fn may_reach(ip: IpAddr, reach: Reach) -> bool {
    let ip = inside(ip);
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
                // What a site had for itself before `fc00::/7`.
                || (w[0] & 0xffc0) == 0xfec0
                // Teredo: where it leads is written in it so that no one sees it.
                || (w[0] == 0x2001 && w[1] == 0)
                // 6to4 leads to the IPv4 address in it, and to a private one of those it goes for nobody.
                || six_to_four(v6).is_some_and(|v4| !may_reach(IpAddr::V4(v4), Reach::Public))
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

/// An address inside another (`::ffff:127.0.0.1`, `::ffff:0:127.0.0.1`, `64:ff9b::7f00:1`) is judged as the one inside.
fn inside(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6
            .to_ipv4_mapped()
            .or_else(|| translated(v6))
            .or_else(|| nat64(v6))
            .map_or(ip, IpAddr::V4),
        v4 => v4,
    }
}

/// The IPv4 address that is written in these two parts.
fn v4(high: u16, low: u16) -> Ipv4Addr {
    Ipv4Addr::from(u32::from(high) << 16 | u32::from(low))
}

/// The IPv4 address inside one of the well-known NAT64 prefix (`64:ff9b::/96`).
fn nat64(v6: Ipv6Addr) -> Option<Ipv4Addr> {
    let w = v6.segments();
    let is_one = w[0] == 0x64 && w[1] == 0xff9b && w[2..6].iter().all(|x| *x == 0);
    is_one.then(|| v4(w[6], w[7]))
}

/// The one inside `::ffff:0:a.b.c.d`, which a translator has for it.
fn translated(v6: Ipv6Addr) -> Option<Ipv4Addr> {
    let w = v6.segments();
    let is_one = w[..4].iter().all(|x| *x == 0) && w[4] == 0xffff && w[5] == 0;
    is_one.then(|| v4(w[6], w[7]))
}

/// The one inside a 6to4 address (`2002::/16`).
fn six_to_four(v6: Ipv6Addr) -> Option<Ipv4Addr> {
    let w = v6.segments();
    (w[0] == 0x2002).then(|| v4(w[1], w[2]))
}

/// Whether this is on the network the PC itself is in.
fn is_own_network(ip: IpAddr) -> bool {
    let ip = inside(ip);
    let is_link_local = match ip {
        IpAddr::V4(v4) => v4.is_link_local(),
        IpAddr::V6(v6) => (v6.segments()[0] & 0xffc0) == 0xfe80,
    };
    is_link_local || private(ip)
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
mod service_tests;
#[cfg(test)]
mod tests;
