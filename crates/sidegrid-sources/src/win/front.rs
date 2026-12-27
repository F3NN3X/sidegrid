//! The program in front, on a thread of its own: Windows calls it when another window gets the focus, so nothing is asked again and
//! again. The title of a window is never read.
use super::names;
use super::system;
use crate::machine::front::{Focus, Front, after};
use std::cell::RefCell;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use tokio::sync::watch;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZESTART, FindWindowExW,
    GetClassNameW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, IsIconic, IsWindow,
    KillTimer, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetTimer, WINEVENT_OUTOFCONTEXT,
    WM_QUIT, WM_TIMER,
};
use windows::core::{PCWSTR, w};

/// It is looked at this often besides, in milliseconds: a program can end while a display of ours has the focus, and nobody says that.
const SAFETY: u32 = 5_000;
/// A window of an app from the Store is there a moment before the app is in it.
const SOON: u32 = 300;

/// Windows of the shell that are the desktop.
const DESKTOP: [&str; 2] = ["Progman", "WorkerW"];
/// Windows of the shell that are only there for a moment: the taskbars and the switchers.
const PASSING: [&str; 6] = [
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "XamlExplorerHostIslandWindow",
    "MultitaskingViewFrame",
    "ForegroundStaging",
    "TaskSwitcherWnd",
];
/// The programs of the shell that show Start, the search, the notifications and the lock screen.
const SHELL: [&str; 6] = [
    "startmenuexperiencehost.exe",
    "searchhost.exe",
    "searchapp.exe",
    "shellexperiencehost.exe",
    "shellhost.exe",
    "lockapp.exe",
];
/// The window around an app from the Store. It is of a program that is the same for all of them, and the app is in it.
const FRAME: &str = "ApplicationFrameWindow";

/// What the thread knows. The call from Windows brings nothing of ours with it, so it is found by the thread.
struct Looker {
    say: watch::Sender<Option<String>>,
    /// The last window that was a program's.
    last: HWND,
    timer: usize,
}

thread_local!(static LOOKER: RefCell<Option<Looker>> = const { RefCell::new(None) });

/// Ends the thread when it goes. Nobody waits for it.
struct Guard {
    /// The thread, once it can be told; `ENDED` when it is to end before that.
    thread: Arc<AtomicU32>,
}

const STARTS: u32 = 0;
/// No thread has this number: they are multiples of four.
const ENDED: u32 = u32::MAX;

impl Drop for Guard {
    fn drop(&mut self) {
        let thread = self.thread.swap(ENDED, Ordering::SeqCst);
        if thread != STARTS && thread != ENDED {
            // SAFETY: a message without anything in it. The thread is there: it takes its number away before it ends.
            let _ = unsafe { PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
        }
    }
}

/// None when no thread can be made for it.
pub fn follow() -> Option<Front> {
    let (say, now) = watch::channel(None);
    let thread = Arc::new(AtomicU32::new(STARTS));
    let own = Arc::clone(&thread);
    std::thread::Builder::new()
        .name("program-in-front".into())
        .spawn(move || listen(say, &own))
        .ok()?;
    Some(Front {
        now,
        guard: Box::new(Guard { thread }),
    })
}

fn listen(say: watch::Sender<Option<String>>, thread: &AtomicU32) {
    LOOKER.set(Some(Looker {
        say,
        last: HWND::default(),
        timer: 0,
    }));
    let hook = |event| {
        // SAFETY: `moved` is there as long as the program, and is called on this thread, which reads its messages below.
        unsafe { SetWinEventHook(event, event, None, Some(moved), 0, 0, WINEVENT_OUTOFCONTEXT) }
    };
    // Only these two: what lies between them is every menu that opens.
    let hooks = [EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZESTART].map(hook);
    let mut message = MSG::default();
    // SAFETY: the message outlives each call; the first of them makes the line of messages that the guard writes to.
    unsafe {
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        let own = GetCurrentThreadId();
        let begins = thread.compare_exchange(STARTS, own, Ordering::SeqCst, Ordering::SeqCst);
        if begins.is_ok() {
            look();
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                if message.message == WM_TIMER {
                    look();
                } else {
                    DispatchMessageW(&message);
                }
            }
            let _ = thread.compare_exchange(own, ENDED, Ordering::SeqCst, Ordering::SeqCst);
        }
        for hook in hooks {
            let _ = UnhookWinEvent(hook);
        }
    }
    LOOKER.set(None);
}

