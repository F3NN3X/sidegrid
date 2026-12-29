//! The window in which the user signs in to a site: a display's window never takes the keyboard. It is one of Windows' own with the engine of
//! the sites in it, so the cards are signed in too. Its top line says where it is, however the site looks. What may be done in it is as on a
//! card (`guard`), but that a site may open another window here: some sign in with an account of somebody else's in one. When the last of
//! them is closed, the sites on the cards are loaded anew.
#![allow(unsafe_code)]
// The calls of WebView2 and of Windows, on the thread of the windows.
use super::client::Client;
use super::guard::{self, More, Rules};
use super::view;
use sidegrid_server::log;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tauri::Url;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_FRAME_KIND, COREWEBVIEW2_FRAME_KIND_MAIN_FRAME,
    COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC, COREWEBVIEW2_PROCESS_FAILED_KIND,
    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED, ICoreWebView2, ICoreWebView2Controller,
    ICoreWebView2Deferral, ICoreWebView2Environment3, ICoreWebView2FrameInfo2,
    ICoreWebView2NewWindowRequestedEventArgs, ICoreWebView2NewWindowRequestedEventArgs3,
};
use webview2_com::{
    CreateCoreWebView2ControllerCompletedHandler, NewWindowRequestedEventHandler,
    ProcessFailedEventHandler, SourceChangedEventHandler, WindowCloseRequestedEventHandler,
    take_pwstr,
};
use windows::Win32::Foundation::{COLORREF, E_FAIL, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET,
    DeleteObject, FW_SEMIBOLD, GetDC, GetMonitorInfoW, GetTextExtentPoint32W, HBRUSH, HDC, HFONT,
    HGDIOBJ, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromWindow, OUT_DEFAULT_PRECIS, ReleaseDC,
    SelectObject, SetBkColor, SetTextColor,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowRect, IDC_ARROW,
    LoadCursorW, LoadIconW, MoveWindow, PostMessageW, RegisterClassW, SW_SHOWNORMAL,
    SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetForegroundWindow, SetWindowPos, SetWindowTextW,
    ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_CTLCOLORSTATIC, WM_DESTROY,
    WM_DPICHANGED, WM_MOVE, WM_SETFOCUS, WM_SETFONT, WM_SIZE, WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN,
    WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows_core::{HSTRING, Interface, PCWSTR, PWSTR, Result, w};

/// So many are open at a time. A site can ask for one after the other.
const MOST: usize = 4;
/// Its size, and how high its top line is, in px of a monitor at 100 %.
const SIZE: (i32, i32) = (520, 720);
const LINE: i32 = 32;
const USUAL_DPI: i32 = 96;
const CLASS: PCWSTR = w!("sidegrid-sign-in");
/// The app's own picture, as Tauri puts it into the program.
const ICON: usize = 32512;
/// As the studio: what the top line is drawn on, and its text. Windows has blue first.
const GROUND: COLORREF = COLORREF(0x0b_09_09);
const TEXT: COLORREF = COLORREF(0xf0_ed_ed);
/// Of a text control: in the middle, and `&` is only a letter.
const STYLE: u32 = 0x0200 | 0x0080;
/// Before the text of its top line, and after it, in px of a monitor at 100 %.
const SIDE: i32 = 12;

/// How many there are, for whoever isn't on the thread of the windows.
static MANY: AtomicUsize = AtomicUsize::new(0);

struct Window {
    /// The address that the user wanted to sign in to. A window that a site opened has that of the one it came from.
    of: String,
    /// What the site is told that it is on, as on the card that this is for.
    client: Client,
    /// The site that opened it, which can write into it for as long as it is empty. None did: it is empty text.
    opener: String,
    /// What its top line says.
    site: RefCell<String>,
    line: HWND,
    font: Cell<HFONT>,
    /// None until the engine has made it.
    view: RefCell<Option<(ICoreWebView2Controller, ICoreWebView2)>>,
}

thread_local! {
    static OPEN: RefCell<HashMap<isize, Rc<Window>>> = RefCell::default();
    static BRUSH: HBRUSH = unsafe { CreateSolidBrush(GROUND) };
}

/// The one with this handle, held by whoever asks: nothing of the map is borrowed while Windows is called.
fn found(window: HWND) -> Option<Rc<Window>> {
    OPEN.with(|open| open.try_borrow().ok()?.get(&(window.0 as isize)).cloned())
}

pub fn is_open() -> bool {
    OPEN.with(|open| open.try_borrow().is_ok_and(|open| !open.is_empty()))
}

pub fn is_any_open() -> bool {
    MANY.load(Ordering::Relaxed) > 0
}

pub fn is_full() -> bool {
    MANY.load(Ordering::Relaxed) >= MOST
}

/// Closes all of them.
pub fn end() {
    keep_only(&|_| false);
}

/// Closes those for an address that may not be any more.
pub fn keep_only(may: &dyn Fn(&str) -> bool) {
    let all: Vec<isize> = OPEN.with(|open| {
        let Ok(open) = open.try_borrow() else {
            return Vec::new();
        };
        let gone = open.iter().filter(|(_, one)| !may(&one.of));
        gone.map(|(window, _)| *window).collect()
    });
    for window in all {
        // SAFETY: it is ours, on its own thread. One that has gone meanwhile only gives an error.
        let _ = unsafe { DestroyWindow(HWND(window as _)) };
    }
}

/// What the site asked for that opened this one. Without an answer it would wait for ever.
struct Asked {
    args: ICoreWebView2NewWindowRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
}

impl Drop for Asked {
    fn drop(&mut self) {
        // SAFETY: both are the engine's, and ours until this.
        let _ = unsafe { self.deferral.Complete() };
    }
}

/// Opens one over the window that asks, at this address.
pub fn open(
    engine: &ICoreWebView2Environment3,
    parent: isize,
    (address, client): (&str, Client),
    rules: Rules,
) -> Result<()> {
    let rules = Rc::new(RefCell::new(Some(rules)));
    let begins = Begins::At(address.into());
    make(
        engine,
        HWND(parent as _),
        rules,
        (address, "", client),
        begins,
    )
}

enum Begins {
    At(HSTRING),
    /// The site that asked for it says what is in it.
    For(Asked),
}

fn make(
    engine: &ICoreWebView2Environment3,
    parent: HWND,
    rules: Rc<RefCell<Option<Rules>>>,
    (of, site, client): (&str, &str, Client),
    begins: Begins,
) -> Result<()> {
    if is_full() {
        return Err(E_FAIL.into());
    }
    let window = window(parent, (of, site, client))?;
    let own = engine.clone();
    let done =
        CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |how, controller| {
            let controller = how.and_then(|()| controller.ok_or_else(|| E_FAIL.into()));
            let filled =
                controller.and_then(|controller| fill(window, &controller, own, rules, begins));
            if let Err(e) = filled {
                log::say(&format!("a window to sign in stays empty: {e}"));
                close(window);
            }
            Ok(())
        }));
    // SAFETY: the engine and the window are alive, and it holds the handler itself.
    let asked = unsafe { engine.CreateCoreWebView2Controller(window, &done) };
    if asked.is_err() {
        // SAFETY: as above.
        let _ = unsafe { DestroyWindow(window) };
    }
    asked
}

