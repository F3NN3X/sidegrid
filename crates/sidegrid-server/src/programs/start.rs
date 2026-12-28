//! The start of a program: the file itself, with its arguments as a list. No shell reads any of it, nothing is searched for, and nobody
//! is asked for more rights.
#![allow(unsafe_code)]
use std::io;
use std::mem::{size_of, zeroed};
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_BAD_EXE_FORMAT, ERROR_ELEVATION_REQUIRED,
    ERROR_EXE_MACHINE_TYPE_MISMATCH, ERROR_FILENAME_EXCED_RANGE, ERROR_VIRUS_INFECTED,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION_TYPE, TOKEN_QUERY, TokenElevationType,
    TokenElevationTypeFull,
};
use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
use windows_sys::Win32::System::Threading::{
    CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_CONSOLE, CREATE_NEW_PROCESS_GROUP, CreateProcessW,
    GetCurrentProcess, OpenProcessToken, PROCESS_INFORMATION, STARTUPINFOW,
};

/// What `GetDriveTypeW` says of a drive on another PC.
const DRIVE_REMOTE: u32 = 4;

/// Why this can't be on the list. A `.bat` or `.cmd` is read by `cmd`, which finds more commands in its arguments; a `.ps1`, a link or a
/// document is opened by another program, and which one Windows decides at that moment. What has no drive in front is searched for, or
/// is on another PC, whose owner says what it is.
pub fn unfit(run: &str) -> Option<&'static str> {
    let bytes = run.as_bytes();
    let has_drive = bytes.len() > 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == b":\\";
    if !has_drive {
        return Some(
            "Write the whole path, with the drive in front, such as C:\\Tools\\program.exe.",
        );
    }
    // Nor a character that shows the path as another one: those that turn the direction of writing.
    let is_odd = |c: char| {
        c.is_control()
            || "/:\"<>|?*".contains(c)
            || matches!(c, '\u{200e}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    if run[3..].contains(is_odd) {
        return Some("Invalid character in program path. Copy the path from File Explorer.");
    }
    if !run.to_ascii_lowercase().ends_with(".exe") {
        return Some(
            "Only a program itself can be started, a file that ends in .exe. For a script choose the program that runs it, and give it the script as an argument.",
        );
    }
    None
}

/// The same, and whether it is on this PC now. It can wait for a disk.
pub fn lack(run: &str) -> Option<&'static str> {
    unfit(run).or_else(|| {
        let drive = wide(&run[..3]);
        // SAFETY: the text ends in a nul and outlives the call.
        if unsafe { GetDriveTypeW(drive.as_ptr()) } == DRIVE_REMOTE {
            return Some("Choose a program on this PC. Network drives aren't supported.");
        }
        let is_there = Path::new(run).is_file();
        (!is_there).then_some("Program not found. Check the file path.")
    })
}

/// The line that a program takes apart into exactly these: each in quotes, with a backslash before every quote in it and before every
/// backslash that a quote comes after.
fn line_of(run: &str, with: &[String]) -> Vec<u16> {
    let mut line = format!("\"{run}\"");
    for arg in with {
        line.push_str(" \"");
        let mut backslashes = 0;
        for c in arg.chars() {
            if c == '"' {
                line.extend(std::iter::repeat_n('\\', backslashes + 1));
            }
            backslashes = if c == '\\' { backslashes + 1 } else { 0 };
            line.push(c);
        }
        line.extend(std::iter::repeat_n('\\', backslashes));
        line.push('"');
    }
    wide(&line)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Whether Sidegrid itself was raised to administrator: whatever it starts would be too. Where Windows never asks, every program of this
/// user runs that way, and there is nothing lower to start one as.
fn is_raised() -> bool {
    let mut token = null_mut();
    let mut kind: TOKEN_ELEVATION_TYPE = 0;
    let mut length = 0;
    // SAFETY: the handle is checked and closed once, and what is written is as large as is said.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return true;
        }
        let read = GetTokenInformation(
            token,
            TokenElevationType,
            (&raw mut kind).cast(),
            size_of::<TOKEN_ELEVATION_TYPE>() as u32,
            &mut length,
        );
        CloseHandle(token);
        read == 0 || kind == TokenElevationTypeFull
    }
}

/// Starts it in its own folder, as the user, with nothing of ours open in it. It lives on when Sidegrid ends. Or says why not.
/// Only for one that lacks nothing.
pub fn start(run: &str, with: &[String]) -> Result<(), String> {
    if with.iter().any(|arg| arg.contains('\0')) {
        return Err("One of its arguments can't be given to a program.".into());
    }
    if is_raised() {
        return Err("Restart Sidegrid without administrator rights to launch programs.".into());
    }
    let job = CREATE_BREAKAWAY_FROM_JOB;
    let made = create(run, with, job).or_else(|why| {
        // Whoever started Sidegrid may keep everything together that comes of it.
        let is_denied = why.raw_os_error() == Some(ERROR_ACCESS_DENIED as i32);
        if is_denied {
            create(run, with, 0)
        } else {
            Err(why)
        }
    });
    made.map_err(|why| said(&why))
}

fn create(run: &str, with: &[String], more: u32) -> io::Result<()> {
    let program = wide(run);
    let mut line = line_of(run, with);
    let folder = Path::new(run).parent().and_then(Path::to_str);
    let folder = wide(folder.unwrap_or("C:\\"));
    // SAFETY: all-zero is a valid start for both of these plain structures.
    let (mut info, mut made): (STARTUPINFOW, PROCESS_INFORMATION) = unsafe { (zeroed(), zeroed()) };
    info.cb = size_of::<STARTUPINFOW>() as u32;
    let flags = CREATE_NEW_CONSOLE | CREATE_NEW_PROCESS_GROUP | more;
    // SAFETY: every pointer is to something that lives through the call, and `line` is writable, as it must be. No handle is inherited.
    let created = unsafe {
        CreateProcessW(
            program.as_ptr(),
            line.as_mut_ptr(),
            null(),
            null(),
            0,
            flags,
            null(),
            folder.as_ptr(),
            &info,
            &mut made,
        )
    };
    if created == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: both were just made and are this function's own. The process goes on without them.
    unsafe {
        CloseHandle(made.hThread);
        CloseHandle(made.hProcess);
    }
    Ok(())
}

fn said(why: &io::Error) -> String {
    let number = why.raw_os_error().unwrap_or_default();
    match number as u32 {
        ERROR_ELEVATION_REQUIRED => {
            "This program requires administrator rights. Choose a different program.".into()
        }
        ERROR_ACCESS_DENIED => "Windows doesn't let this program be started from here.".into(),
        ERROR_BAD_EXE_FORMAT | ERROR_EXE_MACHINE_TYPE_MISMATCH => {
            "Incompatible program. Select a Windows executable for this PC.".into()
        }
        ERROR_VIRUS_INFECTED => {
            "Windows antivirus blocked the program. Check Protection history.".into()
        }
        ERROR_FILENAME_EXCED_RANGE => "Command too long. Shorten the path or arguments.".into(),
        _ => format!(
            "Windows couldn't start the program (error {number}). Check its path and permissions."
        ),
    }
}
