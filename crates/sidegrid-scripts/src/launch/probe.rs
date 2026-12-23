//! What the tests ask Windows, from the host and from inside a helper. Only in a build made for them.
#![allow(unsafe_code)]
// Each call is made on a handle opened here and closed once, or on this process.

pub use super::container::{kept_for, remove_all_of};
use super::rights::{Sid, user};
use super::windows::{own, wide};
use std::ffi::c_void;
use std::io::Read;
use std::mem::ManuallyDrop;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows_sys::Wdk::System::Registry::NtOpenKey;
use windows_sys::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HANDLE_FLAG_INHERIT, LocalFree,
    OBJ_CASE_INSENSITIVE, STATUS_INVALID_HANDLE, SetHandleInformation, UNICODE_STRING,
};
use windows_sys::Win32::Security::{DeriveCapabilitySidsFromName, PSID};
use windows_sys::Win32::Storage::FileSystem::{FILE_TYPE_DISK, GetFileType};
use windows_sys::Win32::System::Diagnostics::Debug::{
    AddVectoredExceptionHandler, EXCEPTION_CONTINUE_EXECUTION, EXCEPTION_CONTINUE_SEARCH,
    EXCEPTION_POINTERS,
};
use windows_sys::Win32::System::JobObjects::{
    JOBOBJECT_BASIC_UI_RESTRICTIONS, JobObjectBasicUIRestrictions, QueryInformationJobObject,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, PAGE_READWRITE,
    VirtualAlloc,
};
use windows_sys::Win32::System::Registry::{KEY_CREATE_SUB_KEY, KEY_READ, KEY_SET_VALUE};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, GetCurrentThreadId, GetPriorityClass,
    GetProcessHandleCount, GetProcessMitigationPolicy, GetProcessTimes, GetThreadPriority,
    HIGH_PRIORITY_CLASS, OpenProcess, OpenThread, SetPriorityClass, SetThreadPriority,
    THREAD_PRIORITY_TIME_CRITICAL,
};

/// Every right to a process that lets another read it, change it or stop it.
const PROCESS_RIGHTS: [(&str, u32); 14] = [
    ("terminate", 0x1),
    ("create thread", 0x2),
    ("memory", 0x8),
    ("read memory", 0x10),
    ("write memory", 0x20),
    ("copy handles", 0x40),
    ("create process", 0x80),
    ("set quota", 0x100),
    ("set information", 0x200),
    ("query information", 0x400),
    ("suspend", 0x800),
    ("read rules", 0x20000),
    ("write rules", 0x40000),
    ("take over", 0x80000),
];

/// The same for a thread.
const THREAD_RIGHTS: [(&str, u32); 11] = [
    ("terminate", 0x1),
    ("suspend", 0x2),
    ("get context", 0x8),
    ("set context", 0x10),
    ("set information", 0x20),
    ("query information", 0x40),
    ("set token", 0x80),
    ("impersonate", 0x100),
    ("direct impersonation", 0x200),
    ("write rules", 0x40000),
    ("take over", 0x80000),
];

/// How many handles this process holds.
pub fn handles() -> u32 {
    let mut count = 0;
    // SAFETY: the pseudo handle of this process, and a valid out-pointer.
    let counted = unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut count) };
    assert_ne!(counted, 0, "the handles cannot be counted");
    count
}

pub fn thread_id() -> u32 {
    // SAFETY: the call takes nothing and cannot fail.
    unsafe { GetCurrentThreadId() }
}

/// The rights this process gets when it asks to open that process, one at a time.
pub fn rights_to_process(id: u32) -> Vec<&'static str> {
    // SAFETY: opening by number, for which any number will do.
    granted(&PROCESS_RIGHTS, |right| unsafe {
        OpenProcess(right, 0, id)
    })
}

pub fn rights_to_thread(id: u32) -> Vec<&'static str> {
    // SAFETY: opening by number, for which any number will do.
    granted(&THREAD_RIGHTS, |right| unsafe { OpenThread(right, 0, id) })
}

