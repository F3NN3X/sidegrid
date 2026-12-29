//! Where a device on the user's own network is, for what isn't asked by http. Such a question has no certificate, and a device that anybody
//! could reach isn't one of theirs.
use super::{Fail, Net, Reach, is_metadata, may_reach, private};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

const ELSEWHERE: Fail = Fail::Refused("it is not on this network");

/// An address of this PC, the bits of it that are those of its network, and whether it is that of a line to a provider.
type Own = (IpAddr, u8, bool);

/// Whether a public address is that of a neighbour all the same: in a network that one of this PC's own cards is in. So it is at a school
/// that gives public ones, with IPv6 at home, and with a VPN for friends.
pub(crate) fn is_beside(ip: IpAddr) -> bool {
    is_beside_one(ip, &networks())
}

fn is_beside_one(ip: IpAddr, networks: &[Own]) -> bool {
    let is_so = |own: IpAddr, bits: u8| match (ip.to_canonical(), own.to_canonical()) {
        (IpAddr::V4(ip), IpAddr::V4(own)) => {
            let first = own.octets()[0];
            // Hamachi and Radmin VPN each have one of the largest there are for all their users. Any other that wide is a mistake.
            let least = if matches!(first, 25 | 26) { 8 } else { 16 };
            (least..=32).contains(&bits) && (ip.to_bits() ^ own.to_bits()) >> (32 - bits) == 0
        }
        // At home the first half is the network, also where Windows was told of one address alone. Teredo gives strangers one.
        (IpAddr::V6(ip), IpAddr::V6(own)) => {
            bits >= 64
                && ip.segments()[..4] == own.segments()[..4]
                && ip.segments()[..2] != [0x2001, 0]
        }
        _ => false,
    };
    let homes = networks.iter().filter(|(.., is_line)| !is_line);
    homes.into_iter().any(|(own, bits, _)| is_so(*own, *bits))
}

/// This PC itself, or the address that every device in one of its networks listens to.
fn is_here_or_all(ip: IpAddr, networks: &[Own]) -> bool {
    let all_of = |own: Ipv4Addr, bits: u8| {
        let hosts = u32::MAX.checked_shr(bits.into()).unwrap_or(0);
        // A network of one or two has no such address.
        (hosts > 1).then(|| Ipv4Addr::from(u32::from(own) | hosts))
    };
    networks.iter().any(|(own, bits, _)| {
        *own == ip || matches!((own, ip), (IpAddr::V4(own), IpAddr::V4(ip)) if all_of(*own, *bits) == Some(ip))
    })
}

#[cfg(windows)]
fn networks() -> Vec<Own> {
    crate::win::system::networks()
}

#[cfg(not(windows))]
fn networks() -> Vec<Own> {
    Vec::new()
}

impl Net {
    /// The one address of a device by its name or address. The name is looked up once, and refused when it leads anywhere else too.
    pub async fn near(&self, host: &str, port: u16) -> Result<SocketAddr, Fail> {
        let ips = match host.trim_matches(['[', ']']).parse() {
            Ok(ip) => vec![ip],
            Err(_) => self.look_up(host, port).await?,
        };
        let ips: Vec<IpAddr> = ips.iter().map(IpAddr::to_canonical).collect();
        let networks = networks();
        let is_fine = |ip: &IpAddr| match self.relaxed {
            true => !is_metadata(*ip),
            false => {
                may_reach(*ip, Reach::Typed) && private(*ip) && !is_here_or_all(*ip, &networks)
            }
        };
        if !ips.iter().all(is_fine) {
            return Err(ELSEWHERE);
        }
        let first = ips.iter().find(|ip| ip.is_ipv4()).or(ips.first());
        first.map(|ip| (*ip, port).into()).ok_or(ELSEWHERE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_a_device_on_the_own_network_is_near() {
        let net = Net::build(false).expect("a client");
        let ip = |text: &str| text.parse::<IpAddr>().expect("an address");
        for elsewhere in [
            "127.0.0.1",
            "::1",
            "::ffff:127.0.0.1",
            "0.0.0.0",
            "8.8.8.8",
            "169.254.1.1",
            "224.0.0.1",
            "255.255.255.255",
            "[fe80::1]",
            "2001:4860:4860::8888",
            "64:ff9b::c0a8:114",
            "fd00:ec2::254",
        ] {
            assert_eq!(
                net.near(elsewhere, 161).await,
                Err(ELSEWHERE),
                "{elsewhere}"
            );
        }
        let near = net.near("[fd12:3456::9]", 1161).await;
        assert_eq!(near, Ok((ip("fd12:3456::9"), 1161).into()));

        let leads = |name: &str, all: &[&str]| {
            let all = all.iter().map(|one| ip(one)).collect();
            let mut names = net.names.lock().expect("kept");
            names.insert(name.into(), vec![all]);
        };
        leads("nas.test", &["fd12:3456::9", "10.254.253.9"]);
        leads("both.test", &["10.254.253.9", "8.8.8.8"]);
        leads("here.test", &["10.254.253.9", "127.0.0.1"]);
        leads("none.test", &[]);
        let near = net.near("nas.test", 161).await;
        assert_eq!(near, Ok((ip("10.254.253.9"), 161).into()));
        for name in ["both.test", "here.test", "none.test"] {
            assert_eq!(net.near(name, 161).await, Err(ELSEWHERE), "{name}");
        }
    }

    #[test]
    fn this_pc_and_what_everybody_listens_to_are_known() {
        let networks = [
            ("10.0.1.5".parse().expect("an address"), 23, false),
            ("10.8.0.2".parse().expect("an address"), 32, false),
        ];
        for (ip, is_one) in [
            ("10.0.1.5", true),
            ("10.0.1.255", true),
            ("10.0.0.255", false),
            ("10.0.1.6", false),
            ("10.8.0.2", true),
            ("10.8.0.3", false),
        ] {
            let ip = ip.parse().expect("an address");
            assert_eq!(is_here_or_all(ip, &networks), is_one, "{ip}");
        }
    }

    #[test]
    fn a_public_address_is_near_only_in_a_network_of_ones_own() {
        let near = |ip: &str, own: &str, bits: u8, is_line: bool| {
            let [ip, own] = [ip, own].map(|one| one.parse().expect("an address"));
            is_beside_one(ip, &[(own, bits, is_line)])
        };
        // Hamachi, Radmin VPN, a school, and IPv6 at home.
        assert!(near("25.9.8.7", "25.1.2.3", 8, false));
        assert!(near("26.9.8.7", "26.1.2.3", 8, false));
        assert!(near("131.108.9.9", "131.108.1.1", 16, false));
        assert!(near("2a00:1:2:3::9", "2a00:1:2:3::1", 128, false));
        assert!(near("::ffff:25.9.8.7", "25.1.2.3", 8, false));
        for (ip, own, bits, is_line) in [
            ("9.9.9.9", "25.1.2.3", 8, false),
            ("131.109.1.1", "131.108.1.1", 16, false),
            // A mistake of a driver, and everybody at the provider.
            ("9.9.9.9", "8.8.8.8", 0, false),
            ("9.9.9.9", "9.1.1.1", 8, false),
            ("9.9.9.9", "9.9.9.8", 24, true),
            ("9.9.9.9", "9.9.9.8", 32, false),
            ("2a00:1:2:4::9", "2a00:1:2:3::1", 64, false),
            ("2a00:1:2:3::9", "2a00:1:2:3::1", 0, false),
            ("2001:0:1:2::9", "2001:0:1:2::1", 64, false),
        ] {
            assert!(!near(ip, own, bits, is_line), "{ip} {own}/{bits}");
        }
    }
}
