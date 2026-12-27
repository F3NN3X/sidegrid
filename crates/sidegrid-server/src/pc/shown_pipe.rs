//! The two pipes between Sidegrid and Rust Panel: what they are called, who may open ours, and which program is at the other end of one. What
//! is said over them is in `shown/`.
use super::private_file::{under, user};
use super::process::Process;
use super::wide;
use sidegrid_build::IS_REAL;
use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::io::AsRawHandle;
use std::path::PathBuf;
use std::ptr::{from_ref, null_mut};
use tokio::net::windows::named_pipe::{NamedPipeClient, NamedPipeServer, ServerOptions};
use windows_sys::Win32::System::Pipes::{GetNamedPipeClientProcessId, GetNamedPipeServerProcessId};
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;

/// What a test or a try gives, in the place of the real ones: the name of our pipe, that of the other one, and the program that is Rust Panel,
/// with a `|` between them. Only a debug build looks at it.
const GIVEN: &str = "SIDEGRID_SHOWN_PIPES";
/// Where the setup of Rust Panel leaves its folder. Only an administrator can write there, and in that folder.
const INSTALLED: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{78502DE2-57A3-4706-8287-0751DEBBBE75}_is1";
const PROGRAM: &str = "rust-panel.exe";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pipes {
    pub ours: String,
    pub theirs: String,
    /// None: the one that is installed.
    program: Option<PathBuf>,
}

impl Pipes {
    /// Those of whoever runs this. A debug build has only the ones that are given, and one that is shipped only the real ones, or none when it
    /// runs with a data folder that was given or isn't Sidegrid itself: neither a test nor a try ever speaks with somebody's own.
    pub fn find() -> Option<Self> {
        let set = |name: &str| std::env::var_os(name);
        named(
            cfg!(debug_assertions),
            IS_REAL,
            session(std::process::id()),
            set,
        )
    }

    /// Whether this process is Rust Panel: the program that is installed, run by this user, where this user sits.
    fn is_them(&self, pid: u32) -> bool {
        let here = session(std::process::id());
        let Some(process) = Process::open(pid).filter(|_| here.is_some() && session(pid) == here)
        else {
            return false;
        };
        let program = self.program.clone().or_else(installed);
        process.is_ours() && program.is_some_and(|program| process.runs(&program))
    }

    pub fn is_client(&self, pipe: &NamedPipeServer) -> bool {
        let mut pid = 0;
        // SAFETY: the pipe is open, and the number outlives the call.
        let is_told = unsafe { GetNamedPipeClientProcessId(pipe.as_raw_handle(), &mut pid) } != 0;
        is_told && self.is_them(pid)
    }

    pub fn is_server(&self, pipe: &NamedPipeClient) -> bool {
        let mut pid = 0;
        // SAFETY: as above.
        let is_told = unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut pid) } != 0;
        is_told && self.is_them(pid)
    }
}

fn named(
    is_debug: bool,
    is_real: bool,
    session: Option<u32>,
    set: impl Fn(&str) -> Option<OsString>,
) -> Option<Pipes> {
    let set = |name: &str| set(name).filter(|value| !value.is_empty());
    if is_debug {
        let given = set(GIVEN)?.into_string().ok()?;
        let mut parts = given.splitn(3, '|').map(str::to_string);
        return Some(Pipes {
            ours: parts.next()?,
            theirs: parts.next()?,
            program: Some(parts.next()?.into()),
        });
    }
    let session = session.filter(|_| is_real && set("SIDEGRID_DATA_DIR").is_none())?;
    let name = |app| format!(r"\\.\pipe\{app}.Shown.{session}");
    Some(Pipes {
        ours: name("Sidegrid"),
        theirs: name("RustPanel"),
        program: None,
    })
}

/// Who sits at the PC has one, and another user who is signed in too has another one.
fn session(pid: u32) -> Option<u32> {
    let mut session = 0;
    // SAFETY: the number outlives the call.
    (unsafe { ProcessIdToSessionId(pid, &mut session) } != 0).then_some(session)
}

fn installed() -> Option<PathBuf> {
    let mut text = [0u16; 1024];
    let mut size = size_of_val(&text) as u32;
    // SAFETY: the names end with a zero, and the buffer is as large as is said. What comes back ends with a zero too.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide(INSTALLED).as_ptr(),
            wide("InstallLocation").as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            text.as_mut_ptr().cast(),
            &mut size,
        )
    };
    let end = text.iter().position(|c| *c == 0)?;
    let folder = (read == 0 && end > 0).then(|| OsString::from_wide(&text[..end]))?;
    Some(PathBuf::from(folder).join(PROGRAM))
}

