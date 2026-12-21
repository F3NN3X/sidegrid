//! Opens a service's own sign-in page in the user's browser: there they see whose page it is, and are often signed in already. Nothing
//! else is opened, whatever the studio asks for.
#![allow(unsafe_code)]
use tauri::Url;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Where one signs in to Google, Steam and Twitch: the host and the page. Another page there could do something else.
const PAGES: [(&str, &str); 4] = [
    ("accounts.google.com", "/o/oauth2/v2/auth"),
    ("steamcommunity.com", "/openid/login"),
    ("twitch.tv", "/activate"),
    ("www.twitch.tv", "/activate"),
];

fn is_sign_in(url: &Url) -> bool {
    url.scheme() == "https"
        && url
            .host_str()
            .is_some_and(|host| PAGES.contains(&(host, url.path())))
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

/// Opens it when it is one of those pages. It doesn't wait for the browser.
pub fn open(url: &Url) {
    if !is_sign_in(url) {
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
fn only_a_sign_in_page_is_opened() {
    let is = |url: &str| is_sign_in(&Url::parse(url).expect("an address"));
    assert!(is("https://accounts.google.com/o/oauth2/v2/auth?state=a"));
    assert!(is(
        "https://www.twitch.tv/activate?device-code=A&public=true"
    ));
    assert!(is("https://steamcommunity.com/openid/login?openid.mode=a"));
    for other in [
        "https://accounts.google.com/Logout",
        "https://www.twitch.tv/activate/../logout",
        "https://steamcommunity.com/openid/login/x",
        "https://twitch.tv:8443/activate",
        "http://www.twitch.tv/activate",
        "https://www.twitch.tv.evil.example/activate",
        "https://www.twitch.tv@evil.example/activate",
        "https://me@www.twitch.tv/activate",
        "file:///C:/Windows/System32/calc.exe",
    ] {
        assert!(!is(other), "{other}");
    }
}
