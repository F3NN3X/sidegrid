//! What the user sees while everything is copied, and when that doesn't go. Windows' own dialogs: a window of ours keeps things in the very
//! folder that isn't there yet.
#![allow(unsafe_code)]
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;
use windows_sys::Win32::Foundation::{HWND, LPARAM, S_FALSE, S_OK, WPARAM};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::Controls::{
    TASKDIALOG_BUTTON, TASKDIALOG_FLAGS, TASKDIALOGCONFIG, TASKDIALOGCONFIG_0, TD_INFORMATION_ICON,
    TD_WARNING_ICON, TDF_ALLOW_DIALOG_CANCELLATION, TDF_CALLBACK_TIMER, TDF_SHOW_PROGRESS_BAR,
    TDF_USE_COMMAND_LINKS, TDM_CLICK_BUTTON, TDM_SET_PROGRESS_BAR_POS, TDN_BUTTON_CLICKED,
    TDN_TIMER,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MessageBoxW, SendMessageW};
use windows_sys::core::{BOOL, HRESULT, PCWSTR};

/// One that is over sooner is nothing to look at.
const SOON: Duration = Duration::from_secs(1);
const FIRST: i32 = 100;

type Show =
    unsafe extern "system" fn(*const TASKDIALOGCONFIG, *mut i32, *mut i32, *mut BOOL) -> HRESULT;
type Hears = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM, isize) -> HRESULT;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

struct Dialog<'a> {
    head: &'a str,
    text: &'a str,
    /// Each with what it does on a line of its own under it, when there is something to say. The first one is chosen.
    buttons: &'a [&'a str],
    icon: PCWSTR,
    flags: TASKDIALOG_FLAGS,
    hears: Option<(Hears, isize)>,
}

/// Which button was pressed. None when it was closed.
fn show(dialog: &Dialog) -> Option<usize> {
    let [name, head, text] = [sidegrid_build::THIS.name, dialog.head, dialog.text].map(wide);
    let words: Vec<Vec<u16>> = dialog.buttons.iter().map(|text| wide(text)).collect();
    let numbered = (FIRST..).zip(&words);
    let buttons: Vec<TASKDIALOG_BUTTON> = numbered
        .map(|(id, text)| TASKDIALOG_BUTTON {
            nButtonID: id,
            pszButtonText: text.as_ptr(),
        })
        .collect();
    let mut config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: dialog.flags,
        pszWindowTitle: name.as_ptr(),
        Anonymous1: TASKDIALOGCONFIG_0 {
            pszMainIcon: dialog.icon,
        },
        pszMainInstruction: head.as_ptr(),
        pszContent: text.as_ptr(),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        ..TASKDIALOGCONFIG::default()
    };
    if let Some((hears, data)) = dialog.hears {
        config.pfCallback = Some(hears);
        config.lpCallbackData = data;
    }
    let mut pressed = 0;
    // SAFETY: every text ends with a zero, and they, the buttons and what the callback gets outlive the call. The function is looked for
    // by its name, as a program without the app's manifest doesn't have it (the tests), and has the type Windows' headers give it.
    let shown = unsafe {
        let library = LoadLibraryW(wide("comctl32.dll").as_ptr());
        match GetProcAddress(library, c"TaskDialogIndirect".as_ptr().cast()) {
            Some(found) => {
                let task: Show = std::mem::transmute::<_, Show>(found);
                task(&raw const config, &raw mut pressed, null_mut(), null_mut()) == S_OK
            }
            None => false,
        }
    };
    if !shown {
        // SAFETY: the texts end with a zero and outlive the call.
        unsafe { MessageBoxW(null_mut(), text.as_ptr(), name.as_ptr(), MB_ICONWARNING) };
    }
    usize::try_from(pressed - FIRST)
        .ok()
        .filter(|at| *at < dialog.buttons.len())
}

/// How far it is, and whether the user wants it to end.
#[derive(Default)]
pub struct Shown {
    percent: AtomicU32,
    ends: AtomicBool,
    is_done: AtomicBool,
}

