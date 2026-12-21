//! The helper's job object on Windows: a cap on its memory, no other process to start, and an end when the host's ends.
//! Elsewhere there is nothing here, and the helper has only its deadline.
#![allow(unsafe_code)]
// The one place this crate calls the operating system. Each call below is made on a handle this module made, or on the
// handle of a child the caller still owns, and every result is checked.

use std::io;
use std::process::Child;

#[cfg(windows)]
pub struct Job(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Job {
    /// A job that holds one process of at most `memory` bytes, and ends it when the job is closed.
    pub fn new(memory: usize) -> io::Result<Self> {
        use std::mem::{size_of, zeroed};
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::JobObjects::{
            CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
            JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JobObjectExtendedLimitInformation, SetInformationJobObject,
        };
        // SAFETY: no security attributes and no name; the handle is checked and owned by the Job from here.
        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let job = Self(handle);
        // SAFETY: the structure is plain numbers, for which all zeroes is a valid start.
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { zeroed() };
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_ACTIVE_PROCESS
            | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            | JOB_OBJECT_LIMIT_PROCESS_MEMORY
            | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
        info.BasicLimitInformation.ActiveProcessLimit = 1;
        info.ProcessMemoryLimit = memory;
        // SAFETY: the handle is the job's, and the pointer and size are those of `info`, which lives through the call.
        let set = unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                std::ptr::from_ref(&info).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        };
        if set == 0 {
            let error = io::Error::last_os_error();
            // SAFETY: the handle is the job's own and is not used again.
            unsafe { CloseHandle(job.0) };
            std::mem::forget(job);
            return Err(error);
        }
        Ok(job)
    }

    /// Puts the child in the job.
    pub fn hold(&self, child: &Child) -> io::Result<()> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;
        // SAFETY: both handles are open: the job's own, and the child's, which `child` keeps open while it is borrowed.
        let assigned = unsafe { AssignProcessToJobObject(self.0, child.as_raw_handle()) };
        if assigned == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

#[cfg(windows)]
impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: the handle is the job's own, closed once. Closing it ends the process that is still in it.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

#[cfg(not(windows))]
pub struct Job;

#[cfg(not(windows))]
impl Job {
    pub fn new(_memory: usize) -> io::Result<Self> {
        Ok(Self)
    }

    pub fn hold(&self, _child: &Child) -> io::Result<()> {
        Ok(())
    }
}
