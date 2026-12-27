//! On which ports of this PC a program listens.
use super::names::path_of;
use std::sync::OnceLock;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER,
};
use windows::Win32::Networking::WinSock::AF_INET;
use windows::Win32::Security::{
    GetLengthSid, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::System::Threading::{
    OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};

/// 127.0.0.1, the way it goes over the network.
const LOOPBACK: u32 = u32::from_ne_bytes([127, 0, 0, 1]);

/// The ports on 127.0.0.1 that a program with this file name listens on, such as `InfoPanel.exe`, and its process. Only one that this
/// Windows user started counts: another user's can have any name.
pub fn of(program: &str) -> Vec<(u16, u32)> {
    let all = listening();
    let is_it = |(port, pid): &&(u16, u32)| is_alone(&all, *port, *pid) && is_own(program, *pid);
    all.iter().filter(is_it).copied().collect()
}

/// Whether that is so now for this port and this process.
pub fn is(program: &str, port: u16, pid: u32) -> bool {
    is_alone(&listening(), port, pid) && is_own(program, pid)
}

/// Windows lets two programs share a port when both ask for that, and then nobody knows who answers.
fn is_alone(all: &[(u16, u32)], port: u16, pid: u32) -> bool {
    let mut there = all.iter().filter(|(own, _)| *own == port).peekable();
    there.peek().is_some() && there.all(|(_, own)| *own == pid)
}

fn is_own(program: &str, pid: u32) -> bool {
    let path = path_of(pid).unwrap_or_default();
    let file = path.rsplit('\\').next().unwrap_or_default();
    file.eq_ignore_ascii_case(program) && is_this_user(pid)
}

fn is_this_user(pid: u32) -> bool {
    static OWN: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    let own = OWN.get_or_init(|| user_of(std::process::id()));
    own.is_some() && user_of(pid) == *own
}

/// The user of a process, as Windows numbers them. None when it can't be known.
fn user_of(pid: u32) -> Option<Vec<u8>> {
    // SAFETY: both handles are closed. The buffer is aligned and as long as is said, and the user's number that is copied lies in it.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut token = HANDLE::default();
        let opened = OpenProcessToken(process, TOKEN_QUERY, &mut token);
        let _ = CloseHandle(process);
        opened.ok()?;
        // No user's number is longer than 68 bytes.
        let mut buffer = [0u64; 32];
        let mut length = size_of_val(&buffer) as u32;
        let into = Some(buffer.as_mut_ptr().cast());
        let read = GetTokenInformation(token, TokenUser, into, length, &mut length);
        let _ = CloseHandle(token);
        read.ok()?;
        let user = (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        let bytes = user.0.cast::<u8>();
        Some(std::slice::from_raw_parts(bytes, GetLengthSid(user) as usize).to_vec())
    }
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
fn a_port_is_known_by_its_program_and_only_for_as_long_as_that_has_it() {
    let own = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = own.local_addr().expect("its address").port();
    let program = std::env::current_exe().expect("this program");
    let name = program.file_name().expect("its name").to_string_lossy();
    let pid = std::process::id();
    assert!(of(&name).contains(&(port, pid)));
    assert!(is(&name, port, pid));
    assert!(!is("no-such-program.exe", port, pid) && !is(&name, port, pid + 1));
    // Windows' own programs are another user's.
    assert!(!is_this_user(4));
    assert!(!is_alone(&[(port, pid), (port, 4)], port, pid));
    drop(own);
    assert!(!is(&name, port, pid));
}
