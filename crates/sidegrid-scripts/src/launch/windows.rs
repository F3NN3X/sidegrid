//! The start itself, on Windows.
#![allow(unsafe_code)]
// Every call is made on handles made here, every result is checked, and what must be freed is freed on every way out.

use super::Launched;
use super::container::container;
use super::rights::{Rules, close_to_its_kind};
use crate::job::Job;
use std::ffi::{OsStr, OsString, c_void};
use std::fs::File;
use std::io;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::{from_mut, from_ref, null, null_mut};
use windows_sys::Win32::Foundation::{
    GENERIC_WRITE, HANDLE, HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE, SetHandleInformation,
};
use windows_sys::Win32::Security::SECURITY_CAPABILITIES;
#[cfg(feature = "probe")]
use windows_sys::Win32::Security::SID_AND_ATTRIBUTES;
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::Threading::{
    CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DETACHED_PROCESS,
    DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, InitializeProcThreadAttributeList,
    PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY,
    PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
    PROC_THREAD_ATTRIBUTE_JOB_LIST, PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY,
    PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, PROCESS_INFORMATION, ResumeThread,
    STARTF_USESTDHANDLES, STARTUPINFOEXW, TerminateProcess, UpdateProcThreadAttribute,
    WaitForSingleObject,
};

/// What Windows refuses the helper from its first moment on, for good. Each is "always on" in its place of four bits, from
/// WinBase.h: windows-sys has only the oldest of them.
const REFUSED: u64 = 1 << 28 // win32k's system calls: the clipboard, the screen, windows, keys. user32 cannot even load.
    | 1 << 32 // code that other programs hook into every process with a window
    | 1 << 36 // code made or changed while it runs
    | 1 << 44 // a library that Microsoft has not signed; the helper's own program is none
    | 1 << 52 // a library from another PC
    | 1 << 56 // a library written by something at low integrity, such as another container
    | 1 << 60; // a library beside the program before the system's own of that name

/// Leaves out the rights Windows gives to every AppContainer there is ("all application packages"), which open most of the user's
/// registry. PROCESS_CREATION_ALL_APPLICATION_PACKAGES_OPT_OUT in WinBase.h.
const LESS_PRIVILEGED: u32 = 1;

/// Its token says that it starts no process, whatever its job says. PROCESS_CREATION_CHILD_PROCESS_RESTRICTED in WinBase.h.
const NO_CHILDREN: u32 = 1;

/// The helper process, by the handle the host keeps of it.
pub struct Process(OwnedHandle);

impl Process {
    /// Ends it, and waits until it is gone. Nothing happens when it is already.
    pub fn kill(&self) {
        // SAFETY: the handle is open as long as this is, and the system takes these calls from any thread.
        unsafe {
            TerminateProcess(self.0.as_raw_handle(), 1);
            WaitForSingleObject(self.0.as_raw_handle(), 5000);
        }
    }
}

/// Takes what a call that makes a handle gave back: the handle, closed when this is dropped, or why there is none.
///
/// # Safety
/// The call was the last one made, and nobody else has the handle.
pub unsafe fn own(handle: HANDLE) -> io::Result<OwnedHandle> {
    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: an open handle that is nobody else's, by the caller's promise.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

pub fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

/// The command line that a Windows program takes apart into exactly these: each in quotes, with a backslash before every quote
/// in it, and before every backslash that a quote comes after.
fn command_line(program: &Path, args: &[OsString]) -> io::Result<Vec<u16>> {
    const QUOTE: u16 = b'"' as u16;
    const BACKSLASH: u16 = b'\\' as u16;
    let mut line = vec![QUOTE];
    // The program's own name is read by a simpler rule, and no path holds a quote.
    line.extend(program.as_os_str().encode_wide());
    line.push(QUOTE);
    for arg in args {
        line.extend([u16::from(b' '), QUOTE]);
        let mut backslashes = 0;
        for unit in arg.encode_wide() {
            if unit == QUOTE {
                line.extend(std::iter::repeat_n(BACKSLASH, backslashes + 1));
            }
            backslashes = if unit == BACKSLASH {
                backslashes + 1
            } else {
                0
            };
            line.push(unit);
        }
        line.extend(std::iter::repeat_n(BACKSLASH, backslashes));
        line.push(QUOTE);
    }
    if line.contains(&0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "an argument holds a nul",
        ));
    }
    line.push(0);
    Ok(line)
}

