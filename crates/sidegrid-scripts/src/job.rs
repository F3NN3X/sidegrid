//! The helper's job object on Windows: a cap on its memory and its share of the processors, no other process to start, nothing on
//! the desktop, and an end when the host's ends. Elsewhere there is nothing here, and the helper has only its deadline.
#![allow(unsafe_code)]
// Each call below is made on a handle this module made, and every result is checked.

use std::io;
use std::time::Duration;

#[cfg(windows)]
pub struct Job(std::os::windows::io::OwnedHandle);

#[cfg(windows)]
impl Job {
    /// A job that holds one process of at most `memory` bytes, and ends it when the job is closed.
    pub fn new(memory: usize) -> io::Result<Self> {
        use std::mem::zeroed;
        use std::os::windows::io::{FromRawHandle, OwnedHandle};
        use windows_sys::Win32::System::JobObjects::{
            CreateJobObjectW, JOB_OBJECT_CPU_RATE_CONTROL_ENABLE,
            JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
            JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            JOB_OBJECT_LIMIT_PRIORITY_CLASS, JOB_OBJECT_LIMIT_PROCESS_MEMORY,
            JOB_OBJECT_UILIMIT_DESKTOP, JOB_OBJECT_UILIMIT_DISPLAYSETTINGS,
            JOB_OBJECT_UILIMIT_EXITWINDOWS, JOB_OBJECT_UILIMIT_GLOBALATOMS,
            JOB_OBJECT_UILIMIT_HANDLES, JOB_OBJECT_UILIMIT_READCLIPBOARD,
            JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS, JOB_OBJECT_UILIMIT_WRITECLIPBOARD,
            JOBOBJECT_BASIC_UI_RESTRICTIONS, JOBOBJECT_CPU_RATE_CONTROL_INFORMATION,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicUIRestrictions,
            JobObjectCpuRateControlInformation, JobObjectExtendedLimitInformation,
        };
        use windows_sys::Win32::System::Threading::{
            ALL_PROCESSOR_GROUPS, BELOW_NORMAL_PRIORITY_CLASS, GetActiveProcessorCount,
        };
        // SAFETY: no security attributes and no name; the handle is checked and owned by the Job from here.
        let job = unsafe {
            let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            Self(OwnedHandle::from_raw_handle(handle))
        };
        // SAFETY: the structure is plain numbers, for which all zeroes is a valid start.
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { zeroed() };
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_ACTIVE_PROCESS
            | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            | JOB_OBJECT_LIMIT_PROCESS_MEMORY
            | JOB_OBJECT_LIMIT_PRIORITY_CLASS
            | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
        limits.BasicLimitInformation.ActiveProcessLimit = 1;
        limits.BasicLimitInformation.PriorityClass = BELOW_NORMAL_PRIORITY_CLASS;
        limits.ProcessMemoryLimit = memory;
        job.set(JobObjectExtendedLimitInformation, &limits)?;

        let desktop = JOBOBJECT_BASIC_UI_RESTRICTIONS {
            UIRestrictionsClass: JOB_OBJECT_UILIMIT_DESKTOP
                | JOB_OBJECT_UILIMIT_DISPLAYSETTINGS
                | JOB_OBJECT_UILIMIT_EXITWINDOWS
                | JOB_OBJECT_UILIMIT_GLOBALATOMS
                | JOB_OBJECT_UILIMIT_HANDLES
                | JOB_OBJECT_UILIMIT_READCLIPBOARD
                | JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS
                | JOB_OBJECT_UILIMIT_WRITECLIPBOARD,
        };
        job.set(JobObjectBasicUIRestrictions, &desktop)?;

        // SAFETY: the call only counts, and the structure is plain numbers.
        let (processors, mut share) = unsafe {
            let share: JOBOBJECT_CPU_RATE_CONTROL_INFORMATION = zeroed();
            (GetActiveProcessorCount(ALL_PROCESSOR_GROUPS).max(1), share)
        };
        share.ControlFlags =
            JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP;
        // In hundredths of a percent of all of them. Rounded up, so one thread at work is not held back.
        share.Anonymous.CpuRate = 10_000u32.div_ceil(processors);
        job.set(JobObjectCpuRateControlInformation, &share)?;
        Ok(job)
    }

    /// `T` is the structure this kind of information takes; every use of it is in `new`.
    fn set<T>(
        &self,
        kind: windows_sys::Win32::System::JobObjects::JOBOBJECTINFOCLASS,
        value: &T,
    ) -> io::Result<()> {
        // SAFETY: the handle is the job's, and the pointer and size are those of `value`, which lives through the call.
        let set = unsafe {
            windows_sys::Win32::System::JobObjects::SetInformationJobObject(
                self.handle(),
                kind,
                std::ptr::from_ref(value).cast(),
                size_of::<T>() as u32,
            )
        };
        if set == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// The processor time the helper has used since it started.
    pub fn time_used(&self) -> io::Result<Duration> {
        use windows_sys::Win32::System::JobObjects::{
            JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JobObjectBasicAccountingInformation,
            QueryInformationJobObject,
        };
        // SAFETY: plain numbers; the handle is the job's, and the pointer and size are those of `used`.
        let used = unsafe {
            let mut used: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = std::mem::zeroed();
            if QueryInformationJobObject(
                self.handle(),
                JobObjectBasicAccountingInformation,
                std::ptr::from_mut(&mut used).cast(),
                size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                std::ptr::null_mut(),
            ) == 0
            {
                return Err(io::Error::last_os_error());
            }
            used
        };
        // Both in steps of 100 ns.
        let steps = used.TotalUserTime.saturating_add(used.TotalKernelTime);
        Ok(Duration::from_nanos(
            u64::try_from(steps).unwrap_or(0).saturating_mul(100),
        ))
    }

    /// The job itself, for a process to be started in. Open as long as the Job lives.
    pub fn handle(&self) -> windows_sys::Win32::Foundation::HANDLE {
        std::os::windows::io::AsRawHandle::as_raw_handle(&self.0)
    }
}

#[cfg(not(windows))]
pub struct Job;

#[cfg(not(windows))]
impl Job {
    pub fn new(_memory: usize) -> io::Result<Self> {
        Ok(Self)
    }

    /// It is not looked at here.
    pub fn time_used(&self) -> io::Result<Duration> {
        Ok(Duration::ZERO)
    }
}

/// The processor time this thread has used, for a script to be timed by. None where that isn't looked at.
#[cfg(windows)]
pub fn own_time() -> Option<Duration> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};
    let mut times = [FILETIME::default(); 4];
    let [made, ended, kernel, user] = &mut times;
    // SAFETY: the handle is this thread's own and needs no closing, and each pointer is to a time that lives through the call.
    if unsafe { GetThreadTimes(GetCurrentThread(), made, ended, kernel, user) } == 0 {
        return None;
    }
    // In steps of 100 ns.
    let steps = |t: &FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    let all = steps(kernel).saturating_add(steps(user));
    Some(Duration::from_nanos(all.saturating_mul(100)))
}

/// The processor time this thread has used, for a script to be timed by. None where that isn't looked at.
#[cfg(not(windows))]
pub fn own_time() -> Option<Duration> {
    None
}
