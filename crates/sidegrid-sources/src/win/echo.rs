//! The way out of this PC, and echoes (ping) through Windows' own function for them, which any user may use.
use std::net::Ipv4Addr;
use std::time::{Duration, Instant};
use windows::Win32::NetworkManagement::IpHelper::{
    GetBestRoute2, ICMP_ECHO_REPLY, IP_OPTION_INFORMATION, IP_SUCCESS, IP_TTL_EXPIRED_TRANSIT,
    IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho, MIB_IPFORWARD_ROW2,
};
use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_INET};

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
