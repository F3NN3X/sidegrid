//! One running app for each data folder. A second start asks the first to show itself, and ends.
#![allow(unsafe_code)]
// The one place the app calls Windows itself. The handles are made here and closed when they are dropped.
use sidegrid_server::store::disk;
use std::path::Path;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForMultipleObjects,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};

/// Things with a name that all programs of this user can see, as long as one of them holds them: one to show the running app, and
/// one to have it quit.
pub struct Only {
    show: HANDLE,
    quit: HANDLE,
}

// SAFETY: the handles can be used from any thread.
unsafe impl Send for Only {}

fn name(root: &Path, what: &str) -> Vec<u16> {
    let folder = root.to_string_lossy().to_lowercase();
    let folder = disk::version(folder.as_bytes());
    let name = format!("Local\\sidegrid-app-{folder}-{what}");
    name.encode_utf16().chain([0]).collect()
}

const SHOW: &str = "show";
const QUIT: &str = "quit";

impl Only {
    /// None when an app already runs on this folder. With `show` that one comes to the front.
    pub fn claim(root: &Path, show: bool) -> Option<Self> {
        let make = |what: &str| {
            let name = name(root, what);
            // SAFETY: the name outlives the call, and the error is read before anything else can change it.
            unsafe {
                let event = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
                (event, GetLastError() == ERROR_ALREADY_EXISTS)
            }
        };
        let (shows, there) = make(SHOW);
        let (quits, _) = make(QUIT);
        let only = Self {
            show: shows,
            quit: quits,
        };
        if !there {
            return Some(only);
        }
        if show {
            // SAFETY: the handle is open. The first app may only come to the front when this one, which the user started, lets it.
            unsafe {
                AllowSetForegroundWindow(ASFW_ANY);
                SetEvent(only.show);
            }
        }
        None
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
                    _ => return,
                }
            }
        });
    }

    /// Whether an app runs on this folder.
    pub fn is_there(root: &Path) -> bool {
        with(root, SHOW, |_| ())
    }

    /// Asks the one that runs to quit. False when there is none.
    pub fn ask_to_quit(root: &Path) -> bool {
        with(root, QUIT, |event| {
            // SAFETY: the handle is open.
            unsafe { SetEvent(event) };
        })
    }
}

/// Does something with an event that another app holds. False when there is none.
fn with(root: &Path, what: &str, work: impl Fn(HANDLE)) -> bool {
    let name = name(root, what);
    // SAFETY: the name outlives the call, and the handle is checked, and closed once.
    unsafe {
        let event = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
        if event.is_null() {
            return false;
        }
        work(event);
        CloseHandle(event);
    }
    true
}

impl Drop for Only {
    fn drop(&mut self) {
        for event in [self.show, self.quit] {
            // SAFETY: the handles are this one's own, closed once.
            unsafe { CloseHandle(event) };
        }
    }
}