impl Shown {
    pub fn is_at(&self, percent: u64) {
        let percent = u32::try_from(percent.min(100)).unwrap_or(100);
        self.percent.store(percent, Ordering::Relaxed);
    }

    pub fn is_ended(&self) -> bool {
        self.ends.load(Ordering::Relaxed)
    }
}

unsafe extern "system" fn hears(
    window: HWND,
    what: u32,
    _: WPARAM,
    _: LPARAM,
    shown: isize,
) -> HRESULT {
    // SAFETY: it is the one that `while_busy` holds until the dialog is gone.
    let shown = unsafe { &*(shown as *const c_void).cast::<Shown>() };
    let is_done = shown.is_done.load(Ordering::Acquire);
    match what.cast_signed() {
        TDN_TIMER => {
            let (message, to) = if is_done {
                (TDM_CLICK_BUTTON, FIRST as usize)
            } else {
                let percent = shown.percent.load(Ordering::Relaxed);
                (TDM_SET_PROGRESS_BAR_POS, percent as usize)
            };
            // SAFETY: the dialog that calls this is there.
            unsafe { SendMessageW(window, message.cast_unsigned(), to, 0) };
            S_OK
        }
        // It goes when the work has ended.
        TDN_BUTTON_CLICKED if !is_done => {
            shown.ends.store(true, Ordering::Relaxed);
            S_FALSE
        }
        _ => S_OK,
    }
}

/// Does the work, and shows how far it is when that takes a while.
pub fn while_busy<T: Send>(head: &str, text: &str, work: impl FnOnce(&Shown) -> T + Send) -> T {
    let shown = Shown::default();
    std::thread::scope(|threads| {
        let (says, done) = channel::<()>();
        let own = &shown;
        let worker = threads.spawn(move || {
            // Said however it ends.
            struct Done<'a>(&'a Shown, std::sync::mpsc::Sender<()>);
            impl Drop for Done<'_> {
                fn drop(&mut self) {
                    self.0.is_done.store(true, Ordering::Release);
                    let _ = self.1.send(());
                }
            }
            let _done = Done(own, says);
            work(own)
        });
        if done.recv_timeout(SOON).is_err() {
            show(&Dialog {
                head,
                text,
                buttons: &["Stop"],
                icon: TD_INFORMATION_ICON,
                flags: TDF_SHOW_PROGRESS_BAR | TDF_CALLBACK_TIMER,
                hears: Some((hears, (&raw const *own) as isize)),
            });
        }
        worker
            .join()
            .unwrap_or_else(|e| std::panic::resume_unwind(e))
    })
}

#[derive(Debug, PartialEq, Eq)]
pub enum Then {
    Again,
    Without,
    Close,
}

/// It didn't go, and nothing was changed. `was_open`: the preview was closed for it.
pub fn failed(why: &str, was_open: bool) -> Then {
    let name = sidegrid_build::PREVIEW.name;
    let again = if was_open {
        format!(" {name} was closed for this, and opens again unless you try again.")
    } else {
        String::new()
    };
    let text = format!("{why}\n\nNothing was changed: all of it is still in {name}.{again}");
    let pressed = show(&Dialog {
        head: "Couldn't import your screens",
        text: &text,
        buttons: &[
            "Try again",
            "Start without importing\nSidegrid will start empty and won't ask again. You can restore a Sidegrid Preview backup later.",
            "Close\nTry again next time Sidegrid opens.",
        ],
        icon: TD_WARNING_ICON,
        flags: TDF_USE_COMMAND_LINKS | TDF_ALLOW_DIALOG_CANCELLATION,
        hears: None,
    });
    match pressed {
        Some(0) => Then::Again,
        Some(1) => Then::Without,
        _ => Then::Close,
    }
}

/// Asks whether the app really is to close. Closed without an answer, it stays.
pub fn quits(text: &str) -> bool {
    let head = format!("Quit {}?", sidegrid_build::THIS.name);
    let pressed = show(&Dialog {
        head: &head,
        text,
        buttons: &["Cancel", "Quit anyway"],
        icon: TD_WARNING_ICON,
        flags: TDF_ALLOW_DIALOG_CANCELLATION,
        hears: None,
    });
    pressed == Some(1)
}
