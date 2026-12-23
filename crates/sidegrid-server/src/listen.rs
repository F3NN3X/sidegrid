//! Where the server listens: one port, over IPv4 and IPv6 alike. A browser that is asked for `localhost`, or for a name
//! that ends in it, tries `[::1]` first: whoever listens there gets what was meant for the server, and with it the token or a key.
use crate::pc::port;
use crate::run_file;
use crate::serve::{Failed, PORT_TAKEN, cannot};
use sidegrid_formats::types::NetworkSettings;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio::time::Instant;

/// Where it is when the settings don't say. The real one has 1.x's, the preview another.
pub const PORT: u16 = sidegrid_build::THIS.port;
/// How long the connections of a server that was here before can keep the port.
pub const CLOSING: Duration = Duration::from_secs(5);
/// How long after another program had the port it is tried again.
const AGAIN: Duration = Duration::from_millis(250);
/// What Windows says when IPv6 isn't there at all: WSAEAFNOSUPPORT.
const NO_FAMILY: i32 = 10047;

/// The server's own port, for as long as it runs.
pub struct Listeners {
    pub port: u16,
    four: TcpListener,
    /// None on a PC without IPv6, where nobody else can have it either.
    six: Option<TcpListener>,
}

impl Listeners {
    /// The next connection, over either. One that comes from too far is closed here, before anything of it is read.
    pub async fn accept(&self) -> io::Result<(TcpStream, SocketAddr)> {
        loop {
            let (stream, from) = match &self.six {
                Some(six) => tokio::select! {
                    accepted = self.four.accept() => accepted,
                    accepted = six.accept() => accepted,
                },
                None => self.four.accept().await,
            }?;
            if stream
                .local_addr()
                .is_ok_and(|own| is_near(from.ip(), own.ip()))
            {
                return Ok((stream, from));
            }
        }
    }
}

/// Whether the other end of a connection is on this PC or on its own network. A PC can be reached from everywhere when its router lets it,
/// or when there is none.
fn is_near(from: IpAddr, own: IpAddr) -> bool {
    let (from, own) = match (from.to_canonical(), own.to_canonical()) {
        (IpAddr::V6(from), IpAddr::V6(own)) => (from, own),
        (IpAddr::V4(from), IpAddr::V4(own)) => return is_near_on_ipv4(from, own),
        _ => return false,
    };
    let network = |address: Ipv6Addr| address.to_bits() >> 64;
    // Teredo gives strangers all over the world one network.
    let is_teredo = from.segments()[..2] == [0x2001, 0];
    from.is_loopback()
        || from.is_unicast_link_local()
        || (from.is_unique_local() && own.is_unique_local())
        || (network(from) == network(own) && !is_teredo)
}

/// Those that lead to nobody outside, and the ones beside our own where a network has others. 100.64.0.0/10 is what a VPN such as Tailscale gives.
fn is_near_on_ipv4(from: Ipv4Addr, own: Ipv4Addr) -> bool {
    let [first, second, ..] = from.octets();
    let network = |address: Ipv4Addr| address.to_bits() >> 8;
    from.is_loopback()
        || from.is_private()
        || from.is_link_local()
        || (first == 100 && second & 0xc0 == 64)
        || network(from) == network(own)
}

/// Where the server listens, and for whom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    pub port: u16,
    /// Other devices on the network may connect.
    pub others: bool,
}

impl Spot {
    /// What the settings say. `usual` is the port when they say none.
    pub fn of(network: Option<&NetworkSettings>, usual: u16) -> Self {
        let port = network.and_then(|n| n.port);
        Self {
            port: port.and_then(|p| u16::try_from(p).ok()).unwrap_or(usual),
            others: network.and_then(|n| n.others).unwrap_or(false),
        }
    }
}

/// A port that is the server's, with the token of whoever comes by it: that is good at this port alone, and for as long as it is ours.
#[derive(Clone)]
pub struct Way {
    pub spot: Spot,
    pub token: Arc<str>,
}

impl Way {
    pub fn new(spot: Spot) -> Result<Self, String> {
        let token = run_file::token()?.into();
        Ok(Self { spot, token })
    }
}

/// The port that whoever started the server gave it. The settings' one only counts without it.
pub fn given_port() -> Option<String> {
    std::env::var("SIDEGRID_PORT").ok()
}

/// The names the user gave this PC.
pub fn names_in(network: Option<&NetworkSettings>) -> Vec<String> {
    let names = network.map(|n| n.names.iter().map(|name| name.to_string()).collect());
    names.unwrap_or_default()
}

/// At the start: where the settings say, or whoever started it.
pub async fn listen(network: Option<&NetworkSettings>) -> Result<(Listeners, Spot), Failed> {
    let mut spot = Spot::of(network, PORT);
    if let Some(port) = given_port() {
        spot.port = port
            .parse()
            .map_err(|_| cannot(format!("SIDEGRID_PORT is no port: {port}")))?;
    }
    let listeners = take(spot, CLOSING).await.map_err(nowhere)?;
    spot.port = listeners.port;
    Ok((listeners, spot))
}