fn fill(
    window: HWND,
    controller: &ICoreWebView2Controller,
    engine: ICoreWebView2Environment3,
    rules: Rc<RefCell<Option<Rules>>>,
    begins: Begins,
) -> Result<()> {
    // SAFETY: the engine is alive here, and in the calls below.
    let core = unsafe { controller.CoreWebView2()? };
    let Some(open) = found(window) else {
        // It was closed before the engine was ready.
        let gone = controller.clone();
        view::later(move || {
            // SAFETY: it is ours, and nobody has it after this.
            let _ = unsafe { gone.Close() };
        });
        return Ok(());
    };
    *open.view.borrow_mut() = Some((controller.clone(), core.clone()));
    let own = Rc::clone(&rules);
    let opens = NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut address = PWSTR::null();
        // SAFETY: the arguments are the engine's own, and stay for as long as we hold them.
        let (deferral, is_pressed) = unsafe {
            args.SetHandled(true)?;
            args.Uri(&mut address)?;
            let mut is_pressed = windows_core::BOOL::default();
            args.IsUserInitiated(&mut is_pressed)?;
            (args.GetDeferral()?, is_pressed.as_bool())
        };
        let address = take_pwstr(address);
        let asked = Asked { args, deferral };
        let may = address.is_empty()
            || address == guard::EMPTY
            || own
                .borrow()
                .as_ref()
                .is_some_and(|rules| rules.may_go(&address));
        // Turned down it is as in a browser that blocks such windows.
        if may
            && is_pressed
            && let Some(from) = found(window)
        {
            let Some(site) = opener(&asked.args, &from.site.borrow()) else {
                return Ok(());
            };
            let begins = Begins::For(asked);
            if let Err(e) = make(
                &engine,
                window,
                Rc::clone(&own),
                (&from.of, &site, from.client.clone()),
                begins,
            ) {
                log::say(&format!("a site gets no window to sign in: {e}"));
            }
        }
        Ok(())
    }));
    let goes = SourceChangedEventHandler::create(Box::new(move |core, _| {
        core.map_or(Ok(()), |core| says(window, &core))
    }));
    let closes = WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
        close(window);
        Ok(())
    }));
    let failed = ProcessFailedEventHandler::create(Box::new(move |_, args| {
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
        if let Some(args) = args {
            // SAFETY: the arguments are the engine's own, for the length of this call, and the number outlives it.
            unsafe { args.ProcessFailedKind(&mut kind)? };
        }
        // The engine makes the others anew by itself.
        if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
            || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
        {
            close(window);
        }
        Ok(())
    }));
    let (mut token, asked) = (0, core.clone());
    layout(window);
    // SAFETY: as above. It holds the handlers itself, copies the text, and the number outlives the calls.
    unsafe {
        core.add_SourceChanged(&goes, &mut token)?;
        core.add_WindowCloseRequested(&closes, &mut token)?;
        core.add_ProcessFailed(&failed, &mut token)?;
    }
    let own = controller.clone();
    let goes = move |how: Result<()>| {
        // SAFETY: as above.
        let went = how.and_then(|()| unsafe {
            match &begins {
                Begins::At(address) => core.Navigate(address)?,
                Begins::For(asked) => asked.args.SetNewWindow(&core)?,
            }
            own.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC)
        });
        if let Err(e) = went {
            log::say(&format!("a window to sign in stays empty: {e}"));
            close(window);
        }
    };
    guard::set(
        &asked,
        &rules,
        &Rc::default(),
        &open.client,
        Some(More { opens }),
        goes,
    )
}

