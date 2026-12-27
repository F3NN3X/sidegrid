//! A process on this PC, by its number.
use super::private_file;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, INFINITE, OpenProcess, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};

/// While this is held, the number stands for this process and no other.
pub struct Process(HANDLE);

// SAFETY: a process handle can be used from any thread.
unsafe impl Send for Process {}
// SAFETY: as above, and nothing here changes it.
unsafe impl Sync for Process {}

impl Process {
    /// None when there is no such process, or this user may not know of it.
    pub fn open(pid: u32) -> Option<Self> {
        let rights = PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE;
        // One that runs as an administrator can only be looked at.
        let look = PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
        [rights, look].into_iter().find_map(|rights| {
            // SAFETY: the handle is checked, and closed when this is dropped.
            let handle = unsafe { OpenProcess(rights, 0, pid) };
            (!handle.is_null()).then_some(Self(handle))
        })
    }

    /// Whether it has ended, within this time.
    pub fn ended_within(&self, time: Duration) -> bool {
        self.wait(u32::try_from(time.as_millis()).unwrap_or(INFINITE - 1))
    }

    /// Waits until it has ended.
    pub fn ended(&self) {
        self.wait(INFINITE);
    }

    fn wait(&self, milliseconds: u32) -> bool {
        // SAFETY: the handle is open as long as this is.
        unsafe { WaitForSingleObject(self.0, milliseconds) == WAIT_OBJECT_0 }
    }

    /// What it ended with. Only asked of a process that has ended.
    pub fn exit_code(&self) -> u32 {
        let mut code = 0;
        // SAFETY: the handle is open, and the number outlives the call.
        unsafe { GetExitCodeProcess(self.0, &mut code) };
        code
    }

    /// The program it runs.
    pub fn program(&self) -> Option<PathBuf> {
        let mut name = vec![0u16; 1024];
        let mut length = name.len() as u32;
        // SAFETY: the buffer is as long as is said, and what comes back is how much of it is filled.
        let read = unsafe {
            QueryFullProcessImageNameW(self.0, PROCESS_NAME_WIN32, name.as_mut_ptr(), &mut length)
        };
        (read != 0).then(|| PathBuf::from(std::ffi::OsString::from_wide(&name[..length as usize])))
    }

    /// Whether it runs this program, by its whole path.
    pub fn runs(&self, program: &Path) -> bool {
        let full = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        self.program().is_some_and(|p| full(&p) == full(program))
    }

    /// Whether this user runs it. No when Windows doesn't say, as of one that runs as an administrator when this doesn't.
    pub fn is_ours(&self) -> bool {
        let user = private_file::user_of(self.0).ok();
        user.is_some() && user == private_file::user().ok()
    }

    /// Ends it at once.
    pub fn end(&self) {
        // SAFETY: the handle is open and allows it.
        unsafe { TerminateProcess(self.0, 1) };
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: the handle is this one's own, closed once.
        unsafe { CloseHandle(self.0) };
    }
}