/// Makes our pipe. It has one end that is used again and again and never closed: while it is there nobody else can make one with its name, and
/// when somebody has done so before, there is none.
pub fn create(name: &str) -> io::Result<NamedPipeServer> {
    let user = user()?;
    // Only the user and Windows itself, nobody over the network, and no program that is held apart, as a page's in a browser is: one that could only read would
    // still keep the one end busy.
    let rule = format!("D:P(A;;GA;;;SY)(A;;GRGW;;;{user})S:(ML;;NWNR;;;ME)");
    under(&rule, |attributes| {
        let mut options = ServerOptions::new();
        options
            .first_pipe_instance(true)
            .reject_remote_clients(true)
            .max_instances(1);
        let attributes = from_ref(attributes).cast_mut().cast();
        // SAFETY: the rule outlives the call, which only reads it.
        unsafe { options.create_with_security_attributes_raw(name, attributes) }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null;
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, GENERIC_READ, INVALID_HANDLE_VALUE, LocalFree,
    };
    use windows_sys::Win32::Security::Authorization::ConvertStringSidToSidW;
    use windows_sys::Win32::Security::{
        DuplicateTokenEx, ImpersonateLoggedOnUser, RevertToSelf, SID_AND_ATTRIBUTES,
        SecurityImpersonation, SetTokenInformation, TOKEN_ALL_ACCESS, TOKEN_DUPLICATE,
        TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TokenImpersonation, TokenIntegrityLevel,
    };
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, OPEN_EXISTING};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    /// Does this as a program of the same user that is held as low as a page's in a browser.
    fn held_low<T>(what: impl FnOnce() -> T) -> T {
        // SAFETY: each handle and block is one that Windows just gave, checked, and let go at the end. Only this thread is held low.
        unsafe {
            let (mut own, mut low, mut sid) = (null_mut(), null_mut(), null_mut());
            let rights = TOKEN_DUPLICATE | TOKEN_QUERY;
            assert_ne!(OpenProcessToken(GetCurrentProcess(), rights, &mut own), 0);
            let (level, kind) = (SecurityImpersonation, TokenImpersonation);
            let copied = DuplicateTokenEx(own, TOKEN_ALL_ACCESS, null(), level, kind, &mut low);
            assert_ne!(copied, 0);
            assert_ne!(
                ConvertStringSidToSidW(wide("S-1-16-4096").as_ptr(), &mut sid),
                0
            );
            // SE_GROUP_INTEGRITY
            let label = TOKEN_MANDATORY_LABEL {
                Label: SID_AND_ATTRIBUTES {
                    Sid: sid,
                    Attributes: 0x20,
                },
            };
            let size = size_of_val(&label) as u32;
            let set = SetTokenInformation(low, TokenIntegrityLevel, from_ref(&label).cast(), size);
            assert_ne!(set, 0);
            assert_ne!(ImpersonateLoggedOnUser(low), 0);
            let done = what();
            assert_ne!(RevertToSelf(), 0);
            LocalFree(sid);
            CloseHandle(low);
            CloseHandle(own);
            done
        }
    }

    #[tokio::test]
    async fn a_program_that_is_held_low_cant_keep_it_busy() {
        let name = format!(r"\\.\pipe\sidegrid-test-low-{}", std::process::id());
        let _pipe = create(&name).expect("a pipe");
        let open = || {
            let name = wide(&name);
            // SAFETY: the name outlives the call, and the handle is closed.
            unsafe {
                let how = OPEN_EXISTING;
                let handle =
                    CreateFileW(name.as_ptr(), GENERIC_READ, 0, null(), how, 0, null_mut());
                let error = io::Error::last_os_error();
                if handle == INVALID_HANDLE_VALUE {
                    return Err(error.raw_os_error());
                }
                CloseHandle(handle);
                Ok(())
            }
        };
        assert_eq!(held_low(open), Err(Some(ERROR_ACCESS_DENIED as i32)));
        assert_eq!(open(), Ok(()));
    }

    #[test]
    fn never_somebodys_own_in_a_test_or_a_try() {
        let none = |_: &str| None;
        assert_eq!(named(true, true, Some(1), none), None, "a debug build");
        assert_eq!(named(false, false, Some(1), none), None, "not Sidegrid");
        assert_eq!(named(false, true, None, none), None, "nobody sits there");
        let tried = |name: &str| (name == "SIDEGRID_DATA_DIR").then(|| "x".into());
        assert_eq!(named(false, true, Some(1), tried), None, "a given folder");
        let given = |name: &str| (name == GIVEN).then(|| "a|b|c".into());
        let real = named(false, true, Some(7), given).expect("the real ones");
        assert_eq!(real.ours, r"\\.\pipe\Sidegrid.Shown.7");
        assert_eq!(real.theirs, r"\\.\pipe\RustPanel.Shown.7");
        assert_eq!(real.program, None);
        let given = named(true, true, None, given).expect("the given ones");
        assert_eq!(given.program, Some("c".into()));
    }
}