/// The server has no port. The app says it in the tray, and what helps on its own page.
pub fn nowhere(why: String) -> Failed {
    Failed(PORT_TAKEN, format!("{why}."))
}

/// Whether the server could have this port on this PC, or why not. It is left again at once.
pub async fn attempt(port: u16) -> Result<(), String> {
    let spot = Spot {
        port,
        others: false,
    };
    // Somebody can have it on another address of this PC only.
    if port::owner(port).is_none() {
        return take(spot, Duration::ZERO).await.map(drop);
    }
    Err(match port::program_on(port) {
        Some(program) => format!("port {port} is in use by {program}"),
        None => format!("port {port} is in use by another program"),
    })
}

/// Has `take` take the port for others than before, once it was left. When that can't be, it is as it was before, unless more could
/// connect then than are to: that is never undone. Then it is tried some more. Why not, when it can't be had at all.
pub async fn again<T>(
    to: Spot,
    from: Spot,
    take: impl AsyncFn(Spot) -> Result<T, String>,
) -> Result<(T, Spot), String> {
    let back = (to.others || !from.others).then_some(from);
    let began = Instant::now();
    loop {
        let why = match take(to).await {
            Ok(taken) => return Ok((taken, to)),
            Err(why) => why,
        };
        if let Some(from) = back {
            return take(from).await.map(|taken| (taken, from));
        }
        if began.elapsed() >= CLOSING {
            return Err(why);
        }
        tokio::time::sleep(AGAIN).await;
    }
}

/// Takes the port, or says who has it. A connection of a server that was there before is waited for this long.
pub async fn take(spot: Spot, patience: Duration) -> Result<Listeners, String> {
    let Spot { port, others } = spot;
    let began = Instant::now();
    loop {
        let e = match both(others, port) {
            Ok(listeners) => return Ok(listeners),
            Err(e) => e,
        };
        let owner = port::owner(port);
        if owner.is_none() && began.elapsed() < patience {
            // Nobody listens there: what is left are connections of the last server, and Windows is still closing them. Or any port was
            // asked for, and somebody has the one that was given over IPv6.
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        }
        return Err(match (port::program_on(port), owner) {
            (Some(program), _) => format!("port {port} is in use by {program}"),
            (None, Some(_)) => format!("port {port} is in use by another program"),
            (None, None) => format!("Windows doesn't give out port {port}: {e}"),
        });
    }
}

/// The port over IPv4 and IPv6: on this PC alone, or on every address it has. The name of this PC leads to those of IPv6 too, so when
/// other devices may connect nobody else is to have one of them.
fn both(others: bool, port: u16) -> io::Result<Listeners> {
    let (host, host_six) = if others {
        (Ipv4Addr::UNSPECIFIED, Ipv6Addr::UNSPECIFIED)
    } else {
        (Ipv4Addr::LOCALHOST, Ipv6Addr::LOCALHOST)
    };
    let four = bind(TcpSocket::new_v4()?, SocketAddr::from((host, port)))?;
    let port = four.local_addr()?.port();
    let six = on_ipv6(SocketAddr::from((host_six, port)));
    let is_there = |e: &io::Error| {
        e.kind() != io::ErrorKind::AddrNotAvailable && e.raw_os_error() != Some(NO_FAMILY)
    };
    match six {
        Ok(six) => Ok(Listeners {
            port,
            four,
            six: Some(six),
        }),
        Err(e) if is_there(&e) => Err(e),
        Err(_) => Ok(Listeners {
            port,
            four,
            six: None,
        }),
    }
}

fn on_ipv6(address: SocketAddr) -> io::Result<TcpListener> {
    let socket = TcpSocket::new_v6()?;
    port::only_ipv6(&socket)?;
    bind(socket, address)
}

