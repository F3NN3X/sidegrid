//! A window that only shows something: it takes no focus, is in no list of windows, and moves nothing else aside. Windows itself is asked
//! for all of it: Tauri's own way to show a window or to fill a monitor with it brings it to the front.
#![allow(unsafe_code)]
// Each call is given a window of ours, and says no for one that is gone.
use tauri::WebviewWindow;
use windows::Win32::Foundation::HWND as Handle;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::UI::Shell::{ITaskbarList2, TaskbarList};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetWindowLongPtrW, GetWindowRect, HWND_BOTTOM, HWND_NOTOPMOST,
    HWND_TOPMOST, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_OVERLAPPEDWINDOW, WS_POPUP,
};

/// Left, top, width and height, in the monitors' own pixels.
pub type Rect = (i32, i32, u32, u32);

fn handle(window: &WebviewWindow) -> Option<HWND> {
    window.hwnd().ok().map(|handle| handle.0)
}

/// Before it is shown for the first time.
pub fn make(window: &WebviewWindow) {
    let Some(window) = handle(window) else {
        return;
    };
    // SAFETY: see above. A window for tools is in no Alt+Tab, and a touch on one that is never active leaves the game in front.
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_STYLE) & !(WS_OVERLAPPEDWINDOW as isize);
        SetWindowLongPtrW(window, GWL_STYLE, style | WS_POPUP as isize);
        let more = (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize;
        // With the style of an app it would be in the lists all the same.
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE) & !(WS_EX_APPWINDOW as isize);
        SetWindowLongPtrW(window, GWL_EXSTYLE, style | more);
    }
}

/// Shows it there. `below`: under all that is open, else over it. Whether it is there now.
pub fn put(window: &WebviewWindow, (x, y, width, height): Rect, below: bool) -> bool {
    let Some(own) = handle(window) else {
        return false;
    };
    // Windows doesn't let an app that isn't in front put a window over the others. By way of those that are always on top it does.
    let after = if below {
        [HWND_BOTTOM; 2]
    } else {
        [HWND_TOPMOST, HWND_NOTOPMOST]
    };
    let (width, height) = (width.cast_signed(), height.cast_signed());
    // Twice: on the way to a monitor with another scale Windows changes the size.
    for after in after {
        // SAFETY: see above.
        unsafe {
            let how = SWP_NOACTIVATE | SWP_SHOWWINDOW;
            SetWindowPos(own, after, x, y, width, height, how);
        }
    }
    is_at(
        window,
        (x, y, width.cast_unsigned(), height.cast_unsigned()),
    )
}

pub fn is_at(window: &WebviewWindow, rect: Rect) -> bool {
    let mut now = RECT::default();
    // SAFETY: see above, and the four numbers outlive the call.
    let is_known = handle(window).is_some_and(|own| unsafe { GetWindowRect(own, &mut now) } != 0);
    let size = (now.right - now.left, now.bottom - now.top);
    let size = (size.0.cast_unsigned(), size.1.cast_unsigned());
    is_known && (now.left, now.top, size.0, size.1) == rect
}

pub fn hide(window: &WebviewWindow) {
    if let Some(window) = handle(window) {
        // SAFETY: see above.
        unsafe { ShowWindow(window, SW_HIDE) };
    }
}

/// The taskbar of its monitor goes under it, as under a film.
pub fn fills(window: &WebviewWindow) {
    let own = window.clone();
    // The thread of the windows is the one that has COM.
    let _ = window.run_on_main_thread(move || {
        let Some(window) = handle(&own) else {
            return;
        };
        // SAFETY: the list is made, used and let go of here.
        let done = unsafe {
            let list = CoCreateInstance::<_, ITaskbarList2>(&TaskbarList, None, CLSCTX_ALL);
            list.and_then(|list| {
                list.HrInit()?;
                list.MarkFullscreenWindow(Handle(window), true)
            })
        };
        if let Err(e) = done {
            sidegrid_server::log::say(&format!("the taskbar can't be asked to go under: {e}"));
        }
    });
}