/// Closes it in a moment: the engine is in the middle of telling something, and would hang if it were done here.
fn close(window: HWND) {
    // SAFETY: it is ours, and one that has gone only gives an error.
    let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
}

/// The top line says which site it is now: only that part of the address, as the rest can say anything.
fn says(window: HWND, core: &ICoreWebView2) -> Result<()> {
    let Some(open) = found(window) else {
        return Ok(());
    };
    let mut address = PWSTR::null();
    // SAFETY: the engine is alive, and the text is ours to give back.
    unsafe { core.Source(&mut address)? };
    *open.site.borrow_mut() = whose(&take_pwstr(address), &open.opener);
    write(window)
}

/// The site that opens a window: that of the frame which asks for it, as it can write into the window. None: nobody can tell, and there is
/// no window.
fn opener(args: &ICoreWebView2NewWindowRequestedEventArgs, page: &str) -> Option<String> {
    let mut kind = COREWEBVIEW2_FRAME_KIND::default();
    let mut address = PWSTR::null();
    // SAFETY: the arguments are the engine's own, the numbers outlive the calls, and the text is ours to give back.
    unsafe {
        let args = args
            .cast::<ICoreWebView2NewWindowRequestedEventArgs3>()
            .ok()?;
        let frame = args.OriginalSourceFrameInfo().ok()?;
        let more = frame.cast::<ICoreWebView2FrameInfo2>().ok()?;
        more.FrameKind(&mut kind).ok()?;
        frame.Source(&mut address).ok()?;
    }
    let address = take_pwstr(address);
    let is_page = kind == COREWEBVIEW2_FRAME_KIND_MAIN_FRAME;
    Some(if is_page {
        page.to_owned()
    } else {
        whose(&address, "")
    })
    .filter(|site| !site.is_empty())
}

/// Whose page this is. One without a site of its own, such as an empty one, is of the site that opened the window, whatever was there before.
fn whose(address: &str, opener: &str) -> String {
    let url = Url::parse(address).ok().filter(Url::has_host);
    url.map_or_else(
        || opener.to_owned(),
        |url| url.origin().ascii_serialization(),
    )
}

#[test]
fn an_empty_window_is_of_the_site_that_opened_it() {
    let evil = "https://evil.example";
    assert_eq!(
        whose("https://login.example/a?b", evil),
        "https://login.example"
    );
    for empty in ["about:blank", "", "about:srcdoc", "data:text/html,x"] {
        assert_eq!(whose(empty, evil), evil, "{empty}");
    }
}

