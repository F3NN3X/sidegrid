//! The way out of this PC, and echoes (ping) through Windows' own function for them, which any user may use.
use std::net::{Ipv4Addr, Ipv6Addr};
use std::time::{Duration, Instant};
use windows::Win32::NetworkManagement::IpHelper::{
    GetBestRoute2, GetIfEntry2, ICMP_ECHO_REPLY, IP_OPTION_INFORMATION, IP_SUCCESS,
    IP_TTL_EXPIRED_TRANSIT, IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho, MIB_IF_ROW2,
    MIB_IPFORWARD_ROW2,
};
use windows::Win32::NetworkManagement::Rras::{RASCONNW, RasEnumConnectionsW};
use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6, SOCKADDR_INET};

/// What is sent. Nothing of the user's.
const SAYS: [u8; 8] = *b"sidegrid";

/// The number of the adapter and the address of the router on the way to this address.
pub fn way(to: Ipv4Addr) -> Option<(u64, Option<Ipv4Addr>)> {
    let mut there = SOCKADDR_INET::default();
    there.Ipv4.sin_family = AF_INET;
    there.Ipv4.sin_addr.S_un.S_addr = u32::from_ne_bytes(to.octets());
    let (mut route, mut from) = (MIB_IPFORWARD_ROW2::default(), SOCKADDR_INET::default());
    // SAFETY: all four are there until it comes back, and what is read of the union is of the family that was asked for.
    unsafe {
        GetBestRoute2(None, 0, None, &there, 0, &mut route, &mut from)
            .ok()
            .ok()?;
        let router = route.NextHop.Ipv4.sin_addr.S_un.S_addr;
        let router = Ipv4Addr::from(router.to_ne_bytes());
        Some((
            route.InterfaceLuid.Value,
            Some(router).filter(|router| !router.is_unspecified()),
        ))
    }
}

/// Cloudflare's resolver by IPv6. It is only looked up in this PC's own routes, and nothing is sent to it.
const BY_IPV6: Ipv6Addr = Ipv6Addr::new(0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1111);

/// Whether a way leads out by IPv6.
pub fn has_ipv6() -> bool {
    let mut there = SOCKADDR_INET::default();
    there.Ipv6.sin6_family = AF_INET6;
    there.Ipv6.sin6_addr.u.Byte = BY_IPV6.octets();
    let (mut route, mut from) = (MIB_IPFORWARD_ROW2::default(), SOCKADDR_INET::default());
    // SAFETY: all of them are there until it comes back.
    unsafe { GetBestRoute2(None, 0, None, &there, 0, &mut route, &mut from) }.is_ok()
}

/// Whether the adapter with this number is that of a VPN.
pub fn is_vpn(adapter: u64) -> bool {
    let mut own = MIB_IF_ROW2::default();
    own.InterfaceLuid.Value = adapter;
    // SAFETY: it is there until it comes back, and says which one is asked for.
    if unsafe { GetIfEntry2(&mut own) }.is_err() {
        return false;
    }
    if own.Type == DIALED {
        return is_vpn_dialed(&text(&own.Alias), &dialed());
    }
    is_vpn_kind(own.Type, &text(&own.Description))
}

fn text(all: &[u16]) -> String {
    let end = all.iter().position(|c| *c == 0);
    String::from_utf16_lossy(&all[..end.unwrap_or(all.len())])
}

/// The ifType (PPP) of what Windows dials itself: its own VPNs, and the line to a provider by PPPoE or a modem.
const DIALED: u32 = 23;

/// By the other numbers of ifType: 53 is a virtual one such as WireGuard's, 131 a tunnel. OpenVPN's older adapter says that it is a network
/// card, so it is known by its name.
fn is_vpn_kind(kind: u32, called: &str) -> bool {
    matches!(kind, 53 | 131) || (kind == 6 && called.starts_with("TAP-"))
}

/// Whether what was dialed under this name is a VPN, by the name and the kind of all that are dialed now. An adapter is called as its entry
/// is. When none is, they have to be VPNs all of them: only what is sure is called one.
fn is_vpn_dialed(called: &str, all: &[(String, String)]) -> bool {
    let is_vpn = |(_, kind): &&(String, String)| kind.eq_ignore_ascii_case("vpn");
    match all.iter().find(|(name, _)| name == called) {
        Some(own) => is_vpn(&own),
        None => !all.is_empty() && all.iter().all(|one| is_vpn(&one)),
    }
}

