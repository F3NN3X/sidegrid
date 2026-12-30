//! The few things that are read from the registry.
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
};
use windows::core::{PCWSTR, w};

/// A number of the user's own settings.
pub fn number(folder: PCWSTR, name: PCWSTR) -> Option<u32> {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: only a DWORD is taken, which is what `value` has room for, and `size` says so. Both names end with a zero.
    let done = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            folder,
            name,
            RRF_RT_REG_DWORD,
            None,
            Some(std::ptr::from_mut(&mut value).cast()),
            Some(&mut size),
        )
    };
    done.is_ok().then_some(value)
}

/// Where the Stream Deck app says that it listens, while it runs.
pub fn stream_deck_port() -> Option<u16> {
    let port = number(
        w!(r"Software\Elgato Systems GmbH\StreamDeck"),
        w!("vsd2_current_port"),
    )?;
    u16::try_from(port).ok().filter(|port| *port != 0)
}

/// Where Steam is, as it wrote it down itself.
pub fn steam_folder() -> Option<String> {
    let mut path = [0u16; 1024];
    let mut size = size_of_val(&path) as u32;
    // SAFETY: only a text is taken, `size` says how many bytes `path` has room for, and one that is longer isn't written.
    let done = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Valve\Steam"),
            w!("SteamPath"),
            RRF_RT_REG_SZ,
            None,
            Some(path.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    let end = path.iter().position(|c| *c == 0)?;
    (done.is_ok() && end > 0).then(|| String::from_utf16_lossy(&path[..end]))
}
