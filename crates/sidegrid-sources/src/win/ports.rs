//! On which ports of this PC a program listens.
use super::names::path_of;
use windows::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER,
};
use windows::Win32::Networking::WinSock::AF_INET;

/// 127.0.0.1, the way it goes over the network.
const LOOPBACK: u32 = u32::from_ne_bytes([127, 0, 0, 1]);

/// The ports on 127.0.0.1 that a program with this file name listens on, such as `InfoPanel.exe`.
pub fn of(program: &str) -> Vec<u16> {
    let is_it = |pid: u32| {
        let path = path_of(pid).unwrap_or_default();
        let file = path.rsplit('\\').next().unwrap_or_default();
        file.eq_ignore_ascii_case(program)
    };
    let all = listening().into_iter().filter(|(_, pid)| is_it(*pid));
    all.map(|(port, _)| port).collect()
}

/// Each port that something listens on at 127.0.0.1, and the process.
fn listening() -> Vec<(u16, u32)> {
    let mut length = 0u32;
    let family = u32::from(AF_INET.0);
    // SAFETY: with no buffer it only says how long the list is.
    unsafe {
        GetExtendedTcpTable(
            None,
            &mut length,
            false,
            family,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };
    // A little more, for what starts in between.
    length += 4096;
    let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
    // SAFETY: the buffer is at least as long as is said, and aligned for the numbers in it. The rows are read only once Windows has
    // filled it, and as many as it says there are.
    unsafe {
        let list = buffer.as_mut_ptr();
        let asked = GetExtendedTcpTable(
            Some(list.cast()),
            &mut length,
            false,
            family,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        );
        if asked != 0 {
            return Vec::new();
        }
        let list = list.cast::<MIB_TCPTABLE_OWNER_PID>();
        let first = (&raw const (*list).table).cast::<MIB_TCPROW_OWNER_PID>();
        let rows = std::slice::from_raw_parts(first, (*list).dwNumEntries as usize);
        let own = rows.iter().filter(|row| row.dwLocalAddr == LOOPBACK);
        own.map(|row| (u16::from_be(row.dwLocalPort as u16), row.dwOwningPid))
            .collect()
    }
}

#[test]
fn a_port_is_found_by_the_name_of_its_program() {
    let own = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = own.local_addr().expect("its address").port();
    let program = std::env::current_exe().expect("this program");
    let name = program.file_name().expect("its name").to_string_lossy();
    assert!(of(&name).contains(&port));
    assert!(!of("no-such-program.exe").contains(&port));
}