/// The name and the kind of everything that Windows has dialed. Empty: nothing, or Windows doesn't say.
fn dialed() -> Vec<(String, String)> {
    const EACH: u32 = size_of::<RASCONNW>() as u32;
    let mut all = [RASCONNW::default(); 8];
    all[0].dwSize = EACH;
    let (mut size, mut count) = (size_of_val(&all) as u32, 0);
    // SAFETY: the buffer is as long as is said, and all three are there until it comes back.
    let failed = unsafe { RasEnumConnectionsW(Some(all.as_mut_ptr()), &mut size, &mut count) };
    let count = if failed == 0 { count as usize } else { 0 };
    let of = |one: &RASCONNW| {
        let (name, kind) = (one.szEntryName, one.szDeviceType);
        (text(&name), text(&kind))
    };
    all.iter().take(count).map(of).collect()
}

/// Sends one echo and waits for it. Who answered, whether that is who it was sent to, and after how many ms.
pub fn echo(to: Ipv4Addr, hops: u8, wait: Duration) -> Option<(Ipv4Addr, bool, f64)> {
    let options = IP_OPTION_INFORMATION {
        Ttl: hops,
        ..Default::default()
    };
    // An answer, what was sent, and the eight bytes that Windows wants behind them. As numbers of 64 bits, so that it lies right.
    const LARGE: usize = size_of::<ICMP_ECHO_REPLY>() + SAYS.len() + 8 + 64;
    let mut buffer = [0u64; LARGE.div_ceil(8)];
    let started = Instant::now();
    // SAFETY: the handle is closed. The buffer is aligned, as long as is said, and there until the answer was copied out of it.
    unsafe {
        let handle = IcmpCreateFile().ok()?;
        let count = IcmpSendEcho(
            handle,
            u32::from_ne_bytes(to.octets()),
            SAYS.as_ptr().cast(),
            SAYS.len() as u16,
            Some(&options),
            buffer.as_mut_ptr().cast(),
            size_of_val(&buffer) as u32,
            wait.as_millis() as u32,
        );
        let took = started.elapsed().as_secs_f64() * 1000.0;
        let _ = IcmpCloseHandle(handle);
        if count == 0 {
            return None;
        }
        let reply = buffer.as_ptr().cast::<ICMP_ECHO_REPLY>().read();
        let is_there = reply.Status == IP_SUCCESS;
        let is_answer = is_there || reply.Status == IP_TTL_EXPIRED_TRANSIT;
        // Windows says whole milliseconds, which is too rough for a router at home.
        let ms = if reply.RoundTripTime > 20 {
            f64::from(reply.RoundTripTime)
        } else {
            took
        };
        is_answer.then(|| (Ipv4Addr::from(reply.Address.to_ne_bytes()), is_there, ms))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_adapter_of_a_vpn_is_no_network_card() {
        assert!(is_vpn_kind(53, "WireGuard Tunnel"));
        assert!(is_vpn_kind(6, "TAP-Windows Adapter V9"));
        for card in ["Acme 2.5G Ethernet", "Hyper-V Virtual Ethernet Adapter"] {
            assert!(!is_vpn_kind(6, card) && !is_vpn_kind(71, card));
        }
    }

    #[test]
    fn a_line_that_is_dialed_to_a_provider_is_no_vpn() {
        let of = |called: &str, all: &[(&str, &str)]| {
            let own = all
                .iter()
                .map(|(name, kind)| (name.to_string(), kind.to_string()));
            is_vpn_dialed(called, &own.collect::<Vec<_>>())
        };
        let (line, work) = (("Broadband", "PPPoE"), ("Work", "vpn"));
        assert!(!of("Broadband", &[line]) && of("Work", &[work]));
        assert!(!of("Broadband", &[work, line]) && of("Work", &[line, work]));
        assert!(!of("Mobile", &[("Mobile", "modem")]));
        // It isn't known which one it is, or nothing is known.
        assert!(!of("Other", &[line, work]) && !of("Other", &[]) && of("Other", &[work]));
        // Windows is asked for real: whatever is dialed has a name and a kind.
        assert!(
            dialed()
                .iter()
                .all(|(name, kind)| !name.is_empty() && !kind.is_empty())
        );
    }
}
