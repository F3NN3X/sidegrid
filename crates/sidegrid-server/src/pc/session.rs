//! The end of the Windows session: signing out, a restart, or an installer that closes what it replaces. And that the PC goes to
//! sleep and woke up. Only a window hears of these, so there is one that is never shown.
use super::wide;
use sidegrid_sources::{asleep, wake};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Power::RegisterSuspendResumeNotification;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DEVICE_NOTIFY_WINDOW_HANDLE, DefWindowProcW, DispatchMessageW, GetMessageW,
    GetSystemMetrics, MSG, PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND, RegisterClassW, SM_SHUTTINGDOWN,
    WM_ENDSESSION, WM_POWERBROADCAST, WM_QUERYENDSESSION, WNDCLASSW,
};

static ENDING: AtomicBool = AtomicBool::new(false);
static AT_END: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Whether the session is ending. Whatever is gone now is meant to be gone.
pub fn ending() -> bool {
    // SAFETY: it only reads a number.
    ENDING.load(Ordering::SeqCst) || unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } != 0
}

/// Calls `at_end` once when the session ends. Windows ends the process when it comes back, so it stops everything first.
pub fn watch(at_end: impl Fn() + Send + Sync + 'static) {
    if AT_END.set(Box::new(at_end)).is_ok() {
        std::thread::spawn(listen);
    }
}

unsafe extern "system" fn hear(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_QUERYENDSESSION => {
            ENDING.store(true, Ordering::SeqCst);
            1
        }
        // Zero: another program held it back, and the session goes on.
        WM_ENDSESSION if w == 0 => {
            ENDING.store(false, Ordering::SeqCst);
            0
        }
        WM_ENDSESSION => {
            ENDING.store(true, Ordering::SeqCst);
            if let Some(at_end) = AT_END.get() {
                at_end();
            }
            0
        }
        // Windows waits for the answer, but for about 2 seconds at most. This comes back sooner.
        WM_POWERBROADCAST if w == PBT_APMSUSPEND as usize => {
            asleep::begins();
            1
        }
        // Said each time, whoever or whatever woke it.
        WM_POWERBROADCAST if w == PBT_APMRESUMEAUTOMATIC as usize => {
            asleep::ends();
            wake::came();
            1
        }
        // SAFETY: handed on as it came.
        _ => unsafe { DefWindowProcW(window, message, w, l) },
    }
}

fn listen() {
    let name = wide("SidegridSession");
    // SAFETY: the class and its name outlive the window, which lives on this thread until the process ends.
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(hear),
            hInstance: GetModuleHandleW(null()),
            lpszClassName: name.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&class);
        // A window for messages only would not hear of it, so it is a real one that is never shown.
        let window = CreateWindowExW(
            0,
            name.as_ptr(),
            name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            class.hInstance,
            null(),
        );
        if window.is_null() {
            return;
        }
        // A PC that stays half awake with its screen off says it only to who asked. One that hears it twice counts it once.
        RegisterSuspendResumeNotification(window, DEVICE_NOTIFY_WINDOW_HANDLE);
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    }
}