/// Writes it as wide as there is room.
fn write(window: HWND) -> Result<()> {
    let Some(open) = found(window) else {
        return Ok(());
    };
    let mut room = RECT::default();
    // SAFETY: the line and its font are ours. What is drawn on is given back, as it was before.
    unsafe {
        GetClientRect(open.line, &mut room)?;
        let on = GetDC(Some(open.line));
        let before = SelectObject(on, HGDIOBJ::from(open.font.get()));
        let wide = |text: &str| {
            let text: Vec<u16> = text.encode_utf16().collect();
            let mut size = windows::Win32::Foundation::SIZE::default();
            let _ = GetTextExtentPoint32W(on, &text, &mut size);
            size.cx
        };
        let line = fitted(&open.site.borrow(), room.right, &wide);
        SelectObject(on, before);
        ReleaseDC(Some(open.line), on);
        SetWindowTextW(open.line, &HSTRING::from(line))
    }
}

/// Its end, where it says whose site it is: the start of a name can say anything.
fn fitted(site: &str, room: i32, wide: &dyn Fn(&str) -> i32) -> String {
    if wide(site) <= room {
        return site.to_owned();
    }
    let ends = site.char_indices().skip(1);
    let mut ends = ends.map(|(at, _)| format!("…{}", &site[at..]));
    ends.find(|end| wide(end) <= room).unwrap_or_default()
}

#[test]
fn a_long_address_shows_whose_it_is() {
    let wide = |text: &str| text.chars().count() as i32;
    let long = format!(
        "https://accounts.example.com.{}.evil.example:8443",
        "a".repeat(60)
    );
    assert_eq!(fitted(&long, 21, &wide), "…aa.evil.example:8443");
    assert_eq!(
        fitted("https://example.com", 19, &wide),
        "https://example.com"
    );
}

fn scaled(size: i32, dpi: i32) -> i32 {
    size * dpi / USUAL_DPI
}

/// In the middle of the window that asks, and wholly on its monitor.
fn place(parent: HWND, dpi: i32) -> RECT {
    let (mut on, mut all) = (RECT::default(), MONITORINFO::default());
    all.cbSize = size_of::<MONITORINFO>() as u32;
    // SAFETY: it only reads, into what is ours.
    let is_known = unsafe {
        let _ = GetWindowRect(parent, &mut on);
        GetMonitorInfoW(MonitorFromWindow(parent, MONITOR_DEFAULTTONULL), &mut all).as_bool()
    };
    let (mut wide, mut high) = (scaled(SIZE.0, dpi), scaled(SIZE.1, dpi));
    let mut left = i32::midpoint(on.left, on.right) - wide / 2;
    let mut top = i32::midpoint(on.top, on.bottom) - high / 2;
    if is_known {
        let room = all.rcWork;
        (wide, high) = (
            wide.min(room.right - room.left),
            high.min(room.bottom - room.top),
        );
        left = left.clamp(room.left, room.right - wide);
        top = top.clamp(room.top, room.bottom - high);
    }
    RECT {
        left,
        top,
        right: left + wide,
        bottom: top + high,
    }
}

fn window(parent: HWND, (of, site, client): (&str, &str, Client)) -> Result<HWND> {
    // SAFETY: all that is made here is ours, on the thread of the windows, and the texts are there for as long as the program.
    unsafe {
        let own = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(hears),
            hInstance: own.into(),
            hIcon: LoadIconW(Some(own.into()), PCWSTR(ICON as _)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: BRUSH.with(|brush| *brush),
            lpszClassName: CLASS,
            ..Default::default()
        };
        // The second time it is there already.
        RegisterClassW(&class);
        let dpi = GetDpiForWindow(parent).max(USUAL_DPI as u32) as i32;
        let at = place(parent, dpi);
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS,
            w!("Sign in"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            at.left,
            at.top,
            at.right - at.left,
            at.bottom - at.top,
            None,
            None,
            Some(own.into()),
            None,
        )?;
        let is_dark = windows_core::BOOL::from(true);
        let size = size_of_val(&is_dark) as u32;
        let dark = DWMWA_USE_IMMERSIVE_DARK_MODE;
        let _ = DwmSetWindowAttribute(window, dark, (&raw const is_dark).cast(), size);
        let line = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            None,
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(STYLE),
            0,
            0,
            0,
            0,
            Some(window),
            None,
            Some(own.into()),
            None,
        );
        let line = line.inspect_err(|_| _ = DestroyWindow(window))?;
        let open = Rc::new(Window {
            of: of.to_owned(),
            client,
            opener: site.to_owned(),
            site: RefCell::new(site.to_owned()),
            line,
            font: Cell::default(),
            view: RefCell::default(),
        });
        OPEN.with(|all| all.borrow_mut().insert(window.0 as isize, open));
        MANY.fetch_add(1, Ordering::Relaxed);
        dressed(window);
        layout(window);
        let _ = ShowWindow(window, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(window);
        Ok(window)
    }
}

