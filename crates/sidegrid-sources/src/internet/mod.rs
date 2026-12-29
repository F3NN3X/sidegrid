//! Where the connection to the internet has trouble: at this PC, at the router, at the provider's first hop or behind it. Each is sent an
//! echo every two seconds, only while somebody looks. No address of any of them is published or logged.
mod judge;
#[cfg(test)]
mod tests;
mod ways;

use crate::Stop;
use crate::host::{Context, Run, Source};
use crate::reading::{Reading, State, finite};
use crate::ticker::every;
use judge::{Echoes, How, PARTS, blame, judge, through_vpn};
use serde_json::{Value, json};
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::task::JoinHandle;
use tokio::time::Instant;
use ways::{Answer, Way, Ways, Windows};

/// Cloudflare's public resolver, by both of its addresses. Its own pages name them for testing a connection.
const OUTSIDE: [Ipv4Addr; 2] = [Ipv4Addr::new(1, 1, 1, 1), Ipv4Addr::new(1, 0, 0, 1)];
/// Where echoes are shut off, connecting to this port says the same.
const PORT: u16 = 443;
const EVERY: Duration = Duration::from_secs(2);
/// When nobody looked, or the PC slept, for this long, what was before says nothing of now.
const PAUSED: Duration = Duration::from_secs(10);
/// After so many in a row without an answer the next way out is tried.
const NEXT: usize = 3;
/// While connecting is what says whether the internet is there, an echo is tried again each time after so many rounds.
const ECHO: usize = 15;
/// The provider's first hop is looked for up to so many hops away, and again after this long when nobody answered there.
const HOPS: u8 = 6;
const AGAIN: Duration = Duration::from_secs(60);
/// As far as an echo goes that isn't to be sent back on the way.
const FAR: u8 = 128;
const NAMES: [(&str, &str); 4] = [
    ("pc", "This PC"),
    ("router", "Router"),
    ("provider", "Provider"),
    ("internet", "Internet"),
];

pub struct Internet<W: Ways = Windows>(Arc<W>);

impl Default for Internet {
    fn default() -> Self {
        Self(Arc::new(Windows))
    }
}

/// Whether an address is one of a home network. The provider begins at the first that isn't.
fn is_home(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.is_link_local() || ip.is_loopback()
}

/// After how many hops the provider's network begins, looked for from this one on. None: nobody there says who he is.
async fn provider<W: Ways>(ways: Arc<W>, to: Ipv4Addr, first: u8) -> Option<u8> {
    for hops in first..=HOPS {
        let Some(answer) = ways.echo(to, hops).await else {
            continue;
        };
        if answer.is_there {
            return None;
        }
        if !is_home(answer.from) {
            return Some(hops);
        }
    }
    None
}

/// The time of an answer that came from where the echo was sent to.
fn there(answer: Option<Answer>) -> Option<f64> {
    answer.filter(|answer| answer.is_there).map(|own| own.ms)
}

/// What is known of the network that this PC is in now.
#[derive(Default)]
struct Known {
    way: Option<Way>,
    router: Echoes,
    provider: Echoes,
    internet: Echoes,
    /// The provider begins after so many hops.
    hops: Option<u8>,
    looks: Option<JoinHandle<Option<u8>>>,
    looked: Option<Instant>,
    /// It was looked which network that is. Before, nothing is known of it, also not that there is none.
    is_found: bool,
    /// Which way out is asked: two by echo, and then the same two by connecting.
    out: usize,
    /// How many rounds it was asked by connecting.
    connected: usize,
    /// There is no way out but by IPv6.
    is_ipv6: bool,
}

impl Known {
    fn clear(&mut self) {
        for echoes in [&mut self.router, &mut self.provider, &mut self.internet] {
            echoes.clear();
        }
        // An echo is tried first again: it says more.
        (self.out, self.connected) = (0, 0);
        self.is_found = false;
    }

    fn is_by_echo(&self) -> bool {
        self.out < OUTSIDE.len()
    }

