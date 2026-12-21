//! Which program has a port.
use super::process::Process;
use std::io;
use std::os::windows::io::AsRawSocket;
use std::ptr::null_mut;
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER,
};
use windows_sys::Win32::Networking::WinSock::{
    AF_INET, SO_EXCLUSIVEADDRUSE, SOCKET, SOL_SOCKET, WSAGetLastError, setsockopt,
};

/// Whether nobody else can listen on this port as long as this one does, not even on one address of this PC alone. Without it
/// another program can, and gets what is meant for the server.
pub fn keep_to_ourselves(socket: &impl AsRawSocket) -> io::Result<()> {
    let yes = 1i32;
    let at = SOL_SOCKET;
    let length = size_of::<i32>() as i32;
    // SAFETY: the socket is open as long as it is borrowed, and the number outlives the call.
    let done = unsafe {
        let value = (&raw const yes).cast();
        let socket = socket.as_raw_socket() as SOCKET;
        setsockopt(socket, at, SO_EXCLUSIVEADDRUSE, value, length)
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

/// A process that listens on this port. There can be more than one, each on another address of this PC.
pub fn owner(port: u16) -> Option<u32> {
    owners(port).first().copied()
}

/// Whether this process listens on this port.
pub fn owns(port: u16, pid: u32) -> bool {
    owners(port).contains(&pid)
}

fn owners(port: u16) -> Vec<u32> {
    let mut length = 0u32;
    let table = TCP_TABLE_OWNER_PID_LISTENER;
    // SAFETY: with no buffer it only says how long the list is.
    unsafe { GetExtendedTcpTable(null_mut(), &mut length, 0, AF_INET.into(), table, 0) };
    // A little more, for what starts in between.
    length += 4096;
    let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
    // SAFETY: the buffer is at least as long as is said, and aligned for the numbers in it. The rows are read only as far as the
    // list says there are, after the call has said it filled them.
    unsafe {
        let list = buffer.as_mut_ptr();
        if GetExtendedTcpTable(list.cast(), &mut length, 0, AF_INET.into(), table, 0) != 0 {
            return Vec::new();
        }
        let list = list.cast::<MIB_TCPTABLE_OWNER_PID>();
        let rows = std::slice::from_raw_parts(
            (&raw const (*list).table).cast::<MIB_TCPROW_OWNER_PID>(),
            (*list).dwNumEntries as usize,
        );
        // The port is written the way it goes over the network.
        let here = rows
            .iter()
            .filter(|row| u16::from_be(row.dwLocalPort as u16) == port);
        here.map(|row| row.dwOwningPid).collect()
    }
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
