//! Whether this PC has internet, as Windows sees it.
use windows::Win32::Foundation::{NO_ERROR, WIN32_ERROR};
use windows::Win32::Networking::WinSock::{
    NL_NETWORK_CONNECTIVITY_HINT, NetworkConnectivityLevelHintConstrainedInternetAccess,
    NetworkConnectivityLevelHintLocalAccess, NetworkConnectivityLevelHintNone,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::core::{s, w};

/// Only when Windows is sure that there is none, or none before a sign-in at the network. False when it can't say.
pub fn is_away() -> bool {
    type Ask = unsafe extern "system" fn(*mut NL_NETWORK_CONNECTIVITY_HINT) -> WIN32_ERROR;
    let mut hint = NL_NETWORK_CONNECTIVITY_HINT::default();
    // SAFETY: the library is loaded with the program and stays, the type is the one Windows documents, and `hint` outlives the call.
    // It is looked up because Windows has it only since 10 version 2004, and the program would not start without it.
    let said = unsafe {
        let library = GetModuleHandleW(w!("iphlpapi.dll")).ok();
        let ask =
            library.and_then(|library| GetProcAddress(library, s!("GetNetworkConnectivityHint")));
        ask.map(|ask| {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, Ask>(ask)(&raw mut hint)
        })
    };
    said == Some(NO_ERROR)
        && [
            NetworkConnectivityLevelHintNone,
            NetworkConnectivityLevelHintLocalAccess,
            NetworkConnectivityLevelHintConstrainedInternetAccess,
        ]
        .contains(&hint.ConnectivityLevel)
}
