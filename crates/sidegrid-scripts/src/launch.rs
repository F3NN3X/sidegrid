//! Starting the helper process, shut in as far as the system allows.
//!
//! On Windows it is started suspended, put in its job, and only then let run. It is given its two pipes and nothing else:
//! the handles it may inherit are listed outright. It runs, in the first of these that can start:
//!
//! 1. an AppContainer with no capabilities: no files of the user's, no network, no other app's windows or objects;
//! 2. a restricted token at low integrity, whose restricting SIDs are only Everyone, Users and RESTRICTED: it can read what
//!    those may read (the program's own folder, if it is under Program Files or a drive's shared folders), writes nothing the
//!    user owns, and holds no privileges. A file only the user (or an administrator) may read is closed to it;
//! 3. a token at low integrity alone, when 2 cannot start the program (for example because it lies in the user's own folder):
//!    it writes nothing a normal program owns, but it can still READ the user's files, and it has the user's network.
//!
//! `Shut` says which one it got. The job, the empty environment, the working folder of its own and the deadline apply to all.
//! Elsewhere there is only a plain child process with no shut-in at all, and the deadline.
#![allow(unsafe_code)]
// The one place besides `job` where this crate calls the operating system. Every call is made on handles made here, every
// result is checked, and what must be freed is freed on every way out.

use crate::job::Job;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::Path;

/// How far the helper is shut in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shut {
    /// An AppContainer with no capabilities.
    AppContainer,
    /// A restricted token at low integrity, with restricting SIDs.
    Restricted,
    /// Low integrity alone: it cannot write what a normal program owns, but it can read.
    LowIntegrity,
    /// Not shut in beyond the job and the deadline: this system has no way to.
    Open,
}

pub struct Launched {
    pub stdin: Box<dyn Write + Send>,
    pub stdout: Box<dyn Read + Send>,
    pub process: Process,
    pub shut: Shut,
}

/// The ways to shut the helper in, best first. A program that starts in one and then cannot run there is tried in the next.
#[cfg(windows)]
pub const LEVELS: [Shut; 3] = [Shut::AppContainer, Shut::Restricted, Shut::LowIntegrity];
#[cfg(not(windows))]
pub const LEVELS: [Shut; 1] = [Shut::Open];

#[cfg(windows)]
pub use windows::Process;

#[cfg(windows)]
pub fn start(
    shut: Shut,
    program: &Path,
    args: &[OsString],
    folder: &Path,
    job: &Job,
) -> io::Result<Launched> {
    windows::start_as(shut, program, args, folder, job)
}

#[cfg(not(windows))]
pub struct Process(std::process::Child);

#[cfg(not(windows))]
impl Process {
    pub fn kill(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(not(windows))]
pub fn start(
    _shut: Shut,
    program: &Path,
    args: &[OsString],
    folder: &Path,
    job: &Job,
) -> io::Result<Launched> {
    use std::process::{Command, Stdio};
    let mut child = Command::new(program)
        .args(args)
        .env_clear()
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    job.hold(&child)?;
    let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        let _ = child.kill();
        return Err(io::Error::other("it has no pipes"));
    };
    Ok(Launched {
        stdin: Box::new(stdin),
        stdout: Box::new(stdout),
        process: Process(child),
        shut: Shut::Open,
    })
}

