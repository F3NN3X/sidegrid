//! The one number that is read from the registry.
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::core::w;

/// Where the Stream Deck app says that it listens, while it runs.
pub fn stream_deck_port() -> Option<u16> {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: only a DWORD is taken, which is what `value` has room for, and `size` says so.
    let done = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Elgato Systems GmbH\StreamDeck"),
            w!("vsd2_current_port"),
            RRF_RT_REG_DWORD,
            None,
            Some(std::ptr::from_mut(&mut value).cast()),
            Some(&mut size),
        )
    };
    done.is_ok()
        .then_some(value)
        .and_then(|port| u16::try_from(port).ok())
        .filter(|port| *port != 0)
}
