//! What makes sure that nothing of a browser stays: a job object that ends all of its processes together, and Ctrl+C, which is only noted, so
//! that the command can still tidy up.
#![allow(unsafe_code)]
// Every handle is made here, or is the child's own while it lives, and every result is checked.

use std::io;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

static STOPPED: AtomicBool = AtomicBool::new(false);

/// Whether somebody pressed Ctrl+C.
pub fn is_stopped() -> bool {
    STOPPED.load(Ordering::Relaxed)
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::mem::zeroed;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::ptr::{from_mut, from_ref, null, null_mut};
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectBasicAccountingInformation, JobObjectExtendedLimitInformation,
        QueryInformationJobObject, SetInformationJobObject, TerminateJobObject,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    /// How long Windows may take to end them all.
    const PATIENCE: Duration = Duration::from_secs(5);

    /// Processes that end together: with this, and with the command.
    pub struct Together(OwnedHandle);

    impl Together {
        pub fn new() -> io::Result<Self> {
            // SAFETY: no security attributes and no name; the handle is checked and nobody else's.
            let job = unsafe {
                let handle = CreateJobObjectW(null(), null());
                if handle.is_null() {
                    return Err(io::Error::last_os_error());
                }
                Self(OwnedHandle::from_raw_handle(handle))
            };
            // SAFETY: the structure is plain numbers, for which all zeroes is a valid start, and it lives through the call.
            let set = unsafe {
                let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
                limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                SetInformationJobObject(
                    job.0.as_raw_handle(),
                    JobObjectExtendedLimitInformation,
                    from_ref(&limits).cast(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            };
            if set == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(job)
        }

        fn take(&self, process: HANDLE) -> io::Result<()> {
            // SAFETY: both handles are open during the call.
            if unsafe { AssignProcessToJobObject(self.0.as_raw_handle(), process) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        }

        /// This process, and with it everything it starts from now on.
        pub fn take_child(&self, child: &Child) -> io::Result<()> {
            self.take(child.as_raw_handle())
        }

        fn count(&self) -> u32 {
            // SAFETY: plain numbers; the handle is the job's, and the pointer and size are those of `now`.
            unsafe {
                let mut now: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = zeroed();
                let known = QueryInformationJobObject(
                    self.0.as_raw_handle(),
                    JobObjectBasicAccountingInformation,
                    from_mut(&mut now).cast(),
                    size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                    null_mut(),
                );
                if known == 0 { 0 } else { now.ActiveProcesses }
            }
        }

        /// Ends them, and waits until they are gone, so that their files can go.
        pub fn end(&self) {
            // SAFETY: the job's own handle.
            unsafe { TerminateJobObject(self.0.as_raw_handle(), 1) };
            let since = Instant::now();
            while self.count() > 0 && since.elapsed() < PATIENCE {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }

    unsafe extern "system" fn pressed(_: u32) -> i32 {
        STOPPED.store(true, Ordering::Relaxed);
        1
    }

    /// From now on whatever this command has started ends with it, however it ends.
    pub fn begin() -> io::Result<()> {
        // SAFETY: the function lives as long as the program.
        if unsafe { SetConsoleCtrlHandler(Some(pressed), 1) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let all = Together::new()?;
        // SAFETY: the handle stands for this process and is never closed.
        all.take(unsafe { GetCurrentProcess() })?;
        // Windows closes it when the command is over, and not before.
        std::mem::forget(all);
        Ok(())
    }
}

#[cfg(windows)]
pub use windows::{Together, begin};

#[cfg(not(windows))]
pub struct Together;

#[cfg(not(windows))]
impl Together {
    pub fn new() -> io::Result<Self> {
        Err(io::ErrorKind::Unsupported.into())
    }
    pub fn take_child(&self, _: &Child) -> io::Result<()> {
        Ok(())
    }
    pub fn end(&self) {}
}

#[cfg(not(windows))]
pub fn begin() -> io::Result<()> {
    Ok(())
}
