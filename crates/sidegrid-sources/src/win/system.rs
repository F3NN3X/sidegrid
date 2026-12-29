//! What only Windows knows about this PC, read with a few calls: how long it has been on, its network cards, its main display and
//! its processes, which all come in one call.
use super::names;
use crate::machine::front::Front;
use crate::machine::{Card, Display, Pc, Process, Way};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError};
use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SYSTEM_INFORMATION_CLASS};
use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE, DISPLAYCONFIG_PATH_INFO,
    GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
};
use windows::Win32::Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW};
use windows::Win32::NetworkManagement::IpHelper::{
    GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
    GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses, GetIfEntry2, IP_ADAPTER_ADDRESSES_LH,
    IP_ADAPTER_UNICAST_ADDRESS_LH, MIB_IF_ROW2,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::GetActiveProcessorCount;
use windows::core::PCWSTR;

/// What a process is called and where its file is, kept for as long as the process is there: its file is asked for once.
type Named = HashMap<(u32, u64), (String, Option<String>)>;

#[derive(Default)]
pub struct System {
    named: Mutex<Named>,
}

/// `SystemProcessInformation`.
const PROCESSES: SYSTEM_INFORMATION_CLASS = SYSTEM_INFORMATION_CLASS(5);
const LENGTH_MISMATCH: i32 = 0xC000_0004_u32 as i32;
const BUFFER_OVERFLOW: u32 = 111;

impl Pc for System {
    fn uptime(&self) -> Option<f64> {
        // SAFETY: a call with no arguments; it counts the time the PC slept too.
        Some(unsafe { GetTickCount64() } as f64 / 1000.0)
    }

    fn cards(&self) -> Option<Vec<Card>> {
        cards()
    }

    fn display(&self) -> Option<Display> {
        let mut mode = DEVMODEW {
            dmSize: std::mem::size_of::<DEVMODEW>() as u16,
            ..DEVMODEW::default()
        };
        // SAFETY: `mode` is a DEVMODEW whose size is set; a null device name means the main display.
        let read =
            unsafe { EnumDisplaySettingsW(PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut mode) };
        (read.as_bool() && mode.dmPelsWidth > 0).then(|| Display {
            width: mode.dmPelsWidth,
            height: mode.dmPelsHeight,
            // The exact rate when Windows says it (59.94), else the whole one; 0 and 1 are "the hardware's default", not a rate.
            hz: exact_rate().or_else(|| {
                (mode.dmDisplayFrequency > 1).then_some(f64::from(mode.dmDisplayFrequency))
            }),
        })
    }

    fn processes(&self) -> Option<Vec<Process>> {
        let all = processes()?;
        let there: HashSet<(u32, u64)> = all.iter().map(|p| (p.pid, p.create)).collect();
        self.named
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|key, _| there.contains(key));
        Some(all)
    }

    fn identify(&self, process: &Process) -> (String, Option<String>) {
        let key = (process.pid, process.create);
        let known = self
            .named
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .cloned();
        if let Some(known) = known {
            return known;
        }
        // The file is asked for with no lock held.
        let path = names::path_of(process.pid);
        let name = match &path {
            Some(path) => names::program_name(path),
            None => process
                .image
                .strip_suffix(".exe")
                .unwrap_or(&process.image)
                .to_string(),
        };
        let made = (name, path);
        self.named
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, made.clone());
        made
    }

    fn front(&self) -> Option<Front> {
        super::front::follow()
    }

    fn cores(&self) -> f64 {
        // SAFETY: a call with a group number; 0xFFFF is all the groups.
        f64::from(unsafe { GetActiveProcessorCount(0xFFFF) }.max(1))
    }
}

/// The file's name of a process, by the list of all of them: that has also those which can't be opened.
pub(super) fn image_of(pid: u32) -> Option<String> {
    let all = processes()?;
    all.into_iter().find(|p| p.pid == pid).map(|p| p.image)
}

/// The refresh rate of the display at the top left, as a fraction, rounded to two decimals.
fn exact_rate() -> Option<f64> {
    let (mut paths, mut modes) = (0u32, 0u32);
    // SAFETY: the arrays are as long as the counts that Windows gave, and live through the calls; the unions are read as the kind
    // their `infoType` says.
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes).0 != 0 {
            return None;
        }
        let mut path_list = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
        let mut mode_list = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
        let asked = QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut paths,
            path_list.as_mut_ptr(),
            &mut modes,
            mode_list.as_mut_ptr(),
            None,
        );
        if asked.0 != 0 {
            return None;
        }
        let main = path_list.iter().take(paths as usize).find(|path| {
            let at = path.sourceInfo.Anonymous.modeInfoIdx as usize;
            mode_list.get(at).is_some_and(|mode| {
                mode.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE
                    && mode.Anonymous.sourceMode.position.x == 0
                    && mode.Anonymous.sourceMode.position.y == 0
            })
        })?;
        let rate = main.targetInfo.refreshRate;
        (rate.Denominator > 0 && rate.Numerator > 0).then(|| {
            (f64::from(rate.Numerator) / f64::from(rate.Denominator) * 100.0).round() / 100.0
        })
    }
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// Every process, with the times and sizes that one call gives. The entries are read by their places in the 64-bit layout of
/// `SYSTEM_PROCESS_INFORMATION`: the next entry, the thread count, the times, the name, the id and the working set.
pub fn processes() -> Option<Vec<Process>> {
    if cfg!(not(target_pointer_width = "64")) {
        return None;
    }
    // The buffer is kept from one look to the next, so that it is not made and cleared each time.
    thread_local!(static KEPT: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) });
    let mut buffer = KEPT.take();
    if buffer.is_empty() {
        buffer = vec![0u8; 512 * 1024];
    }
    let out = read_processes(&mut buffer);
    KEPT.set(buffer);
    out
}

