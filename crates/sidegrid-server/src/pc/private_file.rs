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
fn user() -> io::Result<String> {
    // SAFETY: the token is closed once it is read. The buffer is as large as the first call asks for, and outlives the SID that
    // points into it. The text is freed after it is copied.
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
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

/// Makes the file, which must not be there yet.
pub fn create(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let user = user()?;
    // The user owns it. Nothing comes down from the folder, and only the user and Windows itself get in.
    let rule = wide(format!("O:{user}D:P(A;;FA;;;{user})(A;;FA;;;SY)"));
    // SAFETY: the descriptor is freed once the file is made, and the handle is the File's from there.
    unsafe {
        let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            rule.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            null_mut(),
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        let handle = CreateFileW(
            wide(file).as_ptr(),
            GENERIC_WRITE,
            0,
            &attributes,
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            null_mut(),
        );
        let error = io::Error::last_os_error();
        LocalFree(descriptor);
        if handle == INVALID_HANDLE_VALUE {
            return Err(error);
        }
        std::fs::File::from_raw_handle(handle).write_all(bytes)
    }
}

/// The rule of a file, as Windows writes it.
#[cfg(test)]
fn rule(file: &Path) -> String {
    use windows_sys::Win32::Security::Authorization::{
        ConvertSecurityDescriptorToStringSecurityDescriptorW, GetNamedSecurityInfoW, SE_FILE_OBJECT,
    };
    use windows_sys::Win32::Security::DACL_SECURITY_INFORMATION;
    // SAFETY: both blocks Windows gives are freed after they are read.
    unsafe {
        let (mut descriptor, mut text): (PSECURITY_DESCRIPTOR, *mut u16) = (null_mut(), null_mut());
        let mut length = 0u32;
        let what = DACL_SECURITY_INFORMATION;
        GetNamedSecurityInfoW(
            wide(file).as_ptr(),
            SE_FILE_OBJECT,
            what,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            &mut descriptor,
        );
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            descriptor,
            SDDL_REVISION_1,
            what,
            &mut text,
            &mut length,
        );
        let units = std::slice::from_raw_parts(text, length as usize);
        let rule = String::from_utf16_lossy(units);
        LocalFree(descriptor);
        LocalFree(text.cast());
        rule.trim_end_matches('\0').to_string()
    }
}

#[test]
fn only_the_user_and_windows_get_in() {
    let file = std::env::temp_dir().join(format!("sidegrid-private-{}", std::process::id()));
    let _ = std::fs::remove_file(&file);
    create(&file, b"x").expect("made");
    let rule = rule(&file);
    let again = create(&file, b"y");
    let _ = std::fs::remove_file(&file);
    assert!(rule.starts_with("D:P"), "nothing is inherited: {rule}");
    assert_eq!(rule.matches("(A;").count(), 2, "{rule}");
    assert!(rule.contains(&user().expect("a user")), "{rule}");
    assert!(again.is_err(), "never over a file that is there");
}