/// The font of its top line, as large as the monitor has it.
fn dressed(window: HWND) {
    let Some(open) = found(window) else {
        return;
    };
    // SAFETY: the line is ours. The font before is let go once it has another.
    unsafe {
        let high = -scaled(14, GetDpiForWindow(window) as i32);
        let font = CreateFontW(
            high,
            0,
            0,
            0,
            FW_SEMIBOLD.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Segoe UI"),
        );
        SendMessageW(
            open.line,
            WM_SETFONT,
            Some(WPARAM(font.0 as usize)),
            Some(LPARAM(1)),
        );
        let before = open.font.replace(font);
        let _ = DeleteObject(HGDIOBJ::from(before));
    }
}

/// The top line, and the site in the rest.
fn layout(window: HWND) {
    let Some(open) = found(window) else {
        return;
    };
    let mut all = RECT::default();
    // SAFETY: all of it is ours and alive.
    unsafe {
        let dpi = GetDpiForWindow(window) as i32;
        let (line, side) = (scaled(LINE, dpi), scaled(SIDE, dpi));
        if GetClientRect(window, &mut all).is_err() {
            return;
        }
        let _ = MoveWindow(
            open.line,
            side,
            0,
            (all.right - 2 * side).max(0),
            line,
            true,
        );
        let _ = write(window);
        all.top = line.min(all.bottom);
        if let Some((controller, _)) = open.view.borrow().as_ref() {
            let _ = controller.SetBounds(all);
        }
    }
}

/// What Windows tells one of them.
unsafe extern "system" fn hears(window: HWND, what: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let does = |run: &dyn Fn(&ICoreWebView2Controller) -> Result<()>| {
        let open = found(window);
        let view = open.as_ref().and_then(|open| {
            let view = open.view.try_borrow().ok()?;
            view.as_ref().map(|(controller, _)| controller.clone())
        });
        view.inspect(|controller| _ = run(controller));
    };
    match what {
        WM_SIZE => layout(window),
        // SAFETY: the engine is alive as long as the window has it.
        WM_MOVE => does(&|view| unsafe { view.NotifyParentWindowPositionChanged() }),
        WM_SETFOCUS => {
            let why = COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC;
            // SAFETY: as above.
            does(&|view| unsafe { view.MoveFocus(why) });
        }
        WM_DPICHANGED => {
            // SAFETY: with this Windows gives where it should be now, for the length of the call.
            unsafe {
                let to = *(l.0 as *const RECT);
                let (wide, high) = (to.right - to.left, to.bottom - to.top);
                let how = SWP_NOZORDER | SWP_NOACTIVATE;
                let _ = SetWindowPos(window, None, to.left, to.top, wide, high, how);
            }
            dressed(window);
            layout(window);
        }
        WM_CTLCOLORSTATIC => {
            let on = HDC(w.0 as _);
            // SAFETY: it is what the line is drawn on, for the length of the call.
            unsafe {
                SetTextColor(on, TEXT);
                SetBkColor(on, GROUND);
            }
            return LRESULT(BRUSH.with(|brush| brush.0 as isize));
        }
        WM_DESTROY => closed(window),
        // SAFETY: Windows' own way for the rest, with what it gave.
        _ => return unsafe { DefWindowProcW(window, what, w, l) },
    }
    LRESULT(0)
}

fn closed(window: HWND) {
    let gone = OPEN.with(|open| open.try_borrow_mut().ok()?.remove(&(window.0 as isize)));
    let Some(gone) = gone else { return };
    MANY.fetch_sub(1, Ordering::Relaxed);
    if let Some((controller, _)) = gone.view.take() {
        // SAFETY: it is ours, and nobody has it after this.
        let _ = unsafe { controller.Close() };
    }
    // SAFETY: the line goes with its window, and nobody else has the font.
    let _ = unsafe { DeleteObject(HGDIOBJ::from(gone.font.get())) };
    if !is_open() {
        view::again();
    }
}
