//! The networks at home that this PC is in: those a router leads out of, and a VPN such as Tailscale. Virtual ones that nobody else is in,
//! and that are another one after each start, aren't told.
use std::net::Ipv4Addr;
use windows_sys::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_SUCCESS};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
    GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH,
};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};

/// An address of this PC, and how many of its bits are the network's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Home {
    pub address: Ipv4Addr,
    pub bits: u8,
}

/// 100.64.0.0/10 is what such a VPN gives. Who else is in it is nobody's at home, so of that one only the own address counts.
fn is_vpn(address: Ipv4Addr) -> bool {
    let [first, second, ..] = address.octets();
    first == 100 && second & 0xc0 == 64
}

impl Home {
    /// None: it leads somewhere that isn't at home.
    fn of(address: Ipv4Addr, bits: u8, has_router: bool) -> Option<Self> {
        if is_vpn(address) {
            return Some(Self { address, bits: 32 });
        }
        (has_router && address.is_private() && (8..=32).contains(&bits))
            .then_some(Self { address, bits })
    }

    pub fn mask(self) -> Ipv4Addr {
        Ipv4Addr::from_bits(u32::MAX.checked_shl(32 - u32::from(self.bits)).unwrap_or(0))
    }

    pub fn network(self) -> Ipv4Addr {
        self.address & self.mask()
    }

    pub fn has(self, address: Ipv4Addr) -> bool {
        address & self.mask() == self.network()
    }
}

/// None: Windows doesn't say now.
pub fn homes() -> Option<Vec<Home>> {
    // Eight-byte units, so that what Windows writes in the buffer is aligned.
    let mut buffer = vec![0u64; 4 * 1024];
    let flags = GAA_FLAG_SKIP_ANYCAST
        | GAA_FLAG_SKIP_MULTICAST
        | GAA_FLAG_SKIP_DNS_SERVER
        | GAA_FLAG_INCLUDE_GATEWAYS;
    loop {
        let mut size = u32::try_from(buffer.len() * 8).ok()?;
        let into = buffer.as_mut_ptr().cast();
        // SAFETY: the buffer is as long as the size that is passed, and outlives the call.
        let done = unsafe {
            GetAdaptersAddresses(AF_INET.into(), flags, std::ptr::null(), into, &raw mut size)
        };
        match done {
            ERROR_SUCCESS => break,
            ERROR_BUFFER_OVERFLOW if buffer.len() < 1024 * 1024 => {
                buffer = vec![0u64; (size as usize / 8 + 1024).max(buffer.len() * 2)];
            }
            _ => return None,
        }
    }
    let mut found = Vec::new();
    // SAFETY: Windows wrote a list in the buffer, each part pointing to the next inside it, and nothing is kept past this block.
    unsafe {
        let mut adapter = buffer.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        while let Some(own) = adapter.as_ref() {
            adapter = own.Next;
            if own.OperStatus != IfOperStatusUp {
                continue;
            }
            let mut one = own.FirstUnicastAddress;
            while let Some(address) = one.as_ref() {
                one = address.Next;
                let to = address.Address;
                let is_whole = to.iSockaddrLength as usize >= size_of::<SOCKADDR_IN>();
                let Some(to) = to.lpSockaddr.cast::<SOCKADDR_IN>().as_ref() else {
                    continue;
                };
                if is_whole && to.sin_family == AF_INET {
                    let to = Ipv4Addr::from_bits(u32::from_be(to.sin_addr.S_un.S_addr));
                    let has_router = !own.FirstGatewayAddress.is_null();
                    found.extend(Home::of(to, address.OnLinkPrefixLength, has_router));
                }
            }
        }
    }
    found.sort();
    found.dedup();
    Some(found)
}

#[test]
fn only_a_network_at_home_counts() {
    let of = |address: [u8; 4], bits, has_router| {
        let home = Home::of(address.into(), bits, has_router)?;
        Some((home.network().octets(), home.bits))
    };
    assert_eq!(of([192, 168, 1, 7], 24, true), Some(([192, 168, 1, 0], 24)));
    assert_eq!(of([10, 1, 2, 3], 8, true), Some(([10, 0, 0, 0], 8)));
    assert_eq!(
        of([100, 101, 2, 3], 10, false),
        Some(([100, 101, 2, 3], 32))
    );
    assert_eq!(of([172, 20, 0, 1], 20, false), None, "a virtual one");
    assert_eq!(of([203, 0, 113, 7], 24, true), None, "on the internet");
    assert_eq!(of([10, 0, 0, 1], 0, true), None);
    assert!(homes().is_some());
}