fn read_processes(buffer: &mut Vec<u8>) -> Option<Vec<Process>> {
    loop {
        let mut needed = 0u32;
        // SAFETY: the buffer is as long as the length that is passed, and lives through the call.
        let status = unsafe {
            NtQuerySystemInformation(
                PROCESSES,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut needed,
            )
        };
        if status.0 == LENGTH_MISMATCH {
            *buffer = vec![0u8; (needed as usize + 64 * 1024).max(buffer.len() * 2)];
            continue;
        }
        if status.0 < 0 {
            return None;
        }
        break;
    }
    let base = buffer.as_ptr() as usize;
    let mut out = Vec::new();
    let mut at = 0usize;
    loop {
        let entry = buffer.get(at..)?;
        let (next, threads) = (u32_at(entry, 0)?, u32_at(entry, 4)?);
        let (create, user, kernel) = (
            u64_at(entry, 0x20)?,
            u64_at(entry, 0x28)?,
            u64_at(entry, 0x30)?,
        );
        let (length, name_at) = (u32_at(entry, 0x38)? & 0xFFFF, u64_at(entry, 0x40)? as usize);
        let (pid, working_set) = (u64_at(entry, 0x50)?, u64_at(entry, 0x08)?);
        // The name points into this same buffer.
        let image = name_at
            .checked_sub(base)
            .and_then(|from| buffer.get(from..from + length as usize))
            .map(|bytes| {
                let units: Vec<u16> = bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|p| u16::from_le_bytes(*p))
                    .collect();
                String::from_utf16_lossy(&units)
            })
            .unwrap_or_default();
        if pid != 0 {
            out.push(Process {
                pid: pid as u32,
                create,
                image,
                cpu: user + kernel,
                memory: working_set,
                threads,
            });
        }
        if next == 0 {
            break;
        }
        at += next as usize;
    }
    Some(out)
}

fn text(p: windows::core::PWSTR) -> String {
    // SAFETY: Windows gives a NUL-ended string that lives as long as the buffer it came in.
    unsafe { p.to_string() }.unwrap_or_default()
}

/// The address in a socket address of the kind that Windows hands over: 4 bytes in IPv4's, 16 in IPv6's.
fn address(sockaddr: &[u8]) -> Option<std::net::IpAddr> {
    match u16::from_le_bytes([*sockaddr.first()?, *sockaddr.get(1)?]) {
        2 => Some(std::net::Ipv4Addr::from(<[u8; 4]>::try_from(sockaddr.get(4..8)?).ok()?).into()),
        23 => {
            Some(std::net::Ipv6Addr::from(<[u8; 16]>::try_from(sockaddr.get(8..24)?).ok()?).into())
        }
        _ => None,
    }
}

/// What Windows says of every network card, as it wrote it.
fn adapters() -> Option<Vec<u64>> {
    // Eight-byte units, so that what Windows writes in the buffer is aligned.
    let mut buffer = vec![0u64; 16 * 1024];
    let flags = GAA_FLAG_SKIP_ANYCAST
        | GAA_FLAG_SKIP_MULTICAST
        | GAA_FLAG_SKIP_DNS_SERVER
        | GAA_FLAG_INCLUDE_GATEWAYS;
    loop {
        let mut size = (buffer.len() * 8) as u32;
        // SAFETY: the buffer is as long as the size that is passed, and lives through the call.
        let result = unsafe {
            GetAdaptersAddresses(0, flags, None, Some(buffer.as_mut_ptr().cast()), &mut size)
        };
        if result == BUFFER_OVERFLOW {
            buffer = vec![0u64; size as usize / 8 + 1024];
            continue;
        }
        if result != 0 {
            return None;
        }
        return Some(buffer);
    }
}

/// Every address this PC has on a network card that is on, how many of its bits are those of the network it is in, and whether it is that of a line to a provider: dialled
/// (PPP) or mobile. Others on such a line are strangers.
pub fn networks() -> Vec<(std::net::IpAddr, u8, bool)> {
    let Some(buffer) = adapters() else {
        return Vec::new();
    };
    let mut all = Vec::new();
    // SAFETY: as in `cards`.
    unsafe {
        let mut adapter = buffer.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        while !adapter.is_null() {
            let mut unicast = (*adapter).FirstUnicastAddress;
            let is_line = matches!((*adapter).IfType, 23 | 243 | 244);
            // The card of a VPN that is off keeps its address, and what is asked for there goes out to the internet.
            let is_on = (*adapter).OperStatus == IfOperStatusUp;
            adapter = (*adapter).Next;
            while is_on && !unicast.is_null() {
                let own = &*unicast;
                unicast = own.Next;
                all.extend(ip(own).map(|ip| (ip, own.OnLinkPrefixLength, is_line)));
            }
        }
    }
    all
}

