//! One running app for each data folder. A second start asks the first to show itself, and ends.
#![allow(unsafe_code)]
// The one place the app calls Windows itself. The handles are made here and closed when they are dropped.
use sidegrid_server::store::disk;
use std::path::Path;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForMultipleObjects,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, MB_ICONINFORMATION, MessageBoxW,
};

/// Things with a name that all programs of this user can see, as long as one of them holds them: one to show the running app, and
/// one to have it quit.
pub struct Only {
    show: HANDLE,
    quit: HANDLE,
}

// SAFETY: the handles can be used from any thread.
unsafe impl Send for Only {}

/// Whether another app runs on a folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Other {
    None,
    There,
    /// It runs as administrator and this one doesn't, so Windows lets nothing be asked of it.
    OutOfReach,
    /// Windows didn't give what tells it.
    Unknown,
}

fn name(root: &Path, what: &str) -> Vec<u16> {
    let folder = root.to_string_lossy().to_lowercase();
    let folder = disk::version(folder.as_bytes());
    let name = format!("Local\\sidegrid-app-{folder}-{what}");
    name.encode_utf16().chain([0]).collect()
}

const SHOW: &str = "show";
const QUIT: &str = "quit";

impl Only {
    /// An error when an app already runs on this folder, or when Windows doesn't let that be known. With `show` that one comes to the front, if it can be reached.
    pub fn claim(root: &Path, show: bool) -> Result<Self, Other> {
        let make = |what: &str| {
            let name = name(root, what);
            // SAFETY: the name outlives the call, and the error is read before anything else can change it.
            unsafe {
                let event = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
                (event, GetLastError())
            }
        };
        let why = |error| match error {
            ERROR_ACCESS_DENIED => Other::OutOfReach,
            _ => Other::Unknown,
        };
        let (shows, error) = make(SHOW);
        if shows.is_null() {
            return Err(why(error));
        }
        let (quits, no_quit) = make(QUIT);
        if quits.is_null() && error != ERROR_ALREADY_EXISTS {
            // SAFETY: it is open, and nobody else has this handle.
            unsafe { CloseHandle(shows) };
            return Err(why(no_quit));
        }
        let only = Self {
            show: shows,
            quit: quits,
        };
        if error != ERROR_ALREADY_EXISTS {
            return Ok(only);
        }
        if show {
            // SAFETY: the handle is open. The first app may only come to the front when this one, which the user started, lets it.
            unsafe {
                AllowSetForegroundWindow(ASFW_ANY);
                SetEvent(only.show);
            }
        }
        Err(Other::There)
    }

    /// Calls `show` each time another start asks for it, and `quit` when it is asked to quit.
    pub fn when_asked(self, show: impl Fn() + Send + 'static, quit: impl Fn() + Send + 'static) {
        std::thread::spawn(move || {
            let only = self;
            let both = [only.show, only.quit];
            loop {
                // SAFETY: both handles are open as long as `only` is here.
                match unsafe { WaitForMultipleObjects(2, both.as_ptr(), 0, INFINITE) } {
                    WAIT_OBJECT_0 => show(),
                    n if n == WAIT_OBJECT_0 + 1 => quit(),
                    // Nobody can ask any more, and this is still the one app on the folder: the handles go when the app does.
                    _ => return std::mem::forget(only),
                }
            }
        });
    }

    /// Whether an app runs on this folder.
    pub fn is_there(root: &Path) -> bool {
        with(root, SHOW, |_| ()) != Other::None
    }

    /// Asks the one that runs to quit.
    pub fn ask_to_quit(root: &Path) -> Other {
        with(root, QUIT, |event| {
            // SAFETY: the handle is open.
            unsafe { SetEvent(event) };
        })
    }
}

/// Says why this start does nothing, when nobody would see it otherwise. `app` is what the program is called.
pub fn say_why(other: Other, app: &str) {
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let say = match other {
        Other::OutOfReach => format!(
            "{app} is already running as administrator. Open it from its icon in the system tray, or right-click the icon, choose Quit and start it again."
        ),
        Other::Unknown => format!(
            "{app} didn't start, because Windows couldn't say whether it is running already. Try again, or restart the PC."
        ),
        Other::None | Other::There => return,
    };
    let (say, app) = (wide(&say), wide(app));
    // SAFETY: the texts end with a zero and outlive the call.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            say.as_ptr(),
            app.as_ptr(),
            MB_ICONINFORMATION,
        )
    };
}

/// Does something with an event that another app holds.
fn with(root: &Path, what: &str, work: impl Fn(HANDLE)) -> Other {
    let name = name(root, what);
    // SAFETY: the name outlives the call, and the handle is checked, and closed once.
    unsafe {
        let event = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
        if event.is_null() {
            return match GetLastError() {
                ERROR_ACCESS_DENIED => Other::OutOfReach,
                _ => Other::None,
            };
        }
        work(event);
        CloseHandle(event);
    }
    Other::There
}

impl Drop for Only {
    fn drop(&mut self) {
        for event in [self.show, self.quit] {
            // SAFETY: the handles are this one's own, closed once.
            unsafe { CloseHandle(event) };
        }
    }
}

#[test]
fn an_app_that_runs_as_administrator_is_there_too() {
    use windows_sys::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW as from_text, SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
    let root = std::env::temp_dir().join(format!("sidegrid-one-{}", std::process::id()));
    // Such an app's events can be waited for by others, and nothing else. Everybody may do that with these, this user too.
    let only_wait: Vec<u16> = "D:(A;;0x100000;;;WD)\0".encode_utf16().collect();
    let mut rights = std::ptr::null_mut();
    let events = [SHOW, QUIT].map(|what| {
        let name = name(&root, what);
        // SAFETY: the texts end with a zero, and all of it outlives the calls. The rights are some bytes that go with the test.
        unsafe {
            let text = only_wait.as_ptr();
            let made = from_text(text, SDDL_REVISION_1, &raw mut rights, std::ptr::null_mut());
            assert_ne!(made, 0);
            let with = SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: rights,
                bInheritHandle: 0,
            };
            CreateEventW(&raw const with, 0, 0, name.as_ptr())
        }
    });
    assert!(events.iter().all(|event| !event.is_null()));
    assert_eq!(Only::claim(&root, true).err(), Some(Other::OutOfReach));
    assert!(Only::is_there(&root));
    assert_eq!(Only::ask_to_quit(&root), Other::OutOfReach);
    for event in events {
        // SAFETY: it is this test's own, closed once.
        unsafe { CloseHandle(event) };
    }
    let first = Only::claim(&root, true).expect("nobody has it now");
    assert_eq!(Only::claim(&root, true).err(), Some(Other::There));
    assert_eq!(Only::ask_to_quit(&root), Other::There);
    drop(first);
    assert_eq!(Only::ask_to_quit(&root), Other::None);
}

#[test]
fn without_both_of_its_events_it_does_not_start() {
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let root = std::env::temp_dir().join(format!("sidegrid-one-half-{}", std::process::id()));
    let name = name(&root, QUIT);
    // Something else has the name of the second one, so Windows doesn't make it.
    // SAFETY: the name outlives the call, and the handle is closed once.
    let other = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    assert!(!other.is_null());
    assert_eq!(Only::claim(&root, true).err(), Some(Other::Unknown));
    assert!(!Only::is_there(&root), "nothing of it is left");
    // SAFETY: it is this test's own.
    unsafe { CloseHandle(other) };
    assert!(Only::claim(&root, true).is_ok());
}
