//! Opens a link of the studio in the user's browser: there they see whose page it is, and are often signed in already.
#![allow(unsafe_code)]
use tauri::Url;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Only a page of the web. Windows opens anything else it is given too, a program as well.
fn is_web(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.username().is_empty()
        && url.password().is_none()
}

/// Opens it when it is a page. It doesn't wait for the browser.
pub fn open(url: &Url) {
    if !is_web(url) {
        return;
    }
    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
    let (verb, page) = (wide("open"), wide(url.as_str()));
    std::thread::spawn(move || {
        let none = std::ptr::null();
        // SAFETY: both texts end with a zero and live until the call is back; the others may be null.
        let done = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                page.as_ptr(),
                none,
                none,
                SW_SHOWNORMAL,
            )
        };
        // Not which page: its address holds what the sign-in is known by.
        if done as usize <= 32 {
            sidegrid_server::log::say("the browser can't be opened");
        }
    });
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
