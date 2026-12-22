//! One try: what is asked of Windows for it, and what came of it.
use std::future::Future;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::pin::Pin;
use std::task::Poll;
use std::time::Duration;
use tokio::time::{Instant, timeout};

/// How long a name is looked up, and how long a host is waited for.
const WAIT: Duration = Duration::from_secs(2);
/// So many addresses of one name are tried, all at once.
const MOST: usize = 4;
/// What Windows says of a name that nobody has, and of one that has no address.
const NOT_FOUND: [i32; 2] = [11001, 11004];
/// Addresses that are nobody's: only whoever has a way out has a way to them.
const OUTSIDE: [IpAddr; 2] = [
    IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1)),
    IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1)),
];

/// What a try says.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Said {
    /// It answered, after so many ms.
    Answer(f64),
    /// The host is there by name, but nobody answers on this port.
    Nothing,
    /// Nobody has this name.
    NoName,
    /// Whoever knows the names didn't say.
    Unknown,
    /// This PC has no way to it.
    NoNetwork,
}

type Asked<'a, T> = Pin<Box<dyn Future<Output = io::Result<T>> + Send + 'a>>;

pub trait Ways: Send + Sync + 'static {
    fn look_up<'a>(&'a self, host: &'a str) -> Asked<'a, Vec<IpAddr>>;
    fn connect(&self, to: SocketAddr) -> Asked<'_, ()>;
    /// Whether this PC has a network that leads there. Nothing is sent for it.
    fn leads_to(&self, to: IpAddr) -> bool;
}

pub struct Windows;

impl Ways for Windows {
    fn look_up<'a>(&'a self, host: &'a str) -> Asked<'a, Vec<IpAddr>> {
        Box::pin(async move {
            let found = tokio::net::lookup_host((host, 0)).await?;
            Ok(found.map(|at| at.ip()).collect())
        })
    }

    fn connect(&self, to: SocketAddr) -> Asked<'_, ()> {
        Box::pin(async move { tokio::net::TcpStream::connect(to).await.map(|_| ()) })
    }

    fn leads_to(&self, to: IpAddr) -> bool {
        // Connecting a UDP socket only looks up the way.
        let any: IpAddr = match to {
            IpAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
            IpAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
        };
        UdpSocket::bind((any, 0)).is_ok_and(|socket| socket.connect((to, 9)).is_ok())
    }
}

/// The addresses of a host, or why there are none.
async fn addresses(ways: &dyn Ways, host: &str) -> Result<Vec<IpAddr>, Said> {
    if let Ok(ip) = host.parse() {
        return Ok(vec![ip]);
    }
    let found = timeout(WAIT, ways.look_up(host)).await;
    let code = match found {
        Ok(Ok(ips)) if !ips.is_empty() => return Ok(ips),
        Ok(Ok(_)) => Some(NOT_FOUND[1]),
        Ok(Err(why)) => why.raw_os_error(),
        Err(_) => None,
    };
    // Without a network Windows says of every name that nobody has it.
    let is_out = OUTSIDE.iter().any(|ip| ways.leads_to(*ip));
    let is_nobodys = code.is_some_and(|code| NOT_FOUND.contains(&code));
    Err(match (is_out, is_nobodys) {
        (false, _) => Said::NoNetwork,
        (true, true) => Said::NoName,
        (true, false) => Said::Unknown,
    })
}

pub async fn probe(ways: &dyn Ways, host: &str, port: u16) -> Said {
    let ips = match addresses(ways, host).await {
        Ok(ips) => ips,
        Err(said) => return said,
    };
    // A name can have an address of a kind that this PC has no network for, and one where nothing listens on this port.
    let ways_there = || ips.iter().filter(|ip| ways.leads_to(**ip)).take(MOST);
    let mut tries: Vec<_> = ways_there()
        .map(|ip| ways.connect(SocketAddr::new(*ip, port)))
        .collect();
    if tries.is_empty() {
        return Said::NoNetwork;
    }
    let started = Instant::now();
    match timeout(WAIT, first(&mut tries)).await {
        Ok(true) => Said::Answer(started.elapsed().as_secs_f64() * 1000.0),
        // The network can have gone while it was waited for.
        _ if ways_there().next().is_some() => Said::Nothing,
        _ => Said::NoNetwork,
    }
}

/// Whether one of them comes to something, as soon as the first does.
async fn first(tries: &mut Vec<Asked<'_, ()>>) -> bool {
    std::future::poll_fn(|context| {
        let mut has_one = false;
        tries.retain_mut(|one| match one.as_mut().poll(context) {
            Poll::Ready(done) => {
                has_one |= done.is_ok();
                false
            }
            Poll::Pending => true,
        });
        if has_one || tries.is_empty() {
            Poll::Ready(has_one)
        } else {
            Poll::Pending
        }
    })
    .await
}