/// A pipe, reading end first. Neither end can be inherited by anything.
fn pipe() -> io::Result<(OwnedHandle, OwnedHandle)> {
    let (mut read, mut write) = (null_mut(), null_mut());
    // SAFETY: both out-pointers are valid for the call, and both ends are this function's from here.
    unsafe {
        if CreatePipe(&mut read, &mut write, null(), 0) == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok((own(read)?, own(write)?))
    }
}

/// Where the helper's errors go: nowhere.
fn nowhere() -> io::Result<OwnedHandle> {
    let name = wide("NUL");
    // SAFETY: a valid nul-ended name that outlives the call; the result is checked and nobody else's.
    unsafe {
        own(CreateFileW(
            name.as_ptr(),
            GENERIC_WRITE,
            FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            null_mut(),
        ))
    }
}

/// What a process is started with beyond the usual, in the form the system wants it.
struct Attributes(Vec<u64>);

impl Attributes {
    fn new(count: u32) -> io::Result<Self> {
        let mut size = 0usize;
        // SAFETY: this call only asks how much room is needed, which it reports as an error by design.
        unsafe { InitializeProcThreadAttributeList(null_mut(), count, 0, &mut size) };
        let mut room = vec![0u64; size.div_ceil(8)];
        // SAFETY: `room` has the size asked for. Moving the Vec later does not move what it points at.
        if unsafe {
            InitializeProcThreadAttributeList(room.as_mut_ptr().cast(), count, 0, &mut size)
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(room))
    }