fn bind(socket: TcpSocket, address: SocketAddr) -> io::Result<TcpListener> {
    port::keep_to_ourselves(&socket)?;
    socket.bind(address)?;
    socket.listen(1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plain socket of another program, before the server and after it.
    #[tokio::test]
    async fn a_port_is_the_servers_alone() {
        let on = |host: [u8; 4], port| {
            let socket = TcpSocket::new_v4().expect("a socket");
            bind(socket, SocketAddr::from((host, port)))
        };
        let (here, all) = ([127, 0, 0, 2], [0, 0, 0, 0]);
        let theirs = std::net::TcpListener::bind((Ipv4Addr::from(here), 0)).expect("a port");
        let port = theirs.local_addr().expect("its address").port();
        assert!(on(here, port).is_err(), "it was there first");
        assert!(on(all, port).is_err());
        assert_eq!(port::owner(port), Some(std::process::id()));
        drop(theirs);

        let _ours = on(here, port).expect("free again");
        assert!(std::net::TcpListener::bind((Ipv4Addr::from(here), port)).is_err());
        assert!(on(here, port).is_err());
    }

    /// Whoever listens for other devices has Windows' firewall ask the person at the PC, again for each new build. So only GitHub does.
    fn ways() -> &'static [bool] {
        let is_githubs = std::env::var_os("CI").is_some();
        if is_githubs { &[false, true] } else { &[false] }
    }

    #[tokio::test]
    async fn the_port_is_its_own_over_ipv6_too() {
        let there = |host, port| std::net::TcpListener::bind((host, port));
        let (here, all) = (Ipv6Addr::LOCALHOST, Ipv6Addr::UNSPECIFIED);
        let theirs = there(here, 0).expect("a port");
        let port = theirs.local_addr().expect("its address").port();
        for &others in ways() {
            assert!(both(others, port).is_err(), "it was there first");
        }
        assert_eq!(port::owner(port), Some(std::process::id()));
        drop(theirs);
        for &others in ways() {
            let ours = both(others, port).expect("free again");
            assert!(ours.six.is_some() && there(here, port).is_err());
            // With others on this PC's own name leads to all of its addresses.
            assert!(!others || there(all, port).is_err());
            let to = tokio::net::TcpStream::connect((here, port));
            let (to, taken) = tokio::join!(to, ours.accept());
            let taken = taken.expect("over IPv6");
            assert_eq!(to.expect("connected").local_addr().expect("one"), taken.1);
        }
    }

    /// Nothing listens wider than this PC here, also when it is wrong: what would is only written down.
    #[tokio::test(start_paused = true)]
    async fn who_shuts_the_others_out_never_lets_them_in_again() {
        use std::sync::Mutex;
        let theirs = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
        let port = theirs.local_addr().expect("its address").port();
        let spot = |others| Spot { port, others };
        let theirs = Mutex::new(Some(theirs));
        let tries = Mutex::new(Vec::new());
        // The other program ends after so many tries.
        let end = Mutex::new(usize::MAX);
        let take = async |spot: Spot| {
            let count = {
                let mut tries = tries.lock().expect("mine");
                tries.push(spot.others);
                tries.len()
            };
            if count >= *end.lock().expect("mine") {
                drop(theirs.lock().expect("mine").take());
            }
            if spot.others {
                return Ok(None);
            }
            both(false, spot.port).map(Some).map_err(|e| e.to_string())
        };
        let tried = || std::mem::take(&mut *tries.lock().expect("mine"));

        let never = again(spot(false), spot(true), take).await;
        assert!(never.is_err(), "it doesn't listen at all");
        let all = tried();
        assert!(all.len() > 2 && !all.contains(&true), "{all:?}");

        *end.lock().expect("mine") = 3;
        let (listeners, at) = again(spot(false), spot(true), take).await.expect("free");
        assert!(listeners.is_some() && at == spot(false));
        assert_eq!(tried(), [false; 3]);

        // The other way round it is as it was.
        let refused = async |spot: Spot| (!spot.others).then_some(()).ok_or("no".to_string());
        let back = again(spot(true), spot(false), refused).await;
        assert_eq!(back, Ok(((), spot(false))));
    }

    #[test]
    fn it_listens_where_the_settings_say_and_for_this_pc_alone_until_they_say_otherwise() {
        let spot = |json: &str| {
            let network: NetworkSettings = serde_json::from_str(json).expect("settings");
            let Spot { port, others } = Spot::of(Some(&network), 3932);
            (port, others)
        };
        assert_eq!(spot("{}"), (3932, false));
        assert_eq!(spot(r#"{ "port": 5000 }"#), (5000, false));
        assert_eq!(spot(r#"{ "others": true }"#), (3932, true));
        assert!(!Spot::of(None, 3932).others);
    }

    #[test]
    fn only_who_is_near_gets_in() {
        for (from, own, near) in [
            ("::1", "::1", true),
            ("fe80::1", "fe80::2", true),
            ("febf::1", "2001:db8:1:2::1", true),
            ("fec0::1", "2001:db8:1:2::1", false),
            ("fd00:1::1", "fd22:3::1", true),
            ("fc00::1", "2001:db8:1:2::1", false),
            ("2001:db8:1:2::1", "fd22:3::1", false),
            ("2001:db8:1:2::9", "2001:db8:1:2:a:b:c:d", true),
            ("2001:db8:1:3::9", "2001:db8:1:2::1", false),
            ("2a00:1450::1", "2001:db8:1:2::1", false),
            ("2a00:1450::1", "::1", false),
            ("2001:0:1:2::9", "2001:0:1:2::1", false),
            ("192.168.1.9", "192.168.1.2", true),
            ("10.8.0.3", "192.168.1.2", true),
            ("172.31.0.3", "172.16.0.2", true),
            ("172.32.0.3", "172.16.0.2", false),
            ("100.127.0.3", "100.64.0.2", true),
            ("100.128.0.3", "100.64.0.2", false),
            ("127.0.0.1", "127.0.0.1", true),
            ("198.51.100.9", "192.168.1.2", false),
            ("::ffff:198.51.100.9", "::ffff:192.168.1.2", false),
            ("198.51.100.9", "198.51.100.2", true),
            ("::ffff:192.168.1.9", "::ffff:192.168.1.2", true),
        ] {
            let [a, b] = [from, own].map(|text| text.parse().expect("an address"));
            assert_eq!(is_near(a, b), near, "{from} to {own}");
        }
    }
}