/// # Safety
/// It is one that Windows wrote, in a buffer that is still there.
unsafe fn ip(own: &IP_ADAPTER_UNICAST_ADDRESS_LH) -> Option<std::net::IpAddr> {
    let sockaddr = own.Address.lpSockaddr;
    if sockaddr.is_null() {
        return None;
    }
    let length = own.Address.iSockaddrLength.max(0) as usize;
    // SAFETY: Windows says how long it is, and whoever calls this that it is there.
    address(unsafe { std::slice::from_raw_parts(sockaddr.cast::<u8>(), length) })
}

fn cards() -> Option<Vec<Card>> {
    let buffer = adapters()?;
    let mut cards: Vec<Card> = Vec::new();
    // SAFETY: Windows wrote a list of adapters in the buffer, each pointing to the next inside it; nothing is kept past this call.
    unsafe {
        let mut adapter = buffer.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        while !adapter.is_null() {
            let a = &*adapter;
            adapter = a.Next;
            let name = text(a.FriendlyName);
            // A card is real when it is hardware, and no filter on a card; or when it has a gateway, which a virtual one that is
            // used has too. Nothing is told from the words of a name.
            let mut row = MIB_IF_ROW2 {
                InterfaceLuid: a.Luid,
                ..MIB_IF_ROW2::default()
            };
            let hardware = GetIfEntry2(&mut row).0 == 0
                && row.InterfaceAndOperStatusFlags._bitfield & 0b11 == 0b01;
            // PPP (23), loopback (24) and tunnels (131) are none a person would call a card, with a gateway or not.
            if matches!(a.IfType, 23 | 24 | 131)
                || !(hardware || !a.FirstGatewayAddress.is_null())
                || name.is_empty()
            {
                continue;
            }
            let (mut ip4, mut ip6) = (None, None);
            let mut unicast = a.FirstUnicastAddress;
            while !unicast.is_null() {
                let u = &*unicast;
                unicast = u.Next;
                match ip(u) {
                    Some(std::net::IpAddr::V4(v4)) => ip4 = ip4.or(Some(v4.to_string())),
                    // A link-local address (fe80::) is not one a person would give.
                    Some(std::net::IpAddr::V6(v6)) if v6.segments()[0] & 0xffc0 != 0xfe80 => {
                        ip6 = ip6.or(Some(v6.to_string()));
                    }
                    _ => {}
                }
            }
            if cards.iter().any(|c| c.name == name) {
                continue;
            }
            let has_gateway = !a.FirstGatewayAddress.is_null();
            cards.push(Card {
                name,
                description: Some(text(a.Description)).filter(|d| !d.is_empty()),
                // Ethernet (6) and Wi-Fi (71).
                kind: match a.IfType {
                    6 => Some(Way::Cable),
                    71 => Some(Way::Wifi),
                    _ => None,
                },
                is_real: hardware,
                cost: has_gateway.then_some(match a.Ipv4Metric {
                    0 => a.Ipv6Metric,
                    own => own,
                }),
                up: a.OperStatus.0 == 1,
                speed: Some(a.TransmitLinkSpeed).filter(|s| *s != 0 && *s != u64::MAX),
                ip4,
                ip6,
            });
        }
    }
    Some(cards)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every PC has this one, and says how large its network is.
    #[test]
    fn this_pc_is_among_its_own_addresses() {
        let own = (std::net::Ipv4Addr::LOCALHOST.into(), 8, false);
        assert!(networks().contains(&own));
    }

    /// Reads this test's own process and nothing else of this PC's: the layout of what Windows says has to be the one that is read.
    #[test]
    fn the_layout_of_the_process_list_puts_this_process_where_it_is() {
        let all = System::default().processes().expect("a process list");
        let me = all
            .iter()
            .find(|p| p.pid == std::process::id())
            .expect("this process");
        let exe = std::env::current_exe().unwrap();
        assert_eq!(
            me.image.to_lowercase(),
            exe.file_name().unwrap().to_string_lossy().to_lowercase()
        );
        assert!(
            me.memory > 1_000_000 && me.memory < 8_000_000_000,
            "{}",
            me.memory
        );
        assert!(me.threads >= 1 && me.cpu > 0 && me.create > 0);
        assert!(all.len() > 10);
    }

    #[test]
    fn the_uptime_and_the_cards_are_read() {
        assert!(System::default().uptime().is_some_and(|s| s > 1.0));
        let cards = System::default().cards().expect("cards");
        assert!(cards.iter().all(|c| !c.name.is_empty()));
    }
}
