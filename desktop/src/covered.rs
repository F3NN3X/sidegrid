//! Whether other windows lie over all of a window. WebView2 doesn't look at that itself. Windows doesn't say it either, so it is counted
//! from the windows above. Whatever isn't sure counts as seen.
#![allow(unsafe_code)]
// Each call is given a window that may be gone by then, and says no for it. What is written to outlives its call.
use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWINDOWATTRIBUTE, DwmGetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{GetWindowRgnBox, RGN_ERROR};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetLayeredWindowAttributes, GetWindowLongPtrW, IsIconic,
    IsWindowVisible, IsZoomed, LWA_ALPHA, LWA_COLORKEY, WS_EX_LAYERED, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

/// Left, top, right and bottom.
type Part = [i32; 4];

/// More than the round corners of a window take, at the largest scale. What is behind them is seen.
const CORNER: i32 = 32;

fn told<T: Default>(window: HWND, what: DWMWINDOWATTRIBUTE) -> Option<T> {
    let mut value = T::default();
    // SAFETY: see above, and the size is that of the value.
    let done = unsafe {
        let to = (&raw mut value).cast();
        DwmGetWindowAttribute(window, what as u32, to, size_of::<T>() as u32)
    };
    (done >= 0).then_some(value)
}

/// Where it is seen to be, without its shadow.
fn place(window: HWND) -> Option<Part> {
    let at: RECT = told(window, DWMWA_EXTENDED_FRAME_BOUNDS)?;
    let at = [at.left, at.top, at.right, at.bottom];
    (at[0] < at[2] && at[1] < at[3]).then_some(at)
}

/// Whether nothing is seen through it: for sure, as far as Windows tells.
fn is_solid(window: HWND) -> bool {
    // SAFETY: see above.
    unsafe {
        if IsWindowVisible(window) == 0 || IsIconic(window) != 0 {
            return false;
        }
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
        // Those that let clicks through, small helpers, and those that draw without a surface of their own can all be glass.
        if style & (WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP) != 0 {
            return false;
        }
        if style & WS_EX_LAYERED != 0 {
            let (mut key, mut alpha, mut how) = (0, 0, 0);
            let is_known = GetLayeredWindowAttributes(window, &mut key, &mut alpha, &mut how) != 0;
            if !is_known || how & LWA_COLORKEY != 0 || how & LWA_ALPHA == 0 || alpha < 255 {
                return false;
            }
        }
        // One with a shape of its own can have holes.
        if GetWindowRgnBox(window, &mut RECT::default()) != RGN_ERROR {
            return false;
        }
    }
    // On another virtual desktop, or a sleeping app of the Store.
    told::<u32>(window, DWMWA_CLOAKED) == Some(0)
}

/// What is left of this part beside the other one.
fn beside(part: Part, over: Part) -> impl Iterator<Item = Part> {
    let [l, t, r, b] = part;
    let [ol, ot, or, ob] = over;
    let (top, bottom) = (ot.clamp(t, b), ob.clamp(t, b));
    let all = if ol >= r || or <= l || ot >= b || ob <= t {
        [part, [0; 4], [0; 4], [0; 4]]
    } else {
        [
            [l, t, r, top],
            [l, bottom, r, b],
            [l, top, ol, bottom],
            [or, top, r, bottom],
        ]
    };
    all.into_iter().filter(|[l, t, r, b]| l < r && t < b)
}

fn without(left: Vec<Part>, over: Part) -> Vec<Part> {
    left.into_iter()
        .flat_map(|part| beside(part, over))
        .collect()
}

/// Takes a window away from what is left. Its corners can be round, unless it fills a monitor.
fn take(left: Vec<Part>, [l, t, r, b]: Part, is_square: bool) -> Vec<Part> {
    if is_square {
        return without(left, [l, t, r, b]);
    }
    let left = without(left, [l + CORNER, t, r - CORNER, b]);
    without(left, [l, t + CORNER, r, b - CORNER])
}

struct Look {
    own: HWND,
    left: Vec<Part>,
    is_found: bool,
}

unsafe extern "system" fn next(window: HWND, look: LPARAM) -> i32 {
    // SAFETY: it is the look of `is_covered`, which waits for this and touches it only afterwards.
    let look = unsafe { &mut *(look as *mut Look) };
    look.is_found = window == look.own;
    if look.is_found {
        return 0;
    }
    if is_solid(window)
        && let Some(at) = place(window)
    {
        // SAFETY: see above.
        let is_square = unsafe { IsZoomed(window) } != 0;
        look.left = take(std::mem::take(&mut look.left), at, is_square);
    }
    i32::from(!look.left.is_empty())
}

/// Whether nothing of it is seen, because of the windows that lie over it.
pub fn is_covered(window: HWND) -> bool {
    let Some(own) = place(window) else {
        return false;
    };
    let mut look = Look {
        own: window,
        left: vec![own],
        is_found: false,
    };
    // SAFETY: Windows names them from the top down, all before this returns.
    unsafe { EnumWindows(Some(next), (&raw mut look) as LPARAM) };
    !look.is_found && look.left.is_empty()
}

#[test]
fn a_window_is_covered_only_when_nothing_of_it_is_left() {
    let own = [100, 100, 1100, 900];
    let after = |all: &[(Part, bool)]| {
        let left = all.iter().fold(vec![own], |left, (at, is_square)| {
            take(left, *at, *is_square)
        });
        left.is_empty()
    };
    assert!(after(&[([0, 0, 1920, 1080], true)]));
    assert!(
        after(&[([0, 0, 1920, 1080], false)]),
        "the corners are elsewhere"
    );
    assert!(!after(&[(own, false)]), "seen at the corners");
    assert!(!after(&[([0, 0, 1099, 1080], true)]), "one pixel is enough");
    let halves = [([0, 0, 600, 1080], true), ([600, 0, 1920, 1080], true)];
    assert!(after(&halves));
    assert!(!after(&halves[..1]));
    assert!(!after(&[]));
}