unsafe extern "system" fn moved(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    look();
}

/// Looks who has the focus now, and says it when that is another one.
fn look() {
    LOOKER.with_borrow_mut(|looker| {
        let Some(looker) = looker else { return };
        // SAFETY: asks for the window with the focus, which can be none.
        let window = unsafe { GetForegroundWindow() };
        let found = focus(window);
        if matches!(found, Some(Focus::Program(_))) {
            looker.last = window;
        }
        // An app that isn't in its window yet is looked at again, and until then the one before stays.
        let focus = match &found {
            Some(Focus::Passing { .. }) | None => Focus::Passing {
                is_open: is_open(looker.last),
            },
            Some(other) => other.clone(),
        };
        looker.say.send_if_modified(|now| {
            let next = after(now.clone(), focus);
            let is_other = *now != next;
            *now = next;
            is_other
        });
        // SAFETY: a timer without a window belongs to this thread, and says so in its messages.
        unsafe {
            if looker.timer != 0 {
                let _ = KillTimer(None, looker.timer);
            }
            let wait = if found.is_none() { SOON } else { SAFETY };
            looker.timer = SetTimer(None, 0, wait, None);
        }
    });
}

/// Whether a window is there and not made small.
fn is_open(window: HWND) -> bool {
    // SAFETY: both only ask, and say no for a window that is gone.
    unsafe { IsWindow(Some(window)).as_bool() && !IsIconic(window).as_bool() }
}

fn class_of(window: HWND) -> String {
    let mut name = [0u16; 256];
    // SAFETY: the buffer outlives the call, which is told its length by the slice.
    let length = unsafe { GetClassNameW(window, &mut name) };
    String::from_utf16_lossy(&name[..usize::try_from(length).unwrap_or(0)])
}

fn process_of(window: HWND) -> u32 {
    let mut process = 0;
    // SAFETY: the number outlives the call; it stays 0 for a window that is gone.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    process
}

/// What this window is. None: the app of the Store that belongs in it isn't there yet.
fn focus(window: HWND) -> Option<Focus> {
    let passing = Some(Focus::Passing { is_open: true });
    if window.is_invalid() {
        return passing;
    }
    let class = class_of(window);
    if DESKTOP.contains(&class.as_str()) {
        return Some(Focus::Desktop);
    }
    if PASSING.contains(&class.as_str()) {
        return passing;
    }
    let process = if class == FRAME {
        // SAFETY: only asks for a window inside another; none is an error.
        let app = unsafe {
            FindWindowExW(
                Some(window),
                None,
                w!("Windows.UI.Core.CoreWindow"),
                PCWSTR::null(),
            )
        };
        process_of(app.ok()?)
    } else {
        process_of(window)
    };
    let Some(path) = names::path_of(process) else {
        // One that is shut to others, such as a game with a guard: the list of processes still has its file's name.
        let image = system::image_of(process)?;
        return Some(Focus::Program(names::stem(&image)));
    };
    let path = Path::new(&path);
    let file = path.file_name()?.to_string_lossy().to_lowercase();
    if is_ours(path) || SHELL.contains(&file.as_str()) {
        return passing;
    }
    Some(Focus::Program(names::program_name(&path.to_string_lossy())))
}

/// The app and the server are in one folder.
fn is_ours(path: &Path) -> bool {
    let folder = |path: &Path| Some(path.parent()?.to_string_lossy().to_lowercase());
    std::env::current_exe().is_ok_and(|own| folder(&own) == folder(path))
}
