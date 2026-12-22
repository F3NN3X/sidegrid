//! Which program has a port.
use super::process::Process;
use std::io;
use std::os::windows::io::AsRawSocket;
use std::ptr::null_mut;
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCP6TABLE_OWNER_PID, MIB_TCPROW_OWNER_PID,
    MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER,
};
use windows_sys::Win32::Networking::WinSock::{
    ADDRESS_FAMILY, AF_INET, AF_INET6, IPPROTO_IPV6, IPV6_V6ONLY, SO_EXCLUSIVEADDRUSE, SOCKET,
    SOL_SOCKET, WSAGetLastError, setsockopt,
};

/// Whether nobody else can listen on this port as long as this one does, not even on one address of this PC alone. Without it
/// another program can, and gets what is meant for the server.
pub fn keep_to_ourselves(socket: &impl AsRawSocket) -> io::Result<()> {
    switch_on(socket, SOL_SOCKET, SO_EXCLUSIVEADDRUSE)
}

/// Has a socket for IPv6 take nothing that comes over IPv4.
pub fn only_ipv6(socket: &impl AsRawSocket) -> io::Result<()> {
    switch_on(socket, IPPROTO_IPV6, IPV6_V6ONLY)
}

fn switch_on(socket: &impl AsRawSocket, at: i32, what: i32) -> io::Result<()> {
    let yes = 1i32;
    let length = size_of::<i32>() as i32;
    // SAFETY: the socket is open as long as it is borrowed, and the number outlives the call.
    let done = unsafe {
        let value = (&raw const yes).cast();
        let socket = socket.as_raw_socket() as SOCKET;
        setsockopt(socket, at, what, value, length)
    };
    if done != 0 {
        // SAFETY: it only reads a number.
        return Err(io::Error::from_raw_os_error(unsafe { WSAGetLastError() }));
    }
    Ok(())
}

/// The program that listens on this port, such as `node.exe`. None when Windows doesn't say.
pub fn program_on(port: u16) -> Option<String> {
    let program = Process::open(owner(port)?)?.program()?;
    Some(program.file_name()?.to_string_lossy().to_string())
}

/// A process that listens on this port, over IPv4 or IPv6. There can be more than one, each on another address of this PC.
pub fn owner(port: u16) -> Option<u32> {
    owners(port).first().copied()
}

/// Whether this process listens on this port.
pub fn owns(port: u16, pid: u32) -> bool {
    owners(port).contains(&pid)
}

/// Whether a process other than this one listens on this port, on any address of this PC.
pub fn is_shared(port: u16) -> bool {
    let own = std::process::id();
    owners(port).iter().any(|pid| *pid != own)
}

fn owners(port: u16) -> Vec<u32> {
    // The port is written the way it goes over the network.
    let is_it = |written: u32| u16::from_be(written as u16) == port;
    // SAFETY: each of the two tables is asked for by its own family, and has these rows from there on.
    let (four, six) = unsafe {
        let four = |list: *const u64| {
            let list = list.cast::<MIB_TCPTABLE_OWNER_PID>();
            let first = (&raw const (*list).table).cast::<MIB_TCPROW_OWNER_PID>();
            let rows = std::slice::from_raw_parts(first, (*list).dwNumEntries as usize);
            let rows = rows.iter().map(|r| (r.dwLocalPort, r.dwOwningPid));
            rows.collect()
        };
        let six = |list: *const u64| {
            let list = list.cast::<MIB_TCP6TABLE_OWNER_PID>();
            let first = (&raw const (*list).table).cast::<MIB_TCP6ROW_OWNER_PID>();
            let rows = std::slice::from_raw_parts(first, (*list).dwNumEntries as usize);
            let rows = rows.iter().map(|r| (r.dwLocalPort, r.dwOwningPid));
            rows.collect()
        };
        (listening(AF_INET, four), listening(AF_INET6, six))
    };
    let all = four.into_iter().chain(six);
    all.filter(|(port, _)| is_it(*port))
        .map(|(_, pid)| pid)
        .collect()
}

/// The port, as Windows writes it, and the process of everything that listens over this family. `read` is given the list only once
/// Windows has filled it.
fn listening(
    family: ADDRESS_FAMILY,
    read: impl FnOnce(*const u64) -> Vec<(u32, u32)>,
) -> Vec<(u32, u32)> {
    let mut length = 0u32;
    let (family, table) = (u32::from(family), TCP_TABLE_OWNER_PID_LISTENER);
    // SAFETY: with no buffer it only says how long the list is.
    unsafe { GetExtendedTcpTable(null_mut(), &mut length, 0, family, table, 0) };
    // A little more, for what starts in between.
    length += 4096;
    let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
    let list = buffer.as_mut_ptr();
    // SAFETY: the buffer is at least as long as is said, and aligned for the numbers in it.
    if unsafe { GetExtendedTcpTable(list.cast(), &mut length, 0, family, table, 0) } != 0 {
        return Vec::new();
    }
    read(list)
}

#[test]
fn a_port_can_have_two_owners() {
    let theirs = std::net::TcpListener::bind("127.0.0.3:0").expect("a port");
    let port = theirs.local_addr().expect("its address").port();
    let mut other = std::process::Command::new("powershell");
    let script = format!(
        "$l = [Net.Sockets.TcpListener]::new([Net.IPAddress]'127.0.0.4', {port}); $l.Start(); 'on'; [Console]::Read()"
    );
    other.args(["-NoProfile", "-Command", &script]);
    other.stdin(std::process::Stdio::piped());
    other.stdout(std::process::Stdio::piped());
    let mut other = other.spawn().expect("started");
    let mut line = String::new();
    let out = other.stdout.take().expect("its output");
    std::io::BufRead::read_line(&mut std::io::BufReader::new(out), &mut line).expect("a line");
    let both = [std::process::id(), other.id()].map(|pid| owns(port, pid));
    let _ = other.kill();
    let _ = other.wait();
    assert_eq!((line.trim(), both), ("on", [true, true]));
}
