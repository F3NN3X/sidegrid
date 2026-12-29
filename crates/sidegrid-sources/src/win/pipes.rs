//! Which program is at the other end of a pipe.
use std::os::windows::io::AsRawHandle;
use tokio::net::windows::named_pipe::NamedPipeClient;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;

fn session(pid: u32) -> Option<u32> {
    let mut session = 0;
    // SAFETY: the number outlives the call.
    let told = unsafe { ProcessIdToSessionId(pid, &raw mut session) };
    told.is_ok().then_some(session)
}

/// Whether the program that made this pipe runs where this user sits, and not for somebody else who is signed in too.
pub fn is_of_this_session(pipe: &NamedPipeClient) -> bool {
    let mut pid = 0;
    let handle = HANDLE(pipe.as_raw_handle());
    // SAFETY: the pipe is open as long as it is borrowed, and the number outlives the call.
    let told = unsafe { GetNamedPipeServerProcessId(handle, &raw mut pid) };
    let here = session(std::process::id());
    told.is_ok() && here.is_some() && session(pid) == here
}
