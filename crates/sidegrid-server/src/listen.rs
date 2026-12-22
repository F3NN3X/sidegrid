//! Where the server listens: one port, over IPv4 and IPv6 alike. A browser that is asked for `localhost`, or for a name
//! that ends in it, tries `[::1]` first: whoever listens there gets what was meant for the server, and with it the token or a key.
use crate::http::guard::Guard;
use crate::pc::port;
use crate::serve::{Failed, PORT_TAKEN, cannot};
use sidegrid_formats::types::NetworkSettings;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::{Duration, Instant};
use tokio::net::{TcpListener, TcpSocket, TcpStream};

/// The preview app's port. The installed 1.x has 3922.
pub const PORT: u16 = 3932;
/// How long the connections of a server that was here before can keep the port.
const CLOSING: Duration = Duration::from_secs(5);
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
        let Some(six) = &self.six else {
            return self.four.accept().await;
        };
        loop {
            let (stream, from) = tokio::select! {
                accepted = self.four.accept() => accepted,
                accepted = six.accept() => accepted,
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

/// Whether the other end of a connection is on this PC or on its own network. An IPv4 address is behind the router; one of IPv6 can be
/// reached from everywhere when the router lets it.
fn is_near(from: IpAddr, own: IpAddr) -> bool {
    let (IpAddr::V6(from), IpAddr::V6(own)) = (from.to_canonical(), own.to_canonical()) else {
        return true;
    };
    let network = |address: Ipv6Addr| address.to_bits() >> 64;
    // Teredo gives strangers all over the world one network.
    let is_teredo = from.segments()[..2] == [0x2001, 0];
    from.is_loopback()
        || from.is_unicast_link_local()
        || (from.is_unique_local() && own.is_unique_local())
        || (network(from) == network(own) && !is_teredo)
}

pub async fn listen(network: Option<&NetworkSettings>) -> Result<(Listeners, Guard), Failed> {
    let others = network.and_then(|n| n.others).unwrap_or(false);
    let names: Vec<String> = network
        .map(|n| n.names.iter().map(|name| name.to_string()).collect())
        .unwrap_or_default();
    let port = match std::env::var("SIDEGRID_PORT") {
        Ok(port) => port
            .parse()
            .map_err(|_| cannot(format!("SIDEGRID_PORT is no port: {port}")))?,
        Err(_) => network
            .and_then(|n| n.port)
            .and_then(|p| u16::try_from(p).ok())
            .unwrap_or(PORT),
    };
    let began = Instant::now();
    let listeners = loop {
        let e = match both(others, port) {
            Ok(listeners) => break listeners,
            Err(e) => e,
        };
        let owner = port::owner(port);
        if owner.is_none() && began.elapsed() < CLOSING {
            // Nobody listens there: what is left are connections of the last server, and Windows is still closing them. Or any port was
            // asked for, and somebody has the one that was given over IPv6.
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        }
        let taken = match (port::program_on(port), owner) {
            (Some(program), _) => format!("port {port} is in use by {program}"),
            (None, Some(_)) => format!("port {port} is in use by another program"),
            (None, None) => format!("Windows doesn't give out port {port}: {e}"),
        };
        let what = "Close that program, or choose another port in Settings, Network.";
        return Err(Failed(PORT_TAKEN, format!("{taken}. {what}")));
    };
    let pc = std::env::var("COMPUTERNAME").unwrap_or_default();
    Ok((listeners, Guard::new(others, &names, &pc)))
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

    #[test]
    fn only_who_is_near_gets_in_over_ipv6() {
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
            ("::ffff:192.168.1.9", "::ffff:192.168.1.2", true),
        ] {
            let [a, b] = [from, own].map(|text| text.parse().expect("an address"));
            assert_eq!(is_near(a, b), near, "{from} to {own}");
        }
    }
}
