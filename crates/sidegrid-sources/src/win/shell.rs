//! Has Windows open something, as a double click on it does.
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, w};

/// Whether something took it. It can take a while, so it is for a thread of its own.
pub fn open(what: &str) -> bool {
    let what = HSTRING::from(what);
    // SAFETY: both texts end with a zero and are there until it is back. COM, which Windows can need for it, is this thread's own, and is
    // let go on it when it was set up.
    unsafe {
        let has_com =
            CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
        let done = ShellExecuteW(None, w!("open"), &what, None, None, SW_SHOWNORMAL);
        if has_com {
            CoUninitialize();
        }
        // As its documentation has it: 32 and less is why not.
        done.0 as usize > 32
    }
}
