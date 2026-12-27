//! A file that only this user can read, from its first byte. The data folder can be anywhere, also where others can look.
use super::wide;
use std::io::{self, Write};
use std::os::windows::io::FromRawHandle;
use std::path::Path;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{
    CloseHandle, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE, LocalFree,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::{CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_NORMAL};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// This user, as Windows writes it in a rule about who may do what.
pub(super) fn user() -> io::Result<String> {
    // SAFETY: what comes back stands for this process, and is never closed.
    user_of(unsafe { GetCurrentProcess() })
}

/// The same for whoever runs this process, whose handle has to be open.
pub(super) fn user_of(process: HANDLE) -> io::Result<String> {
    // SAFETY: the token is closed once it is read. The buffer is as large as the first call asks for, and outlives the SID that
    // points into it. The text is freed after it is copied.
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut length = 0u32;
        GetTokenInformation(token, TokenUser, null_mut(), 0, &mut length);
        let mut buffer = vec![0u64; (length as usize).div_ceil(8).max(4)];
        let room = (buffer.len() * 8) as u32;
        let read = GetTokenInformation(
            token,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            room,
            &mut length,
        );
        let error = io::Error::last_os_error();
        CloseHandle(token);
        if read == 0 {
            return Err(error);
        }
        let mut text: *mut u16 = null_mut();
        let sid = (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        if ConvertSidToStringSidW(sid, &mut text) == 0 {
            return Err(io::Error::last_os_error());
        }
        let length = (0..).take_while(|&i| *text.add(i) != 0).count();
        let user = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
        LocalFree(text.cast());
        Ok(user)
    }
}

/// Has something made that is under this rule from its first moment.
pub(super) fn under<T>(
    rule: &str,
    make: impl FnOnce(&SECURITY_ATTRIBUTES) -> io::Result<T>,
) -> io::Result<T> {
    let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
    // SAFETY: the text ends with a zero and outlives the call.
    let read = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            wide(rule).as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            null_mut(),
        )
    };
    if read == 0 {
        return Err(io::Error::last_os_error());
    }
    let made = make(&SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor,
        bInheritHandle: 0,
    });
    // SAFETY: Windows gave it, and what was made has a copy of its own.
    unsafe { LocalFree(descriptor) };
    made
}

/// Makes the file, which must not be there yet.
pub fn create(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let user = user()?;
    // The user owns it. Nothing comes down from the folder, and only the user and Windows itself get in.
    let rule = format!("O:{user}D:P(A;;FA;;;{user})(A;;FA;;;SY)");
    let mut made = under(&rule, |attributes| {
        // SAFETY: the name and the rule outlive the call, and the handle is the File's from there.
        unsafe {
            let handle = CreateFileW(
                wide(file).as_ptr(),
                GENERIC_WRITE,
                0,
                attributes,
                CREATE_NEW,
                FILE_ATTRIBUTE_NORMAL,
                null_mut(),
            );
            if handle == INVALID_HANDLE_VALUE {
                return Err(io::Error::last_os_error());
            }
            Ok(std::fs::File::from_raw_handle(handle))
        }
    })?;
    made.write_all(bytes)
}

/// A rule as Windows writes it, which has short names for some users.
#[cfg(test)]
fn written(descriptor: PSECURITY_DESCRIPTOR) -> String {
    use windows_sys::Win32::Security::Authorization::ConvertSecurityDescriptorToStringSecurityDescriptorW;
    use windows_sys::Win32::Security::DACL_SECURITY_INFORMATION;
    let (mut text, mut length): (*mut u16, u32) = (null_mut(), 0);
    // SAFETY: the descriptor is one that Windows gave, and both blocks are freed after they are read.
    unsafe {
        let done = ConvertSecurityDescriptorToStringSecurityDescriptorW(
            descriptor,
            SDDL_REVISION_1,
            DACL_SECURITY_INFORMATION,
            &mut text,
            &mut length,
        );
        assert_ne!(done, 0, "{}", io::Error::last_os_error());
        let units = std::slice::from_raw_parts(text, length as usize);
        let rule = String::from_utf16_lossy(units);
        LocalFree(descriptor);
        LocalFree(text.cast());
        rule.trim_end_matches('\0').to_string()
    }
}

#[test]
fn only_the_user_and_windows_get_in() {
    use windows_sys::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT};
    use windows_sys::Win32::Security::DACL_SECURITY_INFORMATION;
    let file = std::env::temp_dir().join(format!("sidegrid-private-{}", std::process::id()));
    let _ = std::fs::remove_file(&file);
    create(&file, b"x").expect("made");
    let (mut is, mut wanted): (PSECURITY_DESCRIPTOR, PSECURITY_DESCRIPTOR) =
        (null_mut(), null_mut());
    let user = user().expect("a user");
    let rule = wide(format!("D:P(A;;FA;;;{user})(A;;FA;;;SY)"));
    // SAFETY: both texts outlive the calls, and what comes back is freed by `written`.
    unsafe {
        let found = GetNamedSecurityInfoW(
            wide(&file).as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            &mut is,
        );
        assert_eq!(found, 0);
        let made = ConvertStringSecurityDescriptorToSecurityDescriptorW(
            rule.as_ptr(),
            SDDL_REVISION_1,
            &mut wanted,
            null_mut(),
        );
        assert_ne!(made, 0);
    }
    let again = create(&file, b"y");
    let _ = std::fs::remove_file(&file);
    assert_eq!(
        written(is),
        written(wanted),
        "these two, and nothing inherited"
    );
    assert!(again.is_err(), "never over a file that is there");
}
