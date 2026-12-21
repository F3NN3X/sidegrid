//! Sealing with Windows (DPAPI), for this user on this PC: another user, or somebody with only the file, can't open it. Every program
//! this user runs can: what it was sealed for has to be named, but that is no secret. So it keeps a key from being read out of a copy or
//! sent to another address by us, and not from a bad program on this PC.
#![allow(unsafe_code)]
use std::io;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};

/// Bytes as Windows takes them. It only reads them, and only while they are borrowed.
fn blob(bytes: &[u8]) -> io::Result<CRYPT_INTEGER_BLOB> {
    let length = u32::try_from(bytes.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
    Ok(CRYPT_INTEGER_BLOB {
        cbData: length,
        pbData: bytes.as_ptr().cast_mut(),
    })
}

const fn nothing() -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    }
}

/// Copies what Windows made, wipes it and lets it go.
///
/// # Safety
/// `out` is what one of the two calls gave when it succeeded, and nobody uses it after this.
unsafe fn taken(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    if out.pbData.is_null() {
        return Vec::new();
    }
    // SAFETY: Windows made the block with this length, and nothing else points to it. It is freed once, the way the calls say.
    unsafe {
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        out.pbData.write_bytes(0, out.cbData as usize);
        LocalFree(out.pbData.cast());
        bytes
    }
}

pub fn seal(bytes: &[u8], is_for: &[u8]) -> io::Result<Vec<u8>> {
    let (from, is_for, mut out) = (blob(bytes)?, blob(is_for)?, nothing());
    // SAFETY: the two blobs point into slices that outlive the call, and `out` is taken only when it succeeded.
    unsafe {
        let how = CRYPTPROTECT_UI_FORBIDDEN;
        if CryptProtectData(&from, null(), &is_for, null(), null(), how, &mut out) == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(taken(out))
    }
}

pub fn open(bytes: &[u8], is_for: &[u8]) -> io::Result<Vec<u8>> {
    let (from, is_for, mut out) = (blob(bytes)?, blob(is_for)?, nothing());
    // SAFETY: the two blobs point into slices that outlive the call, and `out` is taken only when it succeeded.
    unsafe {
        let how = CRYPTPROTECT_UI_FORBIDDEN;
        if CryptUnprotectData(&from, null_mut(), &is_for, null(), null(), how, &mut out) == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(taken(out))
    }
}