#[cfg(windows)]
mod windows {
    use super::{Launched, Shut};
    use crate::job::Job;
    use std::ffi::{OsStr, OsString, c_void};
    use std::fs::File;
    use std::io;
    use std::mem::{size_of, zeroed};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::{FromRawHandle, RawHandle};
    use std::path::Path;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{
        CloseHandle, GENERIC_ALL, GENERIC_WRITE, HANDLE, HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE,
        LocalFree, SetHandleInformation,
    };
    use windows_sys::Win32::Security::Authorization::ConvertStringSidToSidW;
    use windows_sys::Win32::Security::Isolation::DeriveAppContainerSidFromAppContainerName;
    use windows_sys::Win32::Security::{
        ACL, ACL_REVISION, AddAccessAllowedAce, CreateRestrictedToken, DISABLE_MAX_PRIVILEGE,
        GetLengthSid, InitializeAcl, SECURITY_ATTRIBUTES, SECURITY_CAPABILITIES,
        SID_AND_ATTRIBUTES, SetTokenInformation, TOKEN_ADJUST_DEFAULT, TOKEN_ASSIGN_PRIMARY,
        TOKEN_DEFAULT_DACL, TOKEN_DUPLICATE, TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TokenDefaultDacl,
        TokenIntegrityLevel,
    };
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_WRITE, OPEN_EXISTING};
    use windows_sys::Win32::System::Pipes::CreatePipe;
    use windows_sys::Win32::System::Threading::{
        CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessAsUserW,
        CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
        GetCurrentProcess, InitializeProcThreadAttributeList, OpenProcessToken,
        PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
        PROCESS_INFORMATION, ResumeThread, STARTF_USESTDHANDLES, STARTUPINFOEXW, TerminateProcess,
        UpdateProcThreadAttribute, WaitForSingleObject,
    };

    /// The attribute of the integrity SID in a token.
    const SE_GROUP_INTEGRITY: u32 = 0x20;

    /// The helper process, by the handle the host keeps of it.
    pub struct Process(HANDLE);

    // SAFETY: a process handle is only a number the system looks up, and the host uses it from one thread at a time.
    unsafe impl Send for Process {}

    impl Process {
        pub fn kill(&mut self) {
            // SAFETY: the handle is the process's own, closed once, in Drop.
            unsafe {
                TerminateProcess(self.0, 1);
                WaitForSingleObject(self.0, 5000);
            }
        }
    }

    impl Drop for Process {
        fn drop(&mut self) {
            // SAFETY: the handle is closed once.
            unsafe { CloseHandle(self.0) };
        }
    }

    /// Closes a handle on every way out, unless it was given away.
    struct Own(HANDLE);

    impl Own {
        fn give(mut self) -> HANDLE {
            std::mem::replace(&mut self.0, null_mut())
        }
    }

    impl Drop for Own {
        fn drop(&mut self) {
            if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
                // SAFETY: the handle is this guard's, closed once.
                unsafe { CloseHandle(self.0) };
            }
        }
    }

    /// A SID made by the system, freed with it.
    struct Sid(*mut c_void);

    impl Sid {
        fn of(text: &str) -> io::Result<Self> {
            let wide = wide(text);
            let mut sid = null_mut();
            // SAFETY: `wide` ends in a nul and outlives the call; the SID it makes is freed in Drop.
            if unsafe { ConvertStringSidToSidW(wide.as_ptr(), &mut sid) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Self(sid))
        }
    }

    impl Drop for Sid {
        fn drop(&mut self) {
            // SAFETY: made by ConvertStringSidToSidW (or the app container call), which are freed with LocalFree.
            unsafe { LocalFree(self.0) };
        }
    }

    fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
        text.as_ref().encode_wide().chain([0]).collect()
    }

    /// A pipe: the end the helper gets can be inherited, and the end the host keeps cannot.
    fn pipe(host_reads: bool) -> io::Result<(Own, Own)> {
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: null_mut(),
            bInheritHandle: 1,
        };
        let (mut read, mut write) = (null_mut(), null_mut());
        // SAFETY: both out-pointers are valid for the call, and the attributes outlive it.
        if unsafe { CreatePipe(&mut read, &mut write, &attributes, 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let (read, write) = (Own(read), Own(write));
        let host = if host_reads { &read } else { &write };
        // SAFETY: the handle is open and this guard's.
        if unsafe { SetHandleInformation(host.0, HANDLE_FLAG_INHERIT, 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok((read, write))
    }

    pub fn start_as(
        shut: Shut,
        program: &Path,
        args: &[OsString],
        folder: &Path,
        job: &Job,
    ) -> io::Result<Launched> {
        // What the helper reads from, what it writes to, and where its errors go: nowhere.
        let (child_in, host_in) = pipe(false)?;
        let (host_out, child_out) = pipe(true)?;
        let nul = wide("NUL");
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: null_mut(),
            bInheritHandle: 1,
        };
        // SAFETY: a valid nul-ended name and attributes; the result is checked.
        let null_out = Own(unsafe {
            CreateFileW(
                nul.as_ptr(),
                GENERIC_WRITE,
                FILE_SHARE_WRITE,
                &attributes,
                OPEN_EXISTING,
                0,
                null_mut(),
            )
        });
        if null_out.0 == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }

        // Only these three may be inherited.
        let mut inherit = [child_in.0, child_out.0, null_out.0];
        let mut size = 0usize;
        let count = if shut == Shut::AppContainer { 2 } else { 1 };
        // SAFETY: the first call only asks how much room is needed, which it reports as an error by design.
        unsafe { InitializeProcThreadAttributeList(null_mut(), count, 0, &mut size) };
        let mut list = vec![0u8; size];
        let list_ptr = list.as_mut_ptr().cast::<c_void>();
        // SAFETY: `list` has the size asked for, and lives until the attribute list is deleted below.
        if unsafe { InitializeProcThreadAttributeList(list_ptr, count, 0, &mut size) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let result = (|| {
            // SAFETY: the list is initialised, and `inherit` outlives the process creation.
            if unsafe {
                UpdateProcThreadAttribute(
                    list_ptr,
                    0,
                    PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                    inherit.as_mut_ptr().cast(),
                    size_of_val(&inherit),
                    null_mut(),
                    null(),
                )
            } == 0
            {
                return Err(io::Error::last_os_error());
            }
            let container = match shut {
                Shut::AppContainer => {
                    let name = wide("sidegrid.script.helper");
                    let mut sid = null_mut();
                    // SAFETY: a valid nul-ended name and an out-pointer; the SID is freed by `Sid`.
                    let made = unsafe {
                        DeriveAppContainerSidFromAppContainerName(name.as_ptr(), &mut sid)
                    };
                    if made < 0 {
                        return Err(io::Error::other("no app container"));
                    }
                    Some(Sid(sid))
                }
                _ => None,
            };
            let mut capabilities = SECURITY_CAPABILITIES {
                AppContainerSid: container.as_ref().map_or(null_mut(), |s| s.0),
                Capabilities: null_mut(),
                CapabilityCount: 0,
                Reserved: 0,
            };
            if container.is_some() {
                // SAFETY: the list has room for this second attribute, and `capabilities` outlives the creation.
                if unsafe {
                    UpdateProcThreadAttribute(
                        list_ptr,
                        0,
                        PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize,
                        std::ptr::from_mut(&mut capabilities).cast(),
                        size_of::<SECURITY_CAPABILITIES>(),
                        null_mut(),
                        null(),
                    )
                } == 0
                {
                    return Err(io::Error::last_os_error());
                }
            }
            let token = match shut {
                Shut::Restricted => Some(token(true)?),
                Shut::LowIntegrity => Some(token(false)?),
                _ => None,
            };

            // SAFETY: all-zero is a valid start for these plain structures.
            let mut info: STARTUPINFOEXW = unsafe { zeroed() };
            info.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
            info.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
            info.StartupInfo.hStdInput = child_in.0;
            info.StartupInfo.hStdOutput = child_out.0;
            info.StartupInfo.hStdError = null_out.0;
            info.lpAttributeList = list_ptr;
            let mut line = format!("\"{}\"", program.display());
            for arg in args {
                line.push_str(&format!(" \"{}\"", arg.to_string_lossy()));
            }
            let mut line = wide(line);
            let program = wide(program);
            let folder = wide(folder);
            // An empty environment: a block that is only its end.
            let environment = [0u16, 0u16];
            let flags = EXTENDED_STARTUPINFO_PRESENT
                | CREATE_NO_WINDOW
                | CREATE_SUSPENDED
                | CREATE_UNICODE_ENVIRONMENT;
            // SAFETY: all-zero is a valid start for the output structure.
            let mut made: PROCESS_INFORMATION = unsafe { zeroed() };
            // SAFETY: every pointer is to something that lives through the call; `line` is writable, as it must be.
            let created = unsafe {
                match &token {
                    Some(token) => CreateProcessAsUserW(
                        token.0,
                        program.as_ptr(),
                        line.as_mut_ptr(),
                        null(),
                        null(),
                        1,
                        flags,
                        environment.as_ptr().cast(),
                        folder.as_ptr(),
                        std::ptr::from_ref(&info.StartupInfo),
                        &mut made,
                    ),
                    None => CreateProcessW(
                        program.as_ptr(),
                        line.as_mut_ptr(),
                        null(),
                        null(),
                        1,
                        flags,
                        environment.as_ptr().cast(),
                        folder.as_ptr(),
                        std::ptr::from_ref(&info.StartupInfo),
                        &mut made,
                    ),
                }
            };
            if created == 0 {
                return Err(io::Error::last_os_error());
            }
            let (thread, process) = (Own(made.hThread), Own(made.hProcess));
            let mut process = Process(process.give());
            // In the job before it runs a single instruction.
            // SAFETY: the process handle is open.
            if let Err(error) = job.hold(process.0 as RawHandle) {
                process.kill();
                return Err(error);
            }
            // SAFETY: the thread handle is open and the thread is suspended.
            if unsafe { ResumeThread(thread.0) } == u32::MAX {
                let error = io::Error::last_os_error();
                process.kill();
                return Err(error);
            }
            Ok(process)
        })();
        // SAFETY: the list was initialised above.
        unsafe { DeleteProcThreadAttributeList(list_ptr) };
        let process = result?;
        // SAFETY: the host's ends are open, not inherited, and from here owned by the files.
        let (stdin, stdout) = unsafe {
            (
                File::from_raw_handle(host_in.give() as RawHandle),
                File::from_raw_handle(host_out.give() as RawHandle),
            )
        };
        Ok(Launched {
            stdin: Box::new(stdin),
            stdout: Box::new(stdout),
            process,
            shut,
        })
    }

    /// A token of this process with no privileges and low integrity, and with restricting SIDs when asked.
    fn token(restricting: bool) -> io::Result<Own> {
        let mut mine = null_mut();
        // SAFETY: the pseudo handle of this process, and an out-pointer.
        if unsafe {
            OpenProcessToken(
                GetCurrentProcess(),
                TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT,
                &mut mine,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        let mine = Own(mine);
        let sids = if restricting {
            vec![
                Sid::of("S-1-1-0")?,
                Sid::of("S-1-5-32-545")?,
                Sid::of("S-1-5-12")?,
            ]
        } else {
            Vec::new()
        };
        let restrict: Vec<SID_AND_ATTRIBUTES> = sids
            .iter()
            .map(|s| SID_AND_ATTRIBUTES {
                Sid: s.0,
                Attributes: 0,
            })
            .collect();
        let mut made = null_mut();
        // SAFETY: the token is open; `restrict` and the SIDs in it live through the call.
        if unsafe {
            CreateRestrictedToken(
                mine.0,
                DISABLE_MAX_PRIVILEGE,
                0,
                null(),
                0,
                null(),
                restrict.len() as u32,
                if restrict.is_empty() {
                    null()
                } else {
                    restrict.as_ptr()
                },
                &mut made,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        let made = Own(made);
        if restricting {
            // With restricting SIDs, what the process makes (its threads, its own token) has to be open to them too, or it
            // cannot even start.
            let mut acl = vec![0u32; 64];
            let acl_ptr = acl.as_mut_ptr().cast::<ACL>();
            // SAFETY: the buffer is 256 bytes and aligned for an ACL; the SIDs are valid and live through the calls.
            let built = unsafe {
                InitializeAcl(acl_ptr, 256, ACL_REVISION) != 0
                    && sids.iter().all(|sid| {
                        AddAccessAllowedAce(acl_ptr, ACL_REVISION, GENERIC_ALL, sid.0) != 0
                    })
            };
            if !built {
                return Err(io::Error::last_os_error());
            }
            let dacl = TOKEN_DEFAULT_DACL {
                DefaultDacl: acl_ptr,
            };
            // SAFETY: the token is open for adjusting, and the ACL lives through the call.
            if unsafe {
                SetTokenInformation(
                    made.0,
                    TokenDefaultDacl,
                    std::ptr::from_ref(&dacl).cast(),
                    size_of::<TOKEN_DEFAULT_DACL>() as u32,
                )
            } == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        let low = Sid::of("S-1-16-4096")?;
        let label = TOKEN_MANDATORY_LABEL {
            Label: SID_AND_ATTRIBUTES {
                Sid: low.0,
                Attributes: SE_GROUP_INTEGRITY,
            },
        };
        // SAFETY: the SID is valid, so its length can be asked.
        let length = size_of::<TOKEN_MANDATORY_LABEL>() as u32 + unsafe { GetLengthSid(low.0) };
        // SAFETY: the token is open for adjusting, and `label` and the SID live through the call.
        if unsafe {
            SetTokenInformation(
                made.0,
                TokenIntegrityLevel,
                std::ptr::from_ref(&label).cast(),
                length,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(made)
    }
}
