//! One value of this user's in the registry, with the kind it has there.
#![allow(unsafe_code)]
use std::io;
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_EXPAND_SZ, REG_SZ, RRF_NOEXPAND, RRF_RT_REG_BINARY,
    RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};

/// Text, and whether Windows puts in what stands between two `%`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Text {
    /// As Windows has it: a name in it can be no right text.
    pub units: Vec<u16>,
    pub expands: bool,
}

impl Text {
    pub fn plain(text: &str) -> Self {
        Self {
            units: text.encode_utf16().collect(),
            expands: false,
        }
    }
}

pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn checked(code: u32) -> io::Result<()> {
    if code == ERROR_SUCCESS {
        return Ok(());
    }
    Err(io::Error::from_raw_os_error(code.cast_signed()))
}

/// None when there is no such value. Anything that isn't text can't be read, and is an error.
pub fn read(key: &str, name: &str) -> io::Result<Option<Text>> {
    let (key, name) = (wide(key), wide(name));
    let mut units = vec![0u16; 4096];
    loop {
        let mut kind = 0;
        let mut bytes = u32::try_from(units.len() * 2).map_err(io::Error::other)?;
        // SAFETY: the texts end with a zero, and `bytes` is how much `units` holds.
        let code = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND,
                &raw mut kind,
                units.as_mut_ptr().cast(),
                &raw mut bytes,
            )
        };
        match code {
            ERROR_FILE_NOT_FOUND => return Ok(None),
            // It can have grown since it said how long it is.
            ERROR_MORE_DATA => units.resize((bytes as usize / 2).max(units.len()) * 2, 0),
            code => {
                checked(code)?;
                units.truncate(bytes as usize / 2);
                while units.last() == Some(&0) {
                    units.pop();
                }
                let expands = kind == REG_EXPAND_SZ;
                return Ok(Some(Text { units, expands }));
            }
        }
    }
}

/// The bytes of a small value that is no text, such as one that Windows keeps for itself. None when there is no such value.
pub fn read_bytes(key: &str, name: &str) -> io::Result<Option<Vec<u8>>> {
    let (key, name) = (wide(key), wide(name));
    let mut bytes = vec![0u8; 256];
    let mut length = u32::try_from(bytes.len()).map_err(io::Error::other)?;
    // SAFETY: the texts end with a zero, and `length` is how much `bytes` holds.
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_BINARY,
            std::ptr::null_mut(),
            bytes.as_mut_ptr().cast(),
            &raw mut length,
        )
    };
    if code == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    checked(code)?;
    bytes.truncate(length as usize);
    Ok(Some(bytes))
}

/// None takes it out.
pub fn write(key: &str, name: &str, text: Option<&Text>) -> io::Result<()> {
    let (key, name) = (wide(key), wide(name));
    let Some(text) = text else {
        // SAFETY: the texts end with a zero.
        return checked(unsafe {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr())
        });
    };
    let units: Vec<u16> = text.units.iter().copied().chain([0]).collect();
    let bytes = u32::try_from(units.len() * 2).map_err(io::Error::other)?;
    let kind = if text.expands { REG_EXPAND_SZ } else { REG_SZ };
    // SAFETY: the texts end with a zero, and `bytes` is how long the last one is.
    checked(unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            kind,
            units.as_ptr().cast(),
            bytes,
        )
    })
}