fn granted(rights: &[(&'static str, u32)], open: impl Fn(u32) -> HANDLE) -> Vec<&'static str> {
    rights
        .iter()
        .filter(|(_, right)| {
            // SAFETY: just opened, and closed here.
            unsafe { own(open(*right)) }.is_ok()
        })
        .map(|(name, _)| *name)
        .collect()
}

/// Sockets need this in the environment, and the helper's is empty. A script that has taken the helper over can put it back, so
/// a try at the network that goes without it proves nothing.
pub fn give_back_the_network() {
    // SAFETY: the helper's other threads, when it has any, only sleep.
    unsafe { std::env::set_var("SystemRoot", r"C:\Windows") };
}

/// Whether this process can read a key in the user's part of the registry. What is in it is not looked at.
pub fn reads_key(path: &str) -> bool {
    opens_key(path, KEY_READ)
}

pub fn writes_key(path: &str) -> bool {
    opens_key(path, KEY_SET_VALUE) || opens_key(path, KEY_CREATE_SUB_KEY)
}

/// By the kernel's own path. HKEY_CURRENT_USER is a key that has to be opened first, and where that is refused nothing under it
/// was asked for: a script that has taken the helper over would not go that way.
fn opens_key(path: &str, rights: u32) -> bool {
    let user = user().and_then(|user| user.text()).expect("the user");
    let path = match path.strip_prefix(r"Software\Classes\") {
        // This part is a file of its own.
        Some(rest) => format!(r"\REGISTRY\USER\{user}_Classes\{rest}"),
        None => format!(r"\REGISTRY\USER\{user}\{path}"),
    };
    let mut path: Vec<u16> = path.encode_utf16().collect();
    let bytes = (path.len() * 2) as u16;
    let name = UNICODE_STRING {
        Length: bytes,
        MaximumLength: bytes,
        Buffer: path.as_mut_ptr(),
    };
    let what = OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        ObjectName: &name,
        Attributes: OBJ_CASE_INSENSITIVE,
        ..Default::default()
    };
    let mut key = null_mut();
    // SAFETY: `what`, the name in it and the text of that live through the call; what it opens is closed once.
    unsafe { NtOpenKey(&mut key, rights, &what) >= 0 && own(key).is_ok() }
}

/// Lets every process that is started from here have this file too, unless its start says otherwise. Gives the handle's number.
pub fn let_inherit(file: &std::fs::File) -> usize {
    let handle = file.as_raw_handle();
    // SAFETY: the file is open.
    let marked = unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) };
    assert_ne!(marked, 0, "the handle cannot be marked");
    handle as usize
}

/// Windows ends a process in an AppContainer that uses a handle it does not have. For a try at one, it is an error like any other.
unsafe extern "system" fn go_on(raised: *mut EXCEPTION_POINTERS) -> i32 {
    // SAFETY: Windows hands over a valid record of what was raised.
    let code = unsafe { (*(*raised).ExceptionRecord).ExceptionCode };
    if code == STATUS_INVALID_HANDLE {
        EXCEPTION_CONTINUE_EXECUTION
    } else {
        EXCEPTION_CONTINUE_SEARCH
    }
}

/// What this process reads through a handle of the host's with this number, if that is a file here too.
pub fn reads_handle(number: usize) -> Option<String> {
    let handle = number as HANDLE;
    // SAFETY: any number will do for the first call. What is open here under it is only read from, and never closed.
    unsafe {
        AddVectoredExceptionHandler(1, Some(go_on));
        if GetFileType(handle) != FILE_TYPE_DISK {
            return None;
        }
        let mut file = ManuallyDrop::new(std::fs::File::from_raw_handle(handle));
        let mut text = String::new();
        file.read_to_string(&mut text).ok()?;
        Some(text)
    }
}

/// Makes shared memory with this name and keeps it. Says whether it was there already, made by another process.
pub fn share(name: &str) -> bool {
    let name = wide(name);
    // SAFETY: the name ends in a nul and outlives the call. The handle is left open on purpose.
    unsafe {
        let made = CreateFileMappingW(null_mut(), null(), PAGE_READWRITE, 0, 4096, name.as_ptr());
        !made.is_null() && GetLastError() == ERROR_ALREADY_EXISTS
    }
}

/// Whether there is a way to the desktop: user32 can be loaded, and gives a way to draw on the screen. Nothing is read or drawn.
pub fn reaches_the_desktop() -> bool {
    type GetDc = unsafe extern "system" fn(*mut c_void) -> *mut c_void;
    type ReleaseDc = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
    // SAFETY: the names end in a nul, and the two functions have these shapes in every Windows.
    unsafe {
        let user32 = LoadLibraryW(wide("user32.dll").as_ptr());
        if user32.is_null() {
            return false;
        }
        let (Some(get), Some(release)) = (
            GetProcAddress(user32, c"GetDC".as_ptr().cast()),
            GetProcAddress(user32, c"ReleaseDC".as_ptr().cast()),
        ) else {
            return false;
        };
        let get = std::mem::transmute::<unsafe extern "system" fn() -> isize, GetDc>(get);
        let release =
            std::mem::transmute::<unsafe extern "system" fn() -> isize, ReleaseDc>(release);
        let screen = get(null_mut());
        if !screen.is_null() {
            release(null_mut(), screen);
        }
        !screen.is_null()
    }
}

