//! Opens a link of the studio in the user's browser: there they see whose page it is, and are often signed in already. And the folder of
//! a widget.
#![allow(unsafe_code)]
use crate::server::Keeper;
use sidegrid_server::store::{Doc, Kind};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use tauri::{State, Url};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Only a page of the web. Windows opens anything else it is given too, a program as well.
fn is_web(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.username().is_empty()
        && url.password().is_none()
}

/// Has Windows show something. It doesn't wait for that. `what` it is stands in the log when it can't: its address isn't for that.
fn show(verb: &str, target: &OsStr, what: &'static str) {
    let wide = |text: &OsStr| -> Vec<u16> { text.encode_wide().chain([0]).collect() };
    let (verb, target) = (wide(verb.as_ref()), wide(target));
    std::thread::spawn(move || {
        let none = std::ptr::null();
        // SAFETY: both texts end with a zero and live until the call is back; the others may be null.
        let done = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                target.as_ptr(),
                none,
                none,
                SW_SHOWNORMAL,
            )
        };
        if done as usize <= 32 {
            sidegrid_server::log::say(&format!("{what} can't be opened"));
        }
    });
}

/// Opens it when it is a page.
pub fn open(url: &Url) {
    if is_web(url) {
        show("open", url.as_str().as_ref(), "the browser");
    }
}

/// Shows Windows' own list of the programs that start with it. Which page of Windows it is, no page of ours can say.
#[tauri::command]
pub fn open_startup_apps() {
    show(
        "open",
        "ms-settings:startupapps".as_ref(),
        "the settings of Windows",
    );
}

/// Shows the folder of one of the user's own widgets. A page only says which: no path, and nothing that Windows would start.
#[tauri::command]
pub fn open_widget(keeper: State<'_, Keeper>, id: &str) {
    let Ok(widget) = Doc::new(Kind::Widgets, Some(id)) else {
        return;
    };
    let whole = std::path::absolute(widget.whole(keeper.root()));
    if let Some(folder) = whole.ok().filter(|folder| folder.is_dir()) {
        show("explore", folder.as_os_str(), "the folder of a widget");
    }
}

/// Shows the folder with the logs, or the one with everything. A page only says which of the two.
#[tauri::command]
pub fn open_folder(keeper: State<'_, Keeper>, which: &str) {
    let folder = match which {
        "logs" => keeper.root().join("logs"),
        "data" => keeper.root().to_path_buf(),
        _ => return,
    };
    if let Some(folder) = std::path::absolute(folder).ok().filter(|f| f.is_dir()) {
        show("explore", folder.as_os_str(), "a folder of Sidegrid");
    }
}

#[test]
fn only_a_page_of_the_web_is_opened() {
    let is = |url: &str| is_web(&Url::parse(url).expect("an address"));
    assert!(is(
        "https://www.twitch.tv/activate?device-code=A&public=true"
    ));
    assert!(is("http://192.168.1.20:8123/"));
    for other in [
        "https://www.twitch.tv@evil.example/activate",
        "file:///C:/Windows/System32/calc.exe",
        "ms-settings:startupapps",
        "javascript:alert(1)",
    ] {
        assert!(!is(other), "{other}");
    }
}