    /// One round of echoes, all at once.
    async fn ask<W: Ways>(&mut self, ways: &Arc<W>) {
        let way = OUTSIDE.iter().find_map(|to| ways.way(*to));
        if way != self.way {
            // Another network: nothing that was known holds there.
            if let Some(looks) = self.looks.take() {
                looks.abort();
            }
            *self = Self {
                way,
                ..Self::default()
            };
        }
        self.is_found = true;
        let Some(way) = way else {
            self.is_ipv6 = ways.has_ipv6();
            return;
        };
        if self.looks.as_ref().is_some_and(JoinHandle::is_finished)
            && let Some(looks) = self.looks.take()
        {
            self.hops = looks.await.ok().flatten();
        }
        let to = OUTSIDE[self.out % OUTSIDE.len()];
        let is_time = self.looked.is_none_or(|at| at.elapsed() >= AGAIN);
        if !way.is_vpn && self.hops.is_none() && self.looks.is_none() && is_time {
            self.looked = Some(Instant::now());
            // A line that this PC dials itself has no router before the provider.
            let first = if way.router.is_some() { 2 } else { 1 };
            self.looks = Some(tokio::spawn(provider(Arc::clone(ways), to, first)));
        }
        let near = async {
            match way.router.filter(|_| !way.is_vpn) {
                Some(router) => ways.echo(router, FAR).await,
                None => None,
            }
        };
        let middle = async {
            match self.hops {
                Some(hops) => ways.echo(to, hops).await,
                None => None,
            }
        };
        if !self.is_by_echo() {
            self.connected += 1;
            // The line can have been away, and is back: only an echo says how much is lost.
            if self.connected.is_multiple_of(ECHO)
                && let Some(ms) = there(ways.echo(to, FAR).await)
            {
                self.out %= OUTSIDE.len();
                self.internet.clear();
                self.internet.take(Some(ms));
                return;
            }
        }
        let is_by_echo = self.is_by_echo();
        let far = async {
            if is_by_echo {
                return there(ways.echo(to, FAR).await);
            }
            ways.connect(SocketAddr::new(to.into(), PORT)).await
        };
        let (near, middle, far) = tokio::join!(near, middle, far);
        self.router.take(near.map(|answer| answer.ms));
        if self.hops.is_some() {
            self.provider.take(middle.map(|answer| answer.ms));
        }
        self.internet.take(far);
        let missed = self.internet.missed();
        if missed > 0 && missed.is_multiple_of(NEXT) {
            self.out = (self.out + 1) % (2 * OUTSIDE.len());
        }
    }

    fn readings(&self) -> Vec<Reading> {
        let round = |n: f64| finite((n * 10.0).round() / 10.0);
        let is_vpn = self.way.is_some_and(|way| way.is_vpn);
        let router = self.way.and_then(|way| way.router).filter(|_| !is_vpn);
        let parts = [
            router.map(|_| &self.router),
            self.hops.map(|_| &self.provider),
            self.way.map(|_| &self.internet),
        ];
        let how = judge(parts);
        let pc = match self.way {
            _ if !self.is_found => "waiting",
            None if !self.is_ipv6 => "off",
            _ => "ok",
        };
        // Whoever connects sends again what was lost, so nothing is known of that.
        let lost = |at: usize| {
            let own = parts[at].filter(|_| at < 2 || self.is_by_echo())?;
            own.lost().filter(|_| how[at] >= How::Ok)
        };
        let ms = |at: usize| parts[at].filter(|_| how[at] >= How::Ok)?.ms();
        let of = |n: Option<f64>| n.map_or(Value::Null, round);
        let mut rows = vec![json!({
            "id": NAMES[0].0, "name": NAMES[0].1,
            "state": pc, "ms": null, "lost": null,
        })];
        for at in 0..PARTS.len() {
            let (id, name) = NAMES[at + 1];
            let state = if is_vpn && at < 2 {
                "vpn"
            } else {
                how[at].word()
            };
            rows.push(json!({ "id": id, "name": name, "state": state, "ms": of(ms(at)), "lost": of(lost(at)) }));
        }
        let state = match self.way {
            _ if !self.is_found => "waiting".into(),
            Some(_) if is_vpn => through_vpn(how[2]).into(),
            Some(_) => blame(how),
            None if self.is_ipv6 => "ipv6".into(),
            None => "link".into(),
        };
        vec![
            Reading::new("internet.state", state),
            Reading::new("internet.ms", of(ms(2))),
            Reading::new("internet.lost", of(lost(2))),
            Reading::new("internet.parts", rows),
        ]
    }
}

impl<W: Ways> Source for Internet<W> {
    fn id(&self) -> &'static str {
        "internet"
    }

    fn declares(&self) -> &'static [&'static str] {
        &["internet"]
    }

    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(self.read(context))
    }
}

impl<W: Ways> Internet<W> {
    async fn read(&self, context: &Context) -> Result<(), Stop> {
        let mut known = Known::default();
        let mut ticker = every(EVERY);
        let mut last: Option<Instant> = None;
        context.state(State::Ok { note: None });
        loop {
            tokio::select! {
                _ = ticker.tick() => {}
                () = context.stopped() => return Ok(()),
            }
            if !context.wanted("internet.*") {
                continue;
            }
            if last.is_none_or(|last| last.elapsed() >= PAUSED) {
                known.clear();
                // There is something to see at once, and it says that nothing is known yet.
                context.publish(known.readings());
            }
            known.ask(&self.0).await;
            last = Some(Instant::now());
            context.publish(known.readings());
        }
    }
}