/// What the job this process is in says of the desktop, as the flags of JOB_OBJECT_UILIMIT.
pub fn kept_from_the_desktop() -> u32 {
    let mut limits = JOBOBJECT_BASIC_UI_RESTRICTIONS {
        UIRestrictionsClass: 0,
    };
    // SAFETY: no handle means the job this process is in; the pointer and size are those of `limits`.
    unsafe {
        QueryInformationJobObject(
            null_mut(),
            JobObjectBasicUIRestrictions,
            std::ptr::from_mut(&mut limits).cast(),
            size_of::<JOBOBJECT_BASIC_UI_RESTRICTIONS>() as u32,
            null_mut(),
        )
    };
    limits.UIRestrictionsClass
}

/// What Windows says it refuses this process, by the number of each policy in WinNT.h.
pub fn refused() -> Vec<(i32, u32)> {
    // Code made while it runs, system calls, extension points, whose libraries, and where from.
    [2, 4, 6, 8, 10]
        .into_iter()
        .map(|policy| {
            let mut flags = 0u32;
            // SAFETY: each of these policies is one number of four bytes.
            unsafe {
                GetProcessMitigationPolicy(
                    GetCurrentProcess(),
                    policy,
                    std::ptr::from_mut(&mut flags).cast(),
                    size_of::<u32>(),
                )
            };
            (policy, flags)
        })
        .collect()
}

/// Whether it gets memory that it may both write and run.
pub fn makes_code() -> bool {
    // SAFETY: new memory that nothing uses, left to the end of the process.
    let made = unsafe {
        VirtualAlloc(
            null(),
            4096,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_EXECUTE_READWRITE,
        )
    };
    !made.is_null()
}

/// Whether it gets this much memory as a section, which it can map and fill. It is given back at once.
pub fn section(bytes: u64) -> bool {
    // SAFETY: no name and no rules; the handle is closed here.
    unsafe {
        own(CreateFileMappingW(
            null_mut(),
            null(),
            PAGE_READWRITE,
            (bytes >> 32) as u32,
            bytes as u32,
            null(),
        ))
        .is_ok()
    }
}

/// What it has after it has tried to raise its priority: the class of the process, and the thread's place in it.
pub fn raised_priority() -> (u32, i32) {
    // SAFETY: the pseudo handles of this process and thread.
    unsafe {
        SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS);
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        (
            GetPriorityClass(GetCurrentProcess()),
            GetThreadPriority(GetCurrentThread()),
        )
    }
}

/// How many processors' worth of time it gets when four threads want all they can have, over a second.
pub fn processors_used() -> f64 {
    fn used() -> Duration {
        let mut times = [Default::default(); 4];
        let [made, ended, kernel, user] = &mut times;
        // SAFETY: the pseudo handle of this process, and four valid out-pointers.
        unsafe { GetProcessTimes(GetCurrentProcess(), made, ended, kernel, user) };
        let steps = |t: &windows_sys::Win32::Foundation::FILETIME| {
            (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
        };
        Duration::from_nanos((steps(&times[2]) + steps(&times[3])) * 100)
    }
    let (before, started) = (used(), Instant::now());
    let threads: Vec<_> = (0..4)
        .map(|_| {
            std::thread::spawn(move || {
                while started.elapsed() < Duration::from_secs(1) {
                    std::hint::spin_loop();
                }
            })
        })
        .collect();
    for thread in threads {
        let _ = thread.join();
    }
    (used() - before).as_secs_f64() / started.elapsed().as_secs_f64()
}

/// The capability that lets a helper read the registry's public parts. Sockets need that to start, so without it a try at the
/// network fails before Windows is asked, and proves nothing. A helper told so gets it, in a build for tests only: what is
/// refused with one right more is refused without it.
pub fn may_read_the_registry() -> Sid {
    let (mut groups, mut group_count) = (null_mut::<PSID>(), 0);
    let (mut sids, mut count) = (null_mut::<PSID>(), 0);
    let name = wide("registryRead");
    // SAFETY: the name ends in a nul. The call makes two lists, whose SIDs and themselves are each freed once.
    unsafe {
        let made = DeriveCapabilitySidsFromName(
            name.as_ptr(),
            &mut groups,
            &mut group_count,
            &mut sids,
            &mut count,
        );
        assert!(made != 0 && count > 0, "there is no such capability");
        let sid = Sid::copy(*sids);
        for (list, count) in [(groups, group_count), (sids, count)] {
            for at in 0..count as usize {
                LocalFree(*list.add(at));
            }
            LocalFree(list.cast());
        }
        sid
    }
}