    /// # Safety
    /// `value` is what this attribute takes, and stays where it is until the process has been made.
    unsafe fn set<T>(&mut self, attribute: u32, value: *mut T, size: usize) -> io::Result<()> {
        // SAFETY: the list is initialised; the rest is the caller's promise.
        let set = unsafe {
            UpdateProcThreadAttribute(
                self.0.as_mut_ptr().cast(),
                0,
                attribute as usize,
                value.cast::<c_void>(),
                size,
                null_mut(),
                null(),
            )
        };
        if set == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

impl Drop for Attributes {
    fn drop(&mut self) {
        // SAFETY: the list was initialised in `new`.
        unsafe { DeleteProcThreadAttributeList(self.0.as_mut_ptr().cast()) };
    }
}

pub fn start(
    name: &str,
    program: &Path,
    args: &[OsString],
    folder: &Path,
    job: &Job,
) -> io::Result<Launched> {
    let (child_in, host_in) = pipe()?;
    let (host_out, child_out) = pipe()?;
    let null_out = nowhere()?;
    // Held until the process has been made in it.
    let container = container(name)?;

    // Only these three may be inherited, whatever else in the host can be.
    let mut inherit = [&child_in, &child_out, &null_out].map(|end| end.as_raw_handle());
    let mut jobs = [job.handle()];
    // No capabilities at all, and none of what every other AppContainer has either.
    let mut capabilities = SECURITY_CAPABILITIES {
        AppContainerSid: container.sid.as_ptr(),
        Capabilities: null_mut(),
        CapabilityCount: 0,
        Reserved: 0,
    };
    #[cfg(feature = "probe")]
    let sid = super::probe::may_read_the_registry();
    #[cfg(feature = "probe")]
    let mut one_more = SID_AND_ATTRIBUTES {
        Sid: sid.as_ptr(),
        // SE_GROUP_ENABLED.
        Attributes: 4,
    };
    #[cfg(feature = "probe")]
    if args.iter().any(|a| a == "--reads-the-registry") {
        capabilities.Capabilities = &mut one_more;
        capabilities.CapabilityCount = 1;
    }
    let (mut less, mut refused) = (LESS_PRIVILEGED, REFUSED);
    let mut alone = NO_CHILDREN;
    // Declared after what it points at, so it goes first.
    let mut list = Attributes::new(6)?;
    // SAFETY: each value is of the kind its attribute takes, and lives in this function past the creation.
    unsafe {
        list.set(
            PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
            inherit.as_mut_ptr(),
            size_of_val(&inherit),
        )?;
        // In its job from the start, so there is no moment outside it.
        list.set(
            PROC_THREAD_ATTRIBUTE_JOB_LIST,
            jobs.as_mut_ptr(),
            size_of_val(&jobs),
        )?;
        list.set(
            PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
            from_mut(&mut capabilities),
            size_of::<SECURITY_CAPABILITIES>(),
        )?;
        list.set(
            PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY,
            from_mut(&mut less),
            size_of::<u32>(),
        )?;
        list.set(
            PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY,
            from_mut(&mut refused),
            size_of::<u64>(),
        )?;
        list.set(
            PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY,
            from_mut(&mut alone),
            size_of::<u32>(),
        )?;
    }

    // SAFETY: all-zero is a valid start for these plain structures.
    let mut info: STARTUPINFOEXW = unsafe { zeroed() };
    info.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    info.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    [
        info.StartupInfo.hStdInput,
        info.StartupInfo.hStdOutput,
        info.StartupInfo.hStdError,
    ] = inherit;
    info.lpAttributeList = list.0.as_mut_ptr().cast();
    let mut line = command_line(program, args)?;
    let program = wide(program);
    let folder = wide(folder);
    // An empty environment, but for this: Windows starts nothing in an AppContainer without LOCALAPPDATA. Any text will do, so the
    // helper is not told where the user's folder is.
    let environment: Vec<u16> = "LOCALAPPDATA=-\0\0".encode_utf16().collect();
    let rules = Rules::only_the_user()?;
    let closed = rules.attributes();
    let flags = EXTENDED_STARTUPINFO_PRESENT
        | DETACHED_PROCESS
        | CREATE_SUSPENDED
        | CREATE_UNICODE_ENVIRONMENT;
    // SAFETY: all-zero is a valid start for the output structure.
    let mut made: PROCESS_INFORMATION = unsafe { zeroed() };
    // Marked as late as can be: until the child's ends are closed again, below, any process this one starts could get them too.
    for handle in inherit {
        // SAFETY: the handle is open and this function's.
        if unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) } == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    // SAFETY: every pointer is to something that lives through the call; `line` is writable, as it must be.
    let created = unsafe {
        CreateProcessW(
            program.as_ptr(),
            line.as_mut_ptr(),
            &closed,
            &closed,
            1,
            flags,
            environment.as_ptr().cast(),
            folder.as_ptr(),
            from_ref(&info.StartupInfo),
            &mut made,
        )
    };
    if created == 0 {
        return Err(io::Error::last_os_error());
    }
    drop((child_in, child_out, null_out));
    // SAFETY: both were just made, and are nobody else's.
    let (process, thread) = unsafe { (Process(own(made.hProcess)?), own(made.hThread)?) };
    let running = close_to_its_kind(made.hProcess).and_then(|()| {
        // SAFETY: the thread handle is open and the thread is suspended.
        match unsafe { ResumeThread(thread.as_raw_handle()) } {
            u32::MAX => Err(io::Error::last_os_error()),
            _ => Ok(()),
        }
    });
    if let Err(error) = running {
        process.kill();
        return Err(error);
    }
    Ok(Launched {
        stdin: Box::new(File::from(host_in)),
        stdout: Box::new(File::from(host_out)),
        process,
    })
}
