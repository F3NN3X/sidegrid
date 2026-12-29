//! Where a device on the user's own network is, for what isn't asked by http. Such a question has no certificate, and a device that anybody
//! could reach isn't one of theirs.
use super::{Fail, Net, Reach, is_metadata, may_reach, private};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

const ELSEWHERE: Fail = Fail::Refused("it is not on this network");

/// This PC itself, or the address that every device in one of its networks listens to.
fn is_here_or_all(ip: IpAddr, networks: &[(IpAddr, u8)]) -> bool {
    let all_of = |own: Ipv4Addr, bits: u8| {
        let hosts = u32::MAX.checked_shr(bits.into()).unwrap_or(0);
        // A network of one or two has no such address.
        (hosts > 1).then(|| Ipv4Addr::from(u32::from(own) | hosts))
    };
    networks.iter().any(|(own, bits)| {
        *own == ip || matches!((own, ip), (IpAddr::V4(own), IpAddr::V4(ip)) if all_of(*own, *bits) == Some(ip))
    })
}

#[cfg(windows)]
fn networks() -> Vec<(IpAddr, u8)> {
    crate::win::system::networks()
}

#[cfg(not(windows))]
fn networks() -> Vec<(IpAddr, u8)> {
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
            ("10.0.1.5".parse().expect("an address"), 23),
            ("10.8.0.2".parse().expect("an address"), 32),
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
}
