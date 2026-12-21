//! Who may do what, on Windows: the rules on what the helper is made of.
#![allow(unsafe_code)]
// Every call is made on something made here or handed in open, every result is checked, and what the system allocates is
// copied or freed on every way out.

use super::windows::{own, wide};
use std::io;
use std::mem::size_of;
use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::{from_ref, null, null_mut};
use windows_sys::Win32::Foundation::{HANDLE, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    SE_OBJECT_TYPE, SetNamedSecurityInfoW,
};
use windows_sys::Win32::Security::{
    ACL, DACL_SECURITY_INFORMATION, GetLengthSid, GetSecurityDescriptorDacl, GetTokenInformation,
    PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES,
    SetTokenInformation, TOKEN_ACCESS_MASK, TOKEN_ADJUST_DEFAULT, TOKEN_DEFAULT_DACL, TOKEN_QUERY,
    TOKEN_USER, TokenDefaultDacl, TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::CreateDirectoryW;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// A SID, copied out of what the system made. In whole words, because a SID has to start on one.
pub struct Sid(Vec<u32>);

impl Sid {
    /// # Safety
    /// `sid` points at a valid SID.
    pub unsafe fn copy(sid: PSID) -> Self {
        // SAFETY: the caller's promise; a valid SID is as long as it says, and `words` has room for that.
        unsafe {
            let length = GetLengthSid(sid) as usize;
            let mut words = vec![0u32; length.div_ceil(4)];
            std::ptr::copy_nonoverlapping(
                sid.cast::<u8>(),
                words.as_mut_ptr().cast::<u8>(),
                length,
            );
            Self(words)
        }
    }

    pub fn as_ptr(&self) -> PSID {
        self.0.as_ptr().cast_mut().cast()
    }

    pub fn text(&self) -> io::Result<String> {
        let mut text = null_mut();
        // SAFETY: the SID is valid; what the call makes ends in a nul, is read to there, and is freed once.
        unsafe {
            if ConvertSidToStringSidW(self.as_ptr(), &mut text) == 0 {
                return Err(io::Error::last_os_error());
            }
            let copy = read_wide(text);
            LocalFree(text.cast());
            Ok(copy)
        }
    }
}

/// # Safety
/// `text` points at text that ends in a nul.
pub unsafe fn read_wide(text: *const u16) -> String {
    let mut length = 0;
    // SAFETY: the caller's promise: every letter up to the nul can be read.
    unsafe {
        while *text.add(length) != 0 {
            length += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(text, length))
    }
}

/// A security descriptor that is only a list of who may do what.
pub struct Rules(PSECURITY_DESCRIPTOR);

impl Rules {
    pub fn of(text: &str) -> io::Result<Self> {
        let text = wide(text);
        let mut made = null_mut();
        // SAFETY: the text ends in a nul and outlives the call; what the call makes is freed in Drop.
        let done = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                SDDL_REVISION_1,
                &mut made,
                null_mut(),
            )
        };
        if done == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(made))
    }

    /// Everything for this user and the system, and nothing for anyone else. A helper runs as this user too, but whatever it
    /// opens has to be open to its AppContainer as well, and that is not here.
    pub fn only_the_user() -> io::Result<Self> {
        let user = user()?.text()?;
        Self::of(&format!("D:P(A;;GA;;;SY)(A;;GA;;;{user})"))
    }

    /// The attributes that put these rules on what is made with them. They must not outlive the rules.
    pub fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0,
            bInheritHandle: 0,
        }
    }

    fn list(&self) -> io::Result<*mut ACL> {
        let (mut present, mut defaulted, mut list) = (0, 0, null_mut());
        // SAFETY: the descriptor is valid while `self` lives, and the list points into it.
        let got =
            unsafe { GetSecurityDescriptorDacl(self.0, &mut present, &mut list, &mut defaulted) };
        if got == 0 {
            return Err(io::Error::last_os_error());
        }
        // No list at all would let everyone in.
        if present == 0 || list.is_null() {
            return Err(io::Error::other("the rules have no list"));
        }
        Ok(list)
    }

    /// Makes these the rules on what a process with this token makes from now on: its later threads, for one.
    fn make_default(&self, token: &OwnedHandle) -> io::Result<()> {
        let default = TOKEN_DEFAULT_DACL {
            DefaultDacl: self.list()?,
        };
        // SAFETY: the token is open for adjusting, and the list lives through the call.
        let set = unsafe {
            SetTokenInformation(
                token.as_raw_handle(),
                TokenDefaultDacl,
                from_ref(&default).cast(),
                size_of::<TOKEN_DEFAULT_DACL>() as u32,
            )
        };
        if set == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// Puts these in place of the rules on a folder or a key, and of what it had from the one above it.
    pub fn put_on(&self, name: &str, kind: SE_OBJECT_TYPE) -> io::Result<()> {
        let (name, list) = (wide(name), self.list()?);
        // SAFETY: the name ends in a nul, and it and the list live through the call.
        let error = unsafe {
            SetNamedSecurityInfoW(
                name.as_ptr(),
                kind,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                null_mut(),
                null_mut(),
                list,
                null(),
            )
        };
        if error != 0 {
            return Err(io::Error::from_raw_os_error(error as i32));
        }
        Ok(())
    }
}

impl Drop for Rules {
    fn drop(&mut self) {
        // SAFETY: made by the conversion above, which is freed with LocalFree, once.
        unsafe { LocalFree(self.0) };
    }
}

/// The token of a process whose handle is open, or of this one when none is given.
fn open_token(process: Option<HANDLE>, access: TOKEN_ACCESS_MASK) -> io::Result<OwnedHandle> {
    let mut token = null_mut();
    // SAFETY: the caller keeps the process handle open, the pseudo handle of this process needs no closing, and the
    // out-pointer is valid.
    let opened = unsafe {
        let process = process.unwrap_or_else(|| GetCurrentProcess());
        OpenProcessToken(process, access, &mut token)
    };
    if opened == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: just opened, and nobody else's.
    unsafe { own(token) }
}

/// The user this process runs as.
pub fn user() -> io::Result<Sid> {
    let token = open_token(None, TOKEN_QUERY)?;
    // Room for the structure and the longest SID there is, aligned for the pointer in it.
    let mut room = [0u64; 32];
    let mut used = 0;
    // SAFETY: the token is open, the size is that of `room`, and the SID it writes lies in `room` too.
    unsafe {
        if GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            room.as_mut_ptr().cast(),
            size_of_val(&room) as u32,
            &mut used,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(Sid::copy((*room.as_ptr().cast::<TOKEN_USER>()).User.Sid))
    }
}

/// Makes the helper's working folder. Only this user can use it, so the helper can start there and do nothing with it.
pub fn make_folder(path: &Path) -> io::Result<()> {
    let (path, rules) = (wide(path), Rules::only_the_user()?);
    // SAFETY: the path ends in a nul, and the rules live through the call.
    if unsafe { CreateDirectoryW(path.as_ptr(), &rules.attributes()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Has a process that has not run yet make its threads and everything else closed to other helpers, which share its
/// AppContainer. Windows opens them to the whole container otherwise. The caller keeps the handle open.
pub fn close_to_its_kind(process: HANDLE) -> io::Result<()> {
    Rules::only_the_user()?.make_default(&open_token(Some(process), TOKEN_ADJUST_DEFAULT)?)
}
